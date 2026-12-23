# gpui-physics-lab

POC mode: merge directly to main; skip tests unless requested.

A GPUI app for Android, with a desktop build, that runs the same 2D and 3D scenes on several physics engines and renders 3D with Bevy.

## Commands

- `just run [ENGINE [SCENE]]`: desktop build, for example `just run avian3d bridge`
- `just build`: arm64 APK in `dist/`, signed with a key generated on first use
- `just install SERIAL`: install and start that APK
- `just check`: formatting and Clippy for the host and Android; run it before publishing changes

Verify a visual or touch change in the running app on Android as well as the desktop build. The two render 3D by different routes, so one working proves nothing about the other.

## Contracts

- Every engine implements the shared world trait. A flat scene is one with z at 0 and turns about z. Put engine-specific behavior behind the trait, never in a scene.
- On Android, Bevy renders on GPUI's own GPU device, and GPUI draws the resulting texture beneath its scene. On the desktop GPUI uses Metal, so Bevy gets a device of its own and each frame is copied back.
- Bevy replaces the device's error callbacks with ones that report nowhere. Take them back after Bevy starts, or GPU errors vanish.
- Both devices must request the adapter-specific texture format feature. Without it Bevy's pipelines fail validation and 3D shows only a clear color.
- GPUI turns a finger's drag into scrolling unless a listener claims it at touch-down. The scene and the tweak sliders each claim theirs.
- Stop requesting frames while the Android window is inactive.

## Vendored renderer

`vendor/gpui-pre-wgpu` is the published crate with external texture support added. Files that differ carry a "Modified for gpui-physics-lab" line at the top; keep that line on any file you change there, and keep `LICENSE-APACHE`. The crate version must match the `gpui-pre` version in `Cargo.lock`.

## Emulator limits

macOS emulators spend most of a 3D frame on Vulkan round trips to the host, and a busy host drops them to a few frames a second. Compare engines by the physics figure, and take frame rates only from a phone or an idle host. An intermittent GPU page fault in the emulator's own process can end it as 3D starts.
