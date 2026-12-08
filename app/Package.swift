// swift-tools-version:5.9
//
// The DiskMark app. It links the Rust core as a static library
// (target/release/libdiskmark_ffi.a), so build it with scripts/build-app.sh, which
// compiles the Rust part first and passes the library path to the linker.

import PackageDescription

let package = Package(
    name: "DiskMark",
    platforms: [.macOS(.v13)],
    targets: [
        // C declarations of the Rust core (crates/diskmark-ffi/include/diskmark.h).
        .systemLibrary(name: "CDiskMark", path: "Sources/CDiskMark"),
        .executableTarget(
            name: "DiskMark",
            dependencies: ["CDiskMark"],
            path: "Sources/DiskMark",
            // The core reads drive data through DiskInfo's engine, which uses IOKit.
            linkerSettings: [
                .linkedFramework("IOKit"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
    ]
)
