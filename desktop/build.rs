//! The desktop app's version is the Android app's (craftstudiopaint.version in android/gradle.properties,
//! the one number a release is tagged with; in a nightly its whole name,
//! CRAFTSTUDIOPAINT_APP_VERSION), given to the code as CRAFTSTUDIOPAINT_VERSION. The Windows
//! .exe carries it with the app's name and icon, for Explorer, the task bar and shortcuts.

const PROPERTIES: &str = "../android/gradle.properties";
/// The app's icon at 16 to 256 pixels, the small drawing to 32 (`tools/icons/app_icon.py` draws it
/// from `assets/icons/app/craftstudiopaint.svg`).
const ICON: &str = "../assets/icons/app/craftstudiopaint.ico";

fn main() {
    println!("cargo:rerun-if-changed={PROPERTIES}");
    println!("cargo:rerun-if-changed={ICON}");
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
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // the numbers Windows compares (1.2.3 of 1.2.3-beta), each in 16 bits
        let numbers = version.split([',', '-', '+']).next().unwrap_or_default();
        let packed = numbers
            .split('.')
            .take(3)
            .chain(std::iter::repeat("0"))
            .take(4)
            .fold(0u64, |packed, part| (packed << 16) | part.parse::<u64>().unwrap_or(0).min(0xFFFF));
        // the system's OpenGL is loaded once a start comes to it, not at every start (60 ms)
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:opengl32.dll");
            println!("cargo:rustc-link-arg-bins=delayimp.lib");
        }
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon(ICON)
            .set("ProductName", "Craft Studio Paint")
            .set("FileDescription", "Craft Studio Paint")
            .set("ProductVersion", &version)
            .set("FileVersion", &version)
            .set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed)
            .set_version_info(winresource::VersionInfo::FILEVERSION, packed);
        if let Err(e) = resource.compile() {
            println!("cargo:warning=the app's version wasn't put in the .exe: {e}");
        }
    }
}
