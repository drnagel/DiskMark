//! The physical drive behind a volume: model, interface, health and temperature, read with
//! the engine of [DiskInfo](https://github.com/drnagel/DiskInfo) (`diskinfo-core`).
//!
//! A volume's device (`/dev/disk3s5`) is mapped to its whole physical disk (`disk0`) with
//! `diskutil`: for APFS through the container's physical store, otherwise through the
//! partition's parent disk.

use std::process::Command;

use diskinfo_core::{scan, Disk, ScanOptions, SmartData};
use serde::{Deserialize, Serialize};

/// What is known about the drive at one moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriveInfo {
    /// Whole physical disk, e.g. `disk0`.
    pub bsd_name: String,
    pub model: String,
    /// "Apple Fabric", "PCI Express", "USB", "Thunderbolt", ...
    pub interface: String,
    pub internal: Option<bool>,
    pub solid_state: Option<bool>,
    /// "Good", "Caution", "Bad" or "Unknown", as in DiskInfo / CrystalDiskInfo.
    pub health: String,
    /// Remaining life in percent, when the drive reports it.
    pub life_percent: Option<u8>,
    pub temperature_celsius: Option<i32>,
    /// The drive's own warning temperature, when it reports one.
    pub warning_temperature_celsius: Option<i32>,
    /// Times the drive has slowed itself down to cool off (NVMe thermal management), since
    /// it was made. `None` when the drive does not report it.
    pub throttle_events: Option<u64>,
    /// Seconds spent throttled, since the drive was made.
    pub throttle_seconds: Option<u64>,
}

impl DriveInfo {
    /// "APPLE SSD AP1024Z (Apple Fabric)".
    pub fn summary(&self) -> String {
        format!("{} ({})", self.model, self.interface)
    }
}

/// The drive before the benchmark, and how it behaved during it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriveReport {
    /// State before the first test.
    pub drive: DriveInfo,
    /// Highest temperature seen between tests and at the end.
    pub max_temperature_celsius: Option<i32>,
    pub end_temperature_celsius: Option<i32>,
    /// Thermal throttling that happened while the benchmark ran.
    pub throttle_events: u64,
    pub throttle_seconds: u64,
}

impl DriveReport {
    pub fn new(drive: DriveInfo) -> Self {
        DriveReport {
            max_temperature_celsius: drive.temperature_celsius,
            end_temperature_celsius: drive.temperature_celsius,
            drive,
            throttle_events: 0,
            throttle_seconds: 0,
        }
    }

    /// Adds a later reading of the same drive.
    pub fn update(&mut self, now: &DriveInfo) {
        if let Some(t) = now.temperature_celsius {
            self.max_temperature_celsius =
                Some(self.max_temperature_celsius.map_or(t, |m| m.max(t)));
            self.end_temperature_celsius = Some(t);
        }
        let delta = |before: Option<u64>, after: Option<u64>| match (before, after) {
            (Some(b), Some(a)) => a.saturating_sub(b),
            _ => 0,
        };
        self.throttle_events = delta(self.drive.throttle_events, now.throttle_events);
        self.throttle_seconds = delta(self.drive.throttle_seconds, now.throttle_seconds);
    }

    pub fn throttled(&self) -> bool {
        self.throttle_events > 0 || self.throttle_seconds > 0
    }
}

/// The drive holding the volume whose device is `device` (`/dev/disk3s5`), or `None` for
/// network shares, disk images and drives macOS does not describe.
pub fn drive_for_device(device: &str) -> Option<DriveInfo> {
    let whole = whole_disk(device)?;
    let disks = scan(&ScanOptions::default()).ok()?;
    let disk = disks
        .iter()
        .find(|d| d.bsd_name.as_deref() == Some(whole.as_str()))?;
    Some(from_disk(&whole, disk))
}

/// A new reading of a drive found before (cheaper to call than [`drive_for_device`]).
pub fn read_drive(bsd_name: &str) -> Option<DriveInfo> {
    let disks = scan(&ScanOptions::default()).ok()?;
    let disk = disks
        .iter()
        .find(|d| d.bsd_name.as_deref() == Some(bsd_name))?;
    Some(from_disk(bsd_name, disk))
}

fn from_disk(bsd_name: &str, disk: &Disk) -> DriveInfo {
    let (warning, events, seconds) = match &disk.smart {
        Some(SmartData::Nvme { identify, log, .. }) => (
            identify
                .as_ref()
                .and_then(|i| i.warning_temperature_celsius),
            Some(
                u64::from(log.thermal_throttle_light_count)
                    + u64::from(log.thermal_throttle_heavy_count),
            ),
            Some(
                u64::from(log.thermal_throttle_light_seconds)
                    + u64::from(log.thermal_throttle_heavy_seconds),
            ),
        ),
        None => (None, None, None),
    };
    DriveInfo {
        bsd_name: bsd_name.to_string(),
        model: disk.model.trim().to_string(),
        interface: disk.interconnect.label().to_string(),
        internal: disk.internal,
        solid_state: disk.solid_state,
        health: disk.health.status.label().to_string(),
        life_percent: disk.health.life_percent,
        temperature_celsius: disk.health.temperature_celsius,
        warning_temperature_celsius: warning,
        throttle_events: events,
        throttle_seconds: seconds,
    }
}

/// `/dev/disk3s5` → `disk0` (through the APFS physical store), `/dev/disk6s1` → `disk6`.
fn whole_disk(device: &str) -> Option<String> {
    let name = device.strip_prefix("/dev/").unwrap_or(device);
    if !name.starts_with("disk") {
        return None;
    }
    let output = Command::new("/usr/sbin/diskutil")
        .args(["info", "-plist", name])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let store = plist_array_string(&text, "APFSPhysicalStores", "APFSPhysicalStore");
    let parent = store.or_else(|| plist_string(&text, "ParentWholeDisk"))?;
    Some(base_disk(&parent))
}

/// `disk0s2` → `disk0`.
fn base_disk(name: &str) -> String {
    let digits_end = name
        .char_indices()
        .skip(4)
        .find(|(_, c)| !c.is_ascii_digit())
        .map_or(name.len(), |(i, _)| i);
    name[..digits_end].to_string()
}

/// Value of `<key>key</key><string>value</string>` in an XML property list.
fn plist_string(xml: &str, key: &str) -> Option<String> {
    let tag = format!("<key>{key}</key>");
    let rest = &xml[xml.find(&tag)? + tag.len()..];
    let start = rest.find("<string>")? + "<string>".len();
    // The value must be the next element, not a string further down.
    if rest[..start - "<string>".len()].trim() != "" {
        return None;
    }
    let end = rest[start..].find("</string>")?;
    Some(rest[start..start + end].to_string())
}

/// First `inner` string inside the array under `key`.
fn plist_array_string(xml: &str, key: &str, inner: &str) -> Option<String> {
    let tag = format!("<key>{key}</key>");
    let rest = &xml[xml.find(&tag)? + tag.len()..];
    let end = rest.find("</array>")?;
    plist_string(&rest[..end], inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APFS: &str = r#"<dict>
	<key>APFSContainerReference</key>
	<string>disk3</string>
	<key>APFSPhysicalStores</key>
	<array>
		<dict>
			<key>APFSPhysicalStore</key>
			<string>disk0s2</string>
		</dict>
	</array>
	<key>ParentWholeDisk</key>
	<string>disk3</string>
</dict>"#;

    #[test]
    fn finds_the_physical_disk() {
        let store = plist_array_string(APFS, "APFSPhysicalStores", "APFSPhysicalStore");
        assert_eq!(store.as_deref(), Some("disk0s2"));
        assert_eq!(
            plist_string(APFS, "ParentWholeDisk").as_deref(),
            Some("disk3")
        );
        assert_eq!(plist_string(APFS, "Missing"), None);
        assert_eq!(base_disk("disk0s2"), "disk0");
        assert_eq!(base_disk("disk12s1"), "disk12");
        assert_eq!(base_disk("disk7"), "disk7");
    }

    #[test]
    fn report_tracks_heat_and_throttling() {
        let mut d = DriveInfo {
            bsd_name: "disk0".into(),
            model: "TEST SSD".into(),
            interface: "Apple Fabric".into(),
            internal: Some(true),
            solid_state: Some(true),
            health: "Good".into(),
            life_percent: Some(99),
            temperature_celsius: Some(38),
            warning_temperature_celsius: None,
            throttle_events: Some(10),
            throttle_seconds: Some(100),
        };
        let mut r = DriveReport::new(d.clone());
        assert!(!r.throttled());
        d.temperature_celsius = Some(51);
        d.throttle_events = Some(12);
        d.throttle_seconds = Some(104);
        r.update(&d);
        d.temperature_celsius = Some(47);
        r.update(&d);
        assert_eq!(r.max_temperature_celsius, Some(51));
        assert_eq!(r.end_temperature_celsius, Some(47));
        assert_eq!((r.throttle_events, r.throttle_seconds), (2, 4));
        assert!(r.throttled());
        assert_eq!(d.summary(), "TEST SSD (Apple Fabric)");
    }
}
