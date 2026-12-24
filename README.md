`gpui-android-game-physics-lab` is a kitchen-sink demo of physics and 3D inside a [GPUI](https://www.gpui.rs) app on Android. It runs the same scenes on Rapier, Box2D, Box3D and Avian, renders 3D with Bevy, and shows what each one costs, for anyone deciding which of them to build a GPUI game or toy on. It is a proof of concept.

![2D pile, wrecking ball and tweak panel on an Android emulator](docs/screens.png)

# What It Does

- **Runs five engines**: Rapier and Box2D in 2D; Rapier, Box3D and Avian in 3D. Switching keeps the scene, so engines are easy to compare.
- **Eleven scenes**: pile, pyramid, Galton board, chains, ragdolls and soft-body jelly in 2D; pile, wrecking ball, dominoes, rope bridge and cloth in 3D.
- **Answers to touch**: grab and throw a body, pour in new ones, set off a blast that grows while you hold, or circle a 3D scene. Pull or blast hard enough and chains snap, the wrecking ball comes off its cable and cloth rips.
- **Shows nerd stats**: frame-time graph and percentiles, how much of the phone's processor and GPU the app uses from 0 to 100%, physics and render time, contacts, joints, islands, dropped steps, memory and render size.
- **Tweaks everything live**: body count, gravity, bounce, friction, time scale, substeps, step rate, sleeping, zoom, 3D resolution, antialiasing and shadows.
- **Updates itself**: the Android app offers new versions from GitHub Releases and installs them over the old one. Most updates download only what changed.
- **Draws the engine's view**: contact points, velocities, bounding boxes, and colors by speed or sleep.

# How It Works

- Pick 2D or 3D, an engine and a scene from the top of the screen.
- Choose Grab, Spawn or Blast at the bottom left, then touch the scene. Hold Blast for a bigger one: the ring shows what it will hit, and it goes off when you let go. In 3D, Grab circles the scene when it starts on empty space.
- Pause, step once, reset, and open the stats or the tweak panel at the bottom right.

# How it Really Works

- Physics runs in fixed steps, 60 a second by default. A frame runs at most six; the rest are counted as dropped, so a slow phone gets slow motion instead of freezing.
- Changing the body count or restoring the defaults restarts the scene. Every other tweak applies to the running one.
- "Substeps" means solver iterations in Rapier and substeps in the other engines, so equal numbers are not equal work.
- On Android, Bevy draws into a texture on the same GPU device as GPUI and nothing is copied. The "Frame route" tweak switches to copying each frame through memory, to show what that costs.
- On the desktop each 3D frame is always copied, so 3D frame rates there are lower than the engines alone would allow.
- Avian runs in a Bevy world of its own without a renderer, so its physics time excludes drawing.
- The app stops drawing and simulating in the background.
- The Android app fetches a small file from this repository's latest release when it opens, when you tap Check for updates at the end of the tweak panel, and when you return to it more than 15 minutes after the last check. That is its only network use. It downloads a new version only after you tap Update, and checks its size, checksum and signer before installing it.
- An update from one of the last three versions downloads a patch of up to a few megabytes. If that fails, or for an older version, it downloads the whole app, about 26 MB. Patching needs about 240 MB of free space for a moment.
- The first update asks for Android's permission to install apps. Installing closes the app, and it does not reopen by itself.
- Jelly and cloth need soft bodies, which only Rapier has here.
- A chain or cable breaks at the joint that bears the most, by the force each engine reports. The engines disagree about a sudden jerk, so the same blast can snap a cable in one and not in another. At one substep Avian's cable breaks by itself. "Ropes and cloth tear" in the tweak panel turns all of it off.

It has run on an Android emulator and on macOS. It has not been measured on a phone, and there is no iOS build. Linux and Windows are untested.

The [interface glossary](glossary/site/entries.js) names every part of the screen, with a picture or clip of each. From a checkout, serve `glossary/site` over HTTP to browse it.

# Prerequisites

- The released APK needs only an arm64 device on Android 8 or newer
- To build: [Rust](https://rustup.rs) 1.98 or newer
- To build for Android: also the Android SDK with build tools and a platform, the NDK, JDK 11 or newer, [`just`](https://just.systems) and `jq`

# Installation

Desktop:

```sh
cargo install --locked --git https://github.com/alexgorbatchev/gpui-android-game-physics-lab
```

Android: open the [latest release](https://github.com/alexgorbatchev/gpui-android-game-physics-lab/releases/latest) on the phone and install the APK. Later versions arrive in the app.

Android, built from a checkout, with the serial that `adb devices` shows. Android will not replace a released copy with your own build, or the other way round, because the signers differ:

```sh
git clone https://github.com/alexgorbatchev/gpui-android-game-physics-lab
cd gpui-android-game-physics-lab
just setup build
just install emulator-5554
```

# Quick Start

Open the desktop app on a particular engine and scene:

```sh
gpui-android-game-physics-lab box3d wrecking
```

# Configuration

| Argument | Values | Default |
| :--- | :--- | :--- |
| Engine | `rapier2d`, `box2d`, `rapier3d`, `box3d`, `avian3d` | `rapier2d` |
| Scene, 2D | `pile`, `pyramid`, `galton`, `chains`, `ragdolls`, `jelly` (Rapier only) | `pile` |
| Scene, 3D | `heap`, `wrecking`, `dominoes`, `bridge`, `cloth` (Rapier only) | `heap` |

Everything else is in the tweak panel and returns to its defaults when the app restarts.

# Credits

- [GPUI](https://www.gpui.rs) through the `gpui-pre` crates. `vendor/gpui-pre-wgpu` is a modified copy of its renderer, under [Apache-2.0](vendor/gpui-pre-wgpu/LICENSE-APACHE).
- [Rapier](https://rapier.rs), [Box2D and Box3D](https://box2d.org) through `boxdd` and `boxddd`, [Avian](https://github.com/avianphysics/avian) and [Bevy](https://bevy.org).
- [Ely GPUI Components](https://github.com/ELY-Open-Source/Ely-GPUI-Components) for the controls.

# License

[MIT](LICENSE), except `vendor/gpui-pre-wgpu`, which is Apache-2.0.
