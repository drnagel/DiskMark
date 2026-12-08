// C interface of the DiskMark Rust core (crates/diskmark-ffi).
//
// Data crosses the boundary as UTF-8 JSON strings. Every `char *` returned by this library
// must be released with diskmark_string_free(). Functions never return NULL unless noted.

#ifndef DISKMARK_H
#define DISKMARK_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Version of the Rust core, static string (do not free).
const char *diskmark_core_version(void);

// {"schema_version":1,"volumes":[...]} or {"schema_version":1,"error":"..."}.
char *diskmark_volumes_json(void);

// JSON array of test names ("SEQ1M Q8T1", ...) for a profile ("default", "peak",
// "real_world") and the NVMe SSD variant. Unknown profiles give the default profile.
char *diskmark_profile_tests_json(const char *profile, bool nvme);

// Cancellation token: create one per run, cancel it from any thread, free it after the run.
typedef struct DiskmarkCancelToken DiskmarkCancelToken;
DiskmarkCancelToken *diskmark_cancel_token_new(void);
void diskmark_cancel(const DiskmarkCancelToken *token);
void diskmark_cancel_token_free(DiskmarkCancelToken *token);

// Progress callback: receives one event as JSON ({"type":"preparing",...}) and the context
// pointer given to diskmark_run. Called on the thread running diskmark_run; the string is
// only valid during the call.
typedef void (*diskmark_event_callback)(const char *event_json, void *context);

// Runs a benchmark. Blocks until it finishes, fails or is cancelled: call it off the main
// thread. `request_json` holds the settings (see RunRequest in lib.rs); `target_dir` is the
// folder where the test file is created. `callback` may be NULL.
// Returns {"schema_version":1,"result":{...},"report":"..."} on success, or
// {"schema_version":1,"error":"...","cancelled":true|false}.
char *diskmark_run(const char *request_json,
                   const char *target_dir,
                   const DiskmarkCancelToken *token,
                   diskmark_event_callback callback,
                   void *context);

// The physical drive behind a volume device ("/dev/disk3s5") as JSON (model, interface,
// health, temperature, throttling counters), or "null" when it is not known. Takes about
// half a second (it runs diskutil and reads the drive); call it off the main thread.
char *diskmark_drive_json(const char *device);

// Warnings for a benchmark of the volume mounted at mount_point, as a JSON array of
// {"kind": "low_power_mode" | "battery" | "snapshots", "count": n|null, "message": "..."}.
char *diskmark_conditions_json(const char *mount_point);

// Plain-text report (CrystalDiskMark "Copy" layout) for a `result` object as returned by
// diskmark_run, possibly combined from several runs. Empty string if the JSON is invalid.
char *diskmark_report(const char *result_json);

// Frees a string returned by this library. NULL is allowed.
void diskmark_string_free(char *s);

#ifdef __cplusplus
}
#endif

#endif
