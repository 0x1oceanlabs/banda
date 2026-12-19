#!/usr/bin/env bash
# Builds the frame's Android app, a release for arm64 signed by the debug
# key, and says where the APK is. A heavy build: on a server, not a laptop.
#
#   client/phone/scripts/android.sh
#
# Needs what `link-android.sh` needs, a JDK 17 and the Android SDK
# (ANDROID_HOME), and the repository's own `pnpm install` done, since the
# contract and the core are read where they lie.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$here/.."
scripts/link-android.sh arm64-v8a
scripts/page.sh android
pnpm install --frozen-lockfile
# The native project is written from app.json each time, never kept.
pnpm exec expo prebuild --platform android --clean --no-install
(cd android && ./gradlew --quiet assembleRelease -PreactNativeArchitectures=arm64-v8a)
ls -l android/app/build/outputs/apk/release/app-release.apk
