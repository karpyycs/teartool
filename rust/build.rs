//! Puts the version from Cargo.toml into the exe, and embeds the bundled power plan and NVIDIA
//! profile when they are present. Both are optional:
//! without them the app still builds and looks for user-supplied copies at runtime.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    for (file, cfg) in [
        ("assets/profiles/tear_power_plan.pow", "has_embedded_power_plan"),
        ("assets/profiles/tear_nvidia_profile.nip", "has_embedded_nvidia_profile"),
    ] {
        println!("cargo:rerun-if-changed={file}");
        println!("cargo:rustc-check-cfg=cfg({cfg})");
        // The web build is public, so the profiles must never end up in it.
        if windows && std::path::Path::new(file).is_file() {
            println!("cargo:rustc-cfg={cfg}");
        }
    }
    if windows {
        winresource::WindowsResource::new()
            .set("ProductName", "Tear")
            .set("FileDescription", "Tear")
            .set("OriginalFilename", "tear.exe")
            .compile()
            .expect("the version resource needs rc.exe from the Windows SDK");
    }
}
