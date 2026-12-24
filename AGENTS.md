# gpui-android-game-physics-lab

POC mode: merge directly to main; skip tests unless requested.

A GPUI app for Android, with a desktop build, that runs the same 2D and 3D scenes on several physics engines and renders 3D with Bevy.

## Commands

- `just run [ENGINE [SCENE]]`: desktop build, for example `just run avian3d bridge`
- `just build`: arm64 APK in `dist/`, signed with a key generated on first use
- `just install SERIAL`: install and start that APK
- `just release NOTES.md`: publish the version in `Cargo.toml`; see Releases
- `just screenshots list` and `just screenshots capture DIR [SCENE]...`: render interface states without a display
- `just glossary [CODE...]`: photograph the interface glossary again
- `just check`: formatting, Clippy for the host and Android, and the glossary's consistency; run it before publishing changes

Verify a visual or touch change in the running app on Android as well as the desktop build. The two render 3D by different routes, so one working proves nothing about the other.

## Contracts

- Every engine implements the shared world trait. A flat scene is one with z at 0 and turns about z. Put engine-specific behavior behind the trait, never in a scene.
- On Android, Bevy renders on GPUI's own GPU device, and GPUI draws the resulting texture beneath its scene. On the desktop GPUI uses Metal, so Bevy gets a device of its own and each frame is copied back.
- Bevy replaces the device's error callbacks with ones that report nowhere. Take them back after Bevy starts, or GPU errors vanish.
- Both devices must request the adapter-specific texture format feature. Without it Bevy's pipelines fail validation and 3D shows only a clear color.
- GPUI turns a finger's drag into scrolling unless a listener claims it at touch-down. The scene and the tweak sliders each claim theirs.
- Stop requesting frames while the Android window is inactive.

## Interface glossary

`glossary/` names the parts of the interface, and a code such as `N01` in a request refers to its entry in `glossary/site/entries.js`. A change to the interface updates the glossary in the same commit:

- Changed part: refresh its media with `just glossary CODE...` and correct its text.
- New part worth naming: add an entry and its capture under the next unused code.
- Removed part: delete its entry, capture and media, and add its code to `retired`. Codes are permanent; never renumber or reuse one.

How the pictures are made:

- The pictures come from the scenes in `examples/screenshots.rs`, which run on GPUI's simulated clock. Anything that moves reads that clock, never `Instant::now`, or the pictures differ on every run.
- The scenes render the desktop build. Its interface matches Android's except for the "Frame route" tweak.
- `devhost start --detach` serves the page.

## Releases

Installed copies offer whatever GitHub's latest release holds, so a release reaches phones without further approval.

1. Raise `version` in `Cargo.toml` and refresh `Cargo.lock`. `android/package.sh` derives Android's version code from it, which allows two digits each for minor and patch.
2. Commit and push to `main`.
3. Write user-facing notes, which the app shows as plain text, and run `RELEASE_KEYSTORE=<key> just release NOTES.md`.

- Sign every release with the key that matches `android/release-cert.pem`; `android/release.sh` refuses any other. Another signer cannot replace an installed copy, and uninstalling to get around that needs the owner's approval.
- Never commit a private key.
- Attach the APK, `update.json` and its patches to the same release, and never edit or remove a published APK: the manifest records its checksum, and the next releases make patches from it. `android/release.sh` makes patches from the last three releases.
- Before releasing a change to the update card, the updater version or the manifest, install an older version signed with the release key and update it from a published release.

## Vendored renderer

`vendor/gpui-pre-wgpu` is the published crate with external texture support added. Files that differ carry a "Modified for gpui-android-game-physics-lab" line at the top; keep that line on any file you change there, and keep `LICENSE-APACHE`. The crate version must match the `gpui-pre` version in `Cargo.lock`.

## Emulator limits

macOS emulators spend most of a 3D frame on Vulkan round trips to the host, and a busy host drops them to a few frames a second. Compare engines by the physics figure, and take frame rates only from a phone or an idle host. An intermittent GPU page fault in the emulator's own process can end it as 3D starts.
