#!/bin/sh
# Package pre-built binaries into dist/Symbiote.app and a zip.
# This script never runs cargo and never downloads anything; it expects target/<profile>/
# to already contain symbiote-app and symbiote. Assumes an arm64 (Apple Silicon) host.
set -eu

cd "$(dirname "$0")/.."

if [ "$#" -gt 1 ]; then
  echo "Usage: $0 [release|debug]" >&2
  exit 2
fi
PROFILE=${1:-release}
case "$PROFILE" in
  release|debug) ;;
  *) echo "Usage: $0 [release|debug]" >&2; exit 2 ;;
esac

BIN="target/$PROFILE"
for name in symbiote-app symbiote; do
  if [ ! -x "$BIN/$name" ]; then
    echo "ERROR: missing built binary '$BIN/$name'." >&2
    echo "Build the $PROFILE binaries first; this script neither builds nor downloads." >&2
    exit 1
  fi
done

# Refuse stale binaries: a source newer than the binary means cargo hasn't rebuilt it, and the
# bundle would quietly ship old code (bugs: symbiote-shell-stale-bundle-binary-001).
stale() { # <binary> <source paths...>
  bin=$1; shift
  newer=$(find "$@" -newer "$bin" -type f \( -name '*.rs' -o -name '*.metal' -o -name 'Cargo.toml' -o -name 'build.rs' \) -print -quit)
  if [ -n "$newer" ] || [ Cargo.lock -nt "$bin" ]; then
    echo "ERROR: '$bin' is older than its sources (${newer:-Cargo.lock})." >&2
    echo "Run: cargo build$([ "$PROFILE" = release ] && echo ' --release')" >&2
    exit 1
  fi
}
stale "$BIN/symbiote-app" crates vendor
stale "$BIN/symbiote" crates/core

# Read version from the [workspace.package] table only, not a crate's [package].
VERSION=$(awk '
  /^\[workspace\.package\]/ { in_ws = 1; next }
  /^\[/                     { in_ws = 0 }
  in_ws && /^version[[:space:]]*=/ { print; exit }
' Cargo.toml | sed -e 's/^version[[:space:]]*=[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's/^"//' -e 's/"$//')
if [ -z "$VERSION" ]; then
  echo "ERROR: could not read version from [workspace.package] in Cargo.toml." >&2
  exit 1
fi

APP=dist/Symbiote.app
ZIP="dist/Symbiote-$VERSION-macos-arm64.zip"
ICON_SOURCE=crates/app/assets/symbiote-app-icon.png

# Build all standard macOS icon sizes from the source artwork.
ICON_TMP=$(mktemp -d)
trap 'rm -rf "$ICON_TMP"' EXIT
ICONSET="$ICON_TMP/Symbiote.iconset"
mkdir "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$ICON_SOURCE" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  doubled=$((size * 2))
  sips -z "$doubled" "$doubled" "$ICON_SOURCE" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$ICON_TMP/Symbiote.icns"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Symbiote</string>
  <key>CFBundleIdentifier</key>
  <string>com.example.symbiote</string>
  <key>CFBundleExecutable</key>
  <string>symbiote-app</string>
  <key>CFBundleIconFile</key>
  <string>Symbiote.icns</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>$VERSION</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

plutil -lint "$APP/Contents/Info.plist"

cp "$BIN/symbiote-app" "$APP/Contents/MacOS/symbiote-app"
cp "$BIN/symbiote" "$APP/Contents/MacOS/symbiote"
cp "$ICON_TMP/Symbiote.icns" "$APP/Contents/Resources/"
chmod 755 "$APP/Contents/MacOS/symbiote-app" "$APP/Contents/MacOS/symbiote"
cp -R tracks/ "$APP/Contents/Resources/tracks"
cp -R challenges/ "$APP/Contents/Resources/challenges"
cp -R reference/ "$APP/Contents/Resources/reference"
cp docs/USER-GUIDE.md "$APP/Contents/Resources/"

# Ad-hoc signature only: no Developer ID identity and no notarization. Choosing an
# identity and notarizing remain open operator decisions (STATUS.md#open-decisions).
codesign --force --deep --sign - "$APP"

rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"
echo "Bundle: $APP"
echo "Zip: $ZIP"
shasum -a 256 "$ZIP"
