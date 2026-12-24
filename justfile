set dotenv-load := false
set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

app := "io.github.alexgorbatchev.gpuiandroidgamephysicslab"

# Where a Linux machine without the development packages finds libxkbcommon.
export LIBRARY_PATH := justfile_directory() / ".cache/linkdeps" + ":" + env("LIBRARY_PATH", "")

default:
    @just --list

# Prepare the Rust target; the Android SDK, NDK and JDK come from the machine.
setup:
    rustup target add aarch64-linux-android
    rustup component add clippy rustfmt
    cargo fetch --locked

# Give the linker the names it looks for when Linux has only the runtime libraries.
_linkdeps:
    #!/usr/bin/env bash
    set -euo pipefail
    [[ $(uname) == Linux ]] || exit 0
    mkdir -p .cache/linkdeps
    for name in libxkbcommon libxkbcommon-x11; do
        found=$(PATH="$PATH:/sbin" ldconfig -p | awk -v name="$name.so.0" '$1 == name && !seen++ { print $NF }')
        [[ -z $found ]] || ln -sfn "$found" ".cache/linkdeps/$name.so"
    done

# Run on the desktop, for example `just run avian3d bridge`.
[positional-arguments]
run *args: _linkdeps
    cargo run --release --locked -- "$@"

# Package the arm64 APK into dist/.
build:
    bash android/package.sh

# Install the packaged APK on a device or emulator and start it.
install $serial:
    adb -s "$serial" install -r dist/gpui-android-game-physics-lab-arm64-v8a.apk
    adb -s "$serial" shell am start -W -n {{ app }}/dev.gpui.mobile.LabActivity

# Publish the version in Cargo.toml to GitHub, where installed copies find it. Needs RELEASE_KEYSTORE.
release $notes:
    bash android/release.sh "$notes"

# Render interface states to PNG files without a display: `just screenshots list` or `capture DIR [SCENE]...`.
[positional-arguments]
screenshots *args: _linkdeps
    cargo run --quiet --locked --example screenshots -- "$@"

# Photograph the glossary's entries again, all of them or the given codes. Needs Node 22 and an ffmpeg with libwebp, which Homebrew has in `ffmpeg-full`.
[positional-arguments]
glossary *codes:
    node glossary/refresh.mjs "$@"

# Check that the glossary's entries, captures, code and media agree.
glossary-check:
    node glossary/refresh.mjs --offline

fmt:
    cargo fmt
    just --fmt

fmt-check:
    cargo fmt -- --check
    just --fmt --check

lint:
    cargo clippy --all-targets --locked -- -D warnings

lint-android:
    source android/env.sh; cargo clippy --release --target aarch64-linux-android --locked -- -D warnings

check: fmt-check lint lint-android glossary-check

clean:
    cargo clean
    rm -rf dist
