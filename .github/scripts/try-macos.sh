#!/usr/bin/env bash
# Open the .dmg, check the signature and both architectures, and run the app.
set -euo pipefail
dmg=$(ls packages/*.dmg)
echo "size: $(du -m "$dmg" | cut -f1) MB"
test "$(stat -f %z "$dmg")" -le $((15 * 1024 * 1024))

volume=$(mktemp -d)
hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$volume"
trap 'hdiutil detach "$volume" || true' EXIT
app="$volume/Resik.app"
binary="$app/Contents/MacOS/resik"

codesign --verify --deep --strict --verbose=2 "$app"
codesign --display --verbose=2 "$app" 2>&1 | grep 'Signature=adhoc'
archs=$(lipo -archs "$binary")
echo "architectures: $archs"
[[ $archs == *arm64* && $archs == *x86_64* ]]
test "$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$app/Contents/Info.plist")" = 12.0
test -L "$volume/Applications"

"$binary" --job capabilities | grep '"os":"macos"'
