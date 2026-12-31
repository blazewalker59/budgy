#!/bin/sh
# Builds the iPhone app for the simulator, installs it on DEVICE and opens it, on the demo.
#   [DEVICE="iPhone 17e"] [CONFIG=Release] ios/run.sh
# Development only: under its own id, signed for no team.
set -e
cd "$(dirname "$0")/.."
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
ID=bid.budgy.phone.dev
DEVICE="${DEVICE:-iPhone 17e}" CONFIG="${CONFIG:-Debug}"
xcodebuild -quiet -project ios/Budgy.xcodeproj -scheme Budgy -configuration "$CONFIG" -sdk iphonesimulator \
  -destination "generic/platform=iOS Simulator" -derivedDataPath target/xcode build \
  BUDGY_BUNDLE_ID="$ID" CODE_SIGN_ENTITLEMENTS= CODE_SIGN_IDENTITY=- CODE_SIGN_STYLE=Manual DEVELOPMENT_TEAM=
xcrun simctl bootstatus "$DEVICE" -b >/dev/null
xcrun simctl terminate "$DEVICE" "$ID" 2>/dev/null || true
xcrun simctl install "$DEVICE" "target/xcode/Build/Products/$CONFIG-iphonesimulator/Budgy.app"
xcrun simctl launch "$DEVICE" "$ID"
