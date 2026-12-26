#!/usr/bin/env bash
# Build the iOS app from Windows: the Rust core here, the Swift app on the Mac over SSH.
set -euo pipefail

HOST="${DAYLEAF_MAC_HOST:-macos}"
REMOTE_DIR="${DAYLEAF_MAC_DIR:-projects/dayleaf}" # relative to the home directory on the Mac
DEVICE="${DAYLEAF_SIMULATOR:-iPhone 17}"
TARGET=x86_64-apple-ios # the simulator of an x86_64 Mac
LIB="target/$TARGET/release/libdayleaf_mobile_ffi.a"

cd "$(dirname "$0")/.."

if [[ -n "$(git status --porcelain --untracked-files=no)" ]]; then
  echo "Commit your changes first: the Mac gets the current commit." >&2
  exit 1
fi
BRANCH="$(git symbolic-ref --short HEAD)"
COMMIT="$(git rev-parse HEAD)"

echo "Building the Rust core for $TARGET"
IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo rustc --locked --release -p dayleaf-mobile-ffi \
  --target "$TARGET" --crate-type staticlib

echo "Sending $BRANCH to $HOST"
# A ref of its own, so that the push never touches what is checked out on the Mac.
git push --quiet "$HOST:$REMOTE_DIR" "+HEAD:refs/windows/$BRANCH"
ssh "$HOST" "mkdir -p '$REMOTE_DIR/target/$TARGET/release'"
scp -q "$LIB" "$HOST:$REMOTE_DIR/$LIB"

echo "Building and opening the app on $DEVICE"
ssh "$HOST" bash -s -- "'$REMOTE_DIR'" "'$BRANCH'" "'$COMMIT'" "'$DEVICE'" <<'REMOTE'
set -euo pipefail
cd "$HOME/$1"
# Both stop, and change nothing, when they would overwrite work done on the Mac.
git checkout --quiet "$2"
git merge --quiet --ff-only "$3"

cd ios
"$HOME/tools/xcodegen/bin/xcodegen" generate --quiet
ID="$(xcrun simctl list devices available | grep -F "    $4 (" | head -1 | grep -oE '[0-9A-F-]{36}')"
xcrun simctl bootstatus "$ID" -b >/dev/null
open -a Simulator
if ! xcodebuild build -project Dayleaf.xcodeproj -scheme Dayleaf -destination "id=$ID" \
  -derivedDataPath build MARKETING_VERSION="$(tr -d '[:space:]' < ../VERSION)" > build.log 2>&1; then
  grep -E "error:|\*\* " build.log || tail -30 build.log
  exit 1
fi
xcrun simctl install "$ID" build/Build/Products/Debug-iphonesimulator/Dayleaf.app
xcrun simctl launch --terminate-running-process "$ID" io.github.tavricccc.dayleaf
REMOTE
