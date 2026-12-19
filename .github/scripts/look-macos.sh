#!/usr/bin/env bash
# Opens the app from the .dmg and takes a picture of every main page.
set -euo pipefail
test -n "${CI:-}" || { echo "Only for CI." >&2; exit 1; }
mkdir -p pictures
hdiutil attach -nobrowse -mountpoint /tmp/resik-dmg packages/*.dmg > /dev/null
cp -R /tmp/resik-dmg/*.app /Applications/
hdiutil detach /tmp/resik-dmg > /dev/null
app=$(ls -d /Applications/[Rr]esik.app)
open "$app"
sleep 12
pid=$(pgrep -f "$app/Contents/MacOS" | head -1)
echo "running as $pid"
osascript -e 'tell application "System Events"' -e "get {position, size} of window 1 of (first process whose unix id is $pid)" -e 'end tell' || true
for page in 1 2 3 4 5 6; do
  osascript -e 'tell application "System Events"' -e "set frontmost of (first process whose unix id is $pid) to true" \
    -e "keystroke \"$page\" using command down" -e 'end tell' || echo "no keys for page $page"
  sleep 7
  screencapture -x "pictures/mac-$page.png"
done
kill -0 "$pid"
ps -o rss=,command= -p "$pid"
ls "$HOME/Library/Logs/DiagnosticReports" 2> /dev/null | grep -i resik && exit 1 || echo "no crash reports"
osascript -e 'tell application "System Events"' -e "keystroke \"q\" using command down" -e 'end tell' || true
sleep 3
if kill -0 "$pid" 2> /dev/null; then echo "FAILED: Cmd+Q does not close it"; else echo "ok: Cmd+Q closes it"; fi
