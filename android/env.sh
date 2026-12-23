# Toolchain variables for building Android targets. Source it from the repository root.
export ANDROID_HOME="${ANDROID_HOME:-$([[ $(uname) == Darwin ]] && echo "$HOME/Library/Android/sdk" || echo "$HOME/Android/Sdk")}"
latest() { find "$1" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -1; }
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(latest "$ANDROID_HOME/ndk")}"
llvm=$(latest "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt")/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$llvm/aarch64-linux-android26-clang"
# 16 KB pages for Android 15 and later.
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export CXX_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER++"
export AR_aarch64_linux_android="$llvm/llvm-ar"
export RANLIB_aarch64_linux_android="$llvm/llvm-ranlib"
export RUST_FONTCONFIG_DLOPEN=on
