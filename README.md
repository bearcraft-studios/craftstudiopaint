# Craft Studio Paint

An open-source painting and illustration app for Android tablets, with its own Rust engine and GPU
renderer: a Kotlin / Jetpack Compose interface on Android and the same interface in egui on the
desktop. "Craft Studio Paint" is a working name.

**Status:** just started. A canvas with a pressure pen, an eraser, undo and redo, and a view that
moves, zooms, turns and mirrors, on both apps.

## Layout

| Path | What it is |
|---|---|
| `crates/core` | the app logic: state, commands, pen and touch handling, exported to both apps through UniFFI |
| `crates/engine` | the painting engine: the document, sub tools and strokes (no GPU, no platform code) |
| `crates/gpu` | the GPU renderer (wgpu) |
| `android/` | the Android app (Gradle): a thin Kotlin / Jetpack Compose shell over `crates/core` |
| `desktop/` | the desktop app: a thin egui shell over `crates/core` |
| `docs/` | notes on the architecture |

## Building

```
cargo test --workspace
cargo run -p craftstudiopaint-desktop
cd android && ./gradlew :app:assembleDebug -Pcraftstudiopaint.abis=arm64-v8a
```

The Android build needs Rust with the `aarch64-linux-android` target, cargo-ndk 4, NDK
29.0.14206865 and JDK 17 or newer.

## Licence

MIT OR Apache-2.0, at your option. See [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)
and [`NOTICE`](NOTICE).
