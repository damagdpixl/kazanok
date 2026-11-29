#!/usr/bin/env bash
# Builds the signed release APK and writes dist/kazanok-<version>.apk + SHA256SUMS.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
: "${JAVA_HOME:?set JAVA_HOME to a JDK 17}"
GRADLE="${GRADLE:-gradle}"
VERSION="$(grep -o 'versionName "[^"]*"' "$ROOT/app/build.gradle" | head -1 | cut -d'"' -f2)"

# The build falls back to an unsigned APK without it; better to stop here than ship one.
[ -f "$ROOT/keystore.properties" ] || { echo "missing $ROOT/keystore.properties"; exit 1; }

echo "== APK (assembleRelease, R8) =="
cd "$ROOT"
export JAVA_HOME
"$GRADLE" assembleRelease --no-daemon

echo "== dist/ =="
mkdir -p dist
cp app/build/outputs/apk/release/app-release.apk "dist/kazanok-$VERSION.apk"
( cd dist && sha256sum "kazanok-$VERSION.apk" > SHA256SUMS )

echo
ls -la "$ROOT/dist"
cat "$ROOT/dist/SHA256SUMS"
