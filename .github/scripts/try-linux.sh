#!/usr/bin/env bash
# Install the .deb, run it, remove it; run the AppImage; read the .rpm.
set -euo pipefail
appimage=$(ls packages/*.AppImage) deb=$(ls packages/*.deb) rpm=$(ls packages/*.rpm)
mb() { echo $(($(stat -c %s "$1") / 1048576)); }
echo "AppImage $(mb "$appimage") MB, deb $(mb "$deb") MB, rpm $(mb "$rpm") MB"
test "$(mb "$appimage")" -le 90
test "$(mb "$deb")" -le 15
test "$(mb "$rpm")" -le 15

sudo apt-get install -y "./$deb"
test "$(command -v resik)" = /usr/bin/resik
resik --job capabilities | grep '"os":"linux"'
desktop=$(dpkg -L resik | grep '\.desktop$')
cat "$desktop"
grep -q '^Name=Resik$' "$desktop"
sudo apt-get remove -y resik
test ! -e /usr/bin/resik

chmod +x "$appimage"
"$appimage" --appimage-extract-and-run --job capabilities | grep '"os":"linux"'

rpm -qip "$rpm"
rpm -qlp "$rpm" | grep -x /usr/bin/resik
