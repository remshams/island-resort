#!/bin/sh
# Builds dist/Island Resort.app for the kind of Mac this runs on.
set -eu
cd "$(dirname "$0")/.."

cargo build --release --locked --package island-resort
app="dist/Island Resort.app"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp "${CARGO_TARGET_DIR:-target}/release/island-resort" "$app/Contents/MacOS/"
cat >"$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Island Resort</string>
    <key>CFBundleIdentifier</key><string>io.github.remshams.island-resort</string>
    <key>CFBundleExecutable</key><string>island-resort</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.simulation-games</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
# Without a signature, Macs with Apple silicon refuse to start it.
codesign --force --sign - "$app"
echo "$app"
