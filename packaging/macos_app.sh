#!/bin/bash
# Wrap the macOS binary in "Rusty AutoClicker.app", so that it has an icon and
# opens without a Terminal window.
#
# Usage, from the repository's root: packaging/macos_app.sh <binary> <version> <output folder>
set -euo pipefail

binary=$1
version=$2
app="$3/Rusty AutoClicker.app"
icon=assets/icon-1092x1092.png

mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/rusty-autoclicker"
chmod 755 "$app/Contents/MacOS/rusty-autoclicker"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/icon.iconset"
for size in 16 32 128 256 512; do
  double=$((size * 2))
  sips -z $size $size "$icon" --out "$work/icon.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z $double $double "$icon" --out "$work/icon.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns -o "$app/Contents/Resources/icon.icns" "$work/icon.iconset"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>rusty-autoclicker</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundleIdentifier</key><string>io.github.mrtanoshii.rusty-autoclicker</string>
  <key>CFBundleName</key><string>Rusty AutoClicker</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc: not a real identity, but Apple Silicon refuses to run unsigned code
codesign --force --sign - "$app"
codesign --verify --strict "$app"
