//! Prints the drive behind each volume and the benchmark warnings: `cargo run --example drive`.
fn main() {
    for v in diskmark_core::list_volumes().unwrap_or_default() {
        let drive = diskmark_core::drive::drive_for_device(&v.volume.device);
        println!("{} ({}): {:?}", v.volume.name, v.volume.device, drive);
        for c in diskmark_core::conditions::check(&v.volume.mount_point) {
            println!("  warning: {}", c.message);
        }
    }
}
