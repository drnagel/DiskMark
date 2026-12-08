//! C ABI for the DiskMark app.
//!
//! As in DiskInfoMac, data crosses the boundary as JSON strings that the Swift side decodes
//! with `Codable`, so the ABI stays small and stable. A benchmark runs synchronously in
//! [`diskmark_run`] (the app calls it on a background thread), reports progress through a C
//! callback and stops when its cancellation token is set.
//!
//! See `include/diskmark.h` for the C declarations.

use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use diskmark_core::report::text_report;
use diskmark_core::{conditions, drive};
use diskmark_core::{
    list_volumes, run, BenchmarkConfig, BenchmarkResult, DataPattern, Error, Profile, TestSpec,
    TestableVolume,
};
use serde::{Deserialize, Serialize};

/// Bumped when the JSON layout changes incompatibly.
pub const SCHEMA_VERSION: u32 = 1;

/// Benchmark settings sent by the app.
#[derive(Debug, Deserialize)]
pub struct RunRequest {
    /// Profile the tests belong to (used for the report and when `tests` is missing).
    pub profile: Option<Profile>,
    #[serde(default)]
    pub nvme: bool,
    /// Tests to run, by name ("SEQ1M Q8T1"). Missing: all tests of the profile.
    pub tests: Option<Vec<String>>,
    pub test_size: u64,
    pub runs: u32,
    pub measure_secs: f64,
    pub interval_secs: f64,
    pub data: DataPattern,
    pub read: bool,
    pub write: bool,
    #[serde(default)]
    pub mix: bool,
    #[serde(default)]
    pub mix_read_percent: Option<u8>,
    #[serde(default)]
    pub monitor_drive: Option<bool>,
}

impl RunRequest {
    pub fn into_config(self) -> Result<BenchmarkConfig, String> {
        let profile = self.profile.unwrap_or(Profile::Default);
        let mut config = BenchmarkConfig::new(profile, self.nvme);
        config.profile = self.profile;
        if let Some(names) = self.tests {
            config.tests = names
                .iter()
                .map(|n| n.parse::<TestSpec>())
                .collect::<Result<_, _>>()?;
        }
        config.test_size = self.test_size;
        config.runs = self.runs;
        config.measure_secs = self.measure_secs;
        config.interval_secs = self.interval_secs;
        config.data = self.data;
        config.read = self.read;
        config.write = self.write;
        config.mix = self.mix;
        if let Some(p) = self.mix_read_percent {
            config.mix_read_percent = p;
        }
        if let Some(m) = self.monitor_drive {
            config.monitor_drive = m;
        }
        config.validate()?;
        Ok(config)
    }
}

#[derive(Serialize)]
struct RunEnvelope {
    schema_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<BenchmarkResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    report: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    cancelled: bool,
}

#[derive(Serialize)]
struct VolumesEnvelope {
    schema_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    volumes: Option<Vec<TestableVolume>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|e| {
        format!(r#"{{"schema_version":{SCHEMA_VERSION},"error":"serialization failed: {e}"}}"#)
    })
}

fn into_c_string(s: String) -> *mut c_char {
    CString::new(s.replace('\0', ""))
        .expect("NUL bytes removed")
        .into_raw()
}

/// Lists testable volumes as JSON. Separated from the `extern` function for testing.
pub fn volumes_json() -> String {
    let result = catch_unwind(list_volumes)
        .map_err(|_| "internal error while listing volumes".to_string())
        .and_then(|r| r.map_err(|e| e.to_string()));
    let (volumes, error) = match result {
        Ok(v) => (Some(v), None),
        Err(e) => (None, Some(e)),
    };
    to_json(&VolumesEnvelope {
        schema_version: SCHEMA_VERSION,
        volumes,
        error,
    })
}

/// The drive behind a volume device (`/dev/disk3s5`) as JSON, or `null` when unknown.
pub fn drive_json(device: &str) -> String {
    let info = catch_unwind(|| drive::drive_for_device(device)).unwrap_or(None);
    to_json(&info)
}

/// Warnings for a benchmark of the volume at `mount_point`, as a JSON array.
pub fn conditions_json(mount_point: &str) -> String {
    let list = catch_unwind(|| conditions::check(mount_point)).unwrap_or_default();
    to_json(&list)
}

/// Test names of a profile as a JSON array.
pub fn profile_tests_json(profile: &str, nvme: bool) -> String {
    let profile = match profile {
        "peak" => Profile::Peak,
        "real_world" | "real" => Profile::RealWorld,
        _ => Profile::Default,
    };
    let names: Vec<String> = profile.tests(nvme).iter().map(|t| t.to_string()).collect();
    to_json(&names)
}

/// Runs a benchmark from a JSON request and returns the JSON envelope.
pub fn run_json(
    request_json: &str,
    target_dir: &Path,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(&str),
) -> String {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<BenchmarkResult, Error> {
        let request: RunRequest = serde_json::from_str(request_json)
            .map_err(|e| Error::InvalidConfig(format!("bad request: {e}")))?;
        let config = request.into_config().map_err(Error::InvalidConfig)?;
        run(&config, target_dir, cancel, &mut |event| {
            if let Ok(json) = serde_json::to_string(&event) {
                on_event(&json);
            }
        })
    }));
    let envelope = match outcome {
        Ok(Ok(result)) => RunEnvelope {
            schema_version: SCHEMA_VERSION,
            report: Some(text_report(&result)),
            result: Some(result),
            error: None,
            cancelled: false,
        },
        Ok(Err(e)) => RunEnvelope {
            schema_version: SCHEMA_VERSION,
            result: None,
            report: None,
            cancelled: matches!(e, Error::Cancelled),
            error: Some(e.to_string()),
        },
        Err(_) => RunEnvelope {
            schema_version: SCHEMA_VERSION,
            result: None,
            report: None,
            error: Some("internal error while running the benchmark".into()),
            cancelled: false,
        },
    };
    to_json(&envelope)
}

/// Plain-text report for a result given as JSON (the `result` object of a run, possibly
/// edited by the app to combine rows from several runs).
pub fn report_from_json(result_json: &str) -> Result<String, String> {
    let result: BenchmarkResult =
        serde_json::from_str(result_json).map_err(|e| format!("bad result: {e}"))?;
    Ok(text_report(&result))
}

/// Opaque cancellation token.
pub struct DiskmarkCancelToken(AtomicBool);

#[no_mangle]
pub extern "C" fn diskmark_core_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn diskmark_volumes_json() -> *mut c_char {
    into_c_string(volumes_json())
}

/// # Safety
/// `profile` must be NULL or a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn diskmark_profile_tests_json(
    profile: *const c_char,
    nvme: bool,
) -> *mut c_char {
    let name = if profile.is_null() {
        String::new()
    } else {
        CStr::from_ptr(profile).to_string_lossy().into_owned()
    };
    into_c_string(profile_tests_json(&name, nvme))
}

/// # Safety
/// `device` must be NULL or a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn diskmark_drive_json(device: *const c_char) -> *mut c_char {
    if device.is_null() {
        return into_c_string("null".into());
    }
    let device = CStr::from_ptr(device).to_string_lossy();
    into_c_string(drive_json(&device))
}

/// # Safety
/// `mount_point` must be NULL or a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn diskmark_conditions_json(mount_point: *const c_char) -> *mut c_char {
    if mount_point.is_null() {
        return into_c_string("[]".into());
    }
    let mount_point = CStr::from_ptr(mount_point).to_string_lossy();
    into_c_string(conditions_json(&mount_point))
}

#[no_mangle]
pub extern "C" fn diskmark_cancel_token_new() -> *mut DiskmarkCancelToken {
    Box::into_raw(Box::new(DiskmarkCancelToken(AtomicBool::new(false))))
}

/// # Safety
/// `token` must be NULL or a live token from [`diskmark_cancel_token_new`].
#[no_mangle]
pub unsafe extern "C" fn diskmark_cancel(token: *const DiskmarkCancelToken) {
    if let Some(t) = token.as_ref() {
        t.0.store(true, Ordering::Relaxed);
    }
}

/// # Safety
/// `token` must be NULL or a token from [`diskmark_cancel_token_new`] that no running
/// benchmark uses any more. It must not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn diskmark_cancel_token_free(token: *mut DiskmarkCancelToken) {
    if !token.is_null() {
        drop(Box::from_raw(token));
    }
}

pub type EventCallback =
    Option<unsafe extern "C" fn(event_json: *const c_char, context: *mut c_void)>;

/// # Safety
/// `request_json` and `target_dir` must be valid NUL-terminated strings, `token` NULL or a
/// live token kept alive until this returns, and `callback` (if any) safe to call with
/// `context` from the calling thread.
#[no_mangle]
pub unsafe extern "C" fn diskmark_run(
    request_json: *const c_char,
    target_dir: *const c_char,
    token: *const DiskmarkCancelToken,
    callback: EventCallback,
    context: *mut c_void,
) -> *mut c_char {
    if request_json.is_null() || target_dir.is_null() {
        return into_c_string(to_json(&RunEnvelope {
            schema_version: SCHEMA_VERSION,
            result: None,
            report: None,
            error: Some("missing request or target folder".into()),
            cancelled: false,
        }));
    }
    let request = CStr::from_ptr(request_json).to_string_lossy().into_owned();
    let target = CStr::from_ptr(target_dir).to_string_lossy().into_owned();
    let never = AtomicBool::new(false);
    let cancel = token.as_ref().map(|t| &t.0).unwrap_or(&never);
    let mut on_event = |json: &str| {
        if let Some(cb) = callback {
            if let Ok(c) = CString::new(json) {
                cb(c.as_ptr(), context);
            }
        }
    };
    into_c_string(run_json(
        &request,
        Path::new(&target),
        cancel,
        &mut on_event,
    ))
}

/// Returns the plain-text report for a result JSON, or an empty string if it is invalid.
///
/// # Safety
/// `result_json` must be NULL or a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn diskmark_report(result_json: *const c_char) -> *mut c_char {
    if result_json.is_null() {
        return into_c_string(String::new());
    }
    let json = CStr::from_ptr(result_json).to_string_lossy();
    into_c_string(report_from_json(&json).unwrap_or_default())
}

/// # Safety
/// `s` must be NULL or a string returned by this library, not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn diskmark_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("diskmark-ffi-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const REQUEST: &str = r#"{"profile":"default","nvme":false,"tests":["SEQ1M Q2T1","RND4K Q4T1"],
        "test_size":16777216,"runs":1,"measure_secs":0.2,"interval_secs":0,
        "data":"random","read":true,"write":true}"#;

    #[test]
    fn runs_from_json() {
        let dir = temp_dir("run");
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        let json = run_json(REQUEST, &dir, &cancel, &mut |e| events.push(e.to_string()));
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(v.get("error").is_none(), "{json}");
        assert_eq!(v["result"]["results"].as_array().unwrap().len(), 2);
        assert!(
            v["result"]["results"][0]["read"]["bytes_per_second"]
                .as_f64()
                .unwrap()
                > 0.0
        );
        assert!(v["report"].as_str().unwrap().contains("[Read]"));
        let again = report_from_json(&v["result"].to_string()).unwrap();
        assert_eq!(again, v["report"].as_str().unwrap());
        assert!(events
            .iter()
            .any(|e| e.contains(r#""type":"run_completed""#)));
        assert!(events.iter().any(|e| e.contains(r#""type":"preparing""#)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reports_errors_and_cancel() {
        let dir = temp_dir("err");
        let cancel = AtomicBool::new(true);
        let v: serde_json::Value =
            serde_json::from_str(&run_json(REQUEST, &dir, &cancel, &mut |_| {})).unwrap();
        assert_eq!(v["cancelled"], true);

        let cancel = AtomicBool::new(false);
        let bad = REQUEST.replace("SEQ1M Q2T1", "XYZ");
        let v: serde_json::Value =
            serde_json::from_str(&run_json(&bad, &dir, &cancel, &mut |_| {})).unwrap();
        assert!(v["error"].as_str().unwrap().contains("XYZ"));
        assert_eq!(v["cancelled"], false);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn drive_and_conditions() {
        assert_eq!(drive_json("//server/share"), "null");
        let list: serde_json::Value = serde_json::from_str(&conditions_json("/")).unwrap();
        assert!(list.is_array());
        let request = r#"{"profile":"default","test_size":16777216,"runs":1,"measure_secs":1,
            "interval_secs":0,"data":"random","read":false,"write":false,"mix":true,"mix_read_percent":60}"#;
        let config: RunRequest = serde_json::from_str(request).unwrap();
        let config = config.into_config().unwrap();
        assert!(config.mix && config.mix_read_percent == 60 && config.monitor_drive);
    }

    #[test]
    fn lists_volumes_and_profiles() {
        let v: serde_json::Value = serde_json::from_str(&volumes_json()).unwrap();
        assert_eq!(v["volumes"][0]["is_startup"], true);
        let tests: Vec<String> =
            serde_json::from_str(&profile_tests_json("default", true)).unwrap();
        assert_eq!(tests[2], "RND4K Q32T16");
    }

    #[test]
    fn c_api_round_trip() {
        unsafe extern "C" fn count(_: *const c_char, ctx: *mut c_void) {
            *(ctx as *mut usize) += 1;
        }
        let dir = temp_dir("c");
        let req = CString::new(REQUEST).unwrap();
        let target = CString::new(dir.to_str().unwrap()).unwrap();
        let token = diskmark_cancel_token_new();
        let mut n = 0usize;
        unsafe {
            let out = diskmark_run(
                req.as_ptr(),
                target.as_ptr(),
                token,
                Some(count),
                &mut n as *mut usize as *mut c_void,
            );
            let s = CStr::from_ptr(out).to_str().unwrap().to_owned();
            diskmark_string_free(out);
            diskmark_cancel_token_free(token);
            assert!(s.contains("\"result\""), "{s}");
        }
        assert!(n > 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
