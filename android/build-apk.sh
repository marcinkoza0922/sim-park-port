#!/usr/bin/env bash
set -euo pipefail

# Builds libpark_android.so (arm64-v8a) via cargo-ndk and packages the Android APK with Gradle.
# Usage: ./android/build-apk.sh [debug|release]

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MODE="${1:-release}"

if ! command -v cargo-ndk >/dev/null 2>&1; then
    echo "error: cargo-ndk is required (install with: cargo install cargo-ndk)" >&2
    exit 1
fi

CARGO_FLAGS=()
GRADLE_TASK="assembleDebug"
if [[ "$MODE" == "release" ]]; then
    CARGO_FLAGS+=(--release)
    GRADLE_TASK="assembleRelease"
fi

echo "==> Building libpark_android.so ($MODE, arm64-v8a)"
(
    cd "$ROOT"
    cargo ndk -t arm64-v8a --platform 26 -o android/app/src/main/jniLibs \
        build "${CARGO_FLAGS[@]}" -p park-android
)

if [[ -x "$ROOT/android/gradlew" ]]; then
    echo "==> Packaging APK with ./gradlew $GRADLE_TASK"
    (cd "$ROOT/android" && ./gradlew "$GRADLE_TASK")
elif command -v gradle >/dev/null 2>&1; then
    echo "==> Packaging APK with gradle $GRADLE_TASK"
    (cd "$ROOT/android" && gradle "$GRADLE_TASK")
else
    echo "==> Built libpark_android.so into android/app/src/main/jniLibs/arm64-v8a/"
    echo "    Open android/ in Android Studio or install Gradle to run '$GRADLE_TASK'."
fi
