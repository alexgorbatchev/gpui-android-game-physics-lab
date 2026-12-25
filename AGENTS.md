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

Verify a visual or touch change in the running app on Android as well as the desktop build. The two render 3D by different routes, so one working proves nothing about the other. An emulator is enough for the Android check. Don't tell the user that a check ran on one or that no phone was used; do report a check that failed or didn't run.

## Contracts

- Every engine implements the shared world trait. A flat scene is one with z at 0 and turns about z. Put engine-specific behavior behind the trait, never in a scene.
- On Android, Bevy renders on GPUI's own GPU device, and GPUI draws the resulting texture beneath its scene. On the desktop GPUI uses Metal, so Bevy gets a device of its own and each frame is copied back.
- Bevy replaces the device's error callbacks with ones that report nowhere. Take them back after Bevy starts, or GPU errors vanish.
- Both devices must request the adapter-specific texture format feature. Without it Bevy's pipelines fail validation and 3D shows only a clear color.
- GPUI turns a finger's drag into scrolling unless a listener claims it at touch-down. The scene and the tweak sliders each claim theirs.
- Stop requesting frames while the Android window is inactive.
- Give no mesh tangents, so use no normal maps. Drawing a mesh with tangents makes the GPU fault in the emulator. Model the relief instead, as `src/stage/die.rs` does.
- Never call Java while GPUI paints. GPUI paints on stacks of its own, and Java may take such a call for a stack overflow. `src/android.rs` has a thread for these calls.

## Interface glossary

Codes such as `N01` refer to entries in `glossary/site/entries.js`; `glossary/captures.mjs` names their source. In the same commit as an interface change, run `just glossary CODE...` for the changed parts, look at the new pictures and correct the text. Give a new part an entry and a capture. For a removed part, delete its entry, capture and media, and add its code to `retired`. Never renumber or reuse a code.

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
