set dotenv-load := false
set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

app := "io.github.alexgorbatchev.gpuiandroidgamephysicslab"

default:
    @just --list

# Prepare the Rust target; the Android SDK, NDK and JDK come from the machine.
setup:
    rustup target add aarch64-linux-android
    rustup component add clippy rustfmt
    cargo fetch --locked

# Run on the desktop, for example `just run avian3d bridge`.
[positional-arguments]
run *args:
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

check: fmt-check lint lint-android

clean:
    cargo clean
    rm -rf dist
