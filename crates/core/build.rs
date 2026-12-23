//! The version the app shows (About, the log), given to the code as CRAFTSTUDIOPAINT_VERSION:
//! craftstudiopaint.version in android/gradle.properties, or CRAFTSTUDIOPAINT_APP_VERSION when the
//! Release workflow or Gradle names another (a nightly's whole name).

const PROPERTIES: &str = "../../android/gradle.properties";

fn main() {
    println!("cargo:rerun-if-changed={PROPERTIES}");
    println!("cargo:rerun-if-env-changed=CRAFTSTUDIOPAINT_APP_VERSION");
    let version = std::env::var("CRAFTSTUDIOPAINT_APP_VERSION")
        .ok()
        .or_else(|| {
            std::fs::read_to_string(PROPERTIES).ok().and_then(|text| {
                text.lines().find_map(|l| l.trim().strip_prefix("craftstudiopaint.version=").map(str::to_owned))
            })
        })
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| std::env::var("CARGO_PKG_VERSION").unwrap_or_default());
    println!("cargo:rustc-env=CRAFTSTUDIOPAINT_VERSION={version}");
}
