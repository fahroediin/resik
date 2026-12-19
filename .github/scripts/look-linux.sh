#!/usr/bin/env bash
# Shows the admin dialog of a desktop, then cancels it. A login session is needed for that.
set -euo pipefail
test -n "${CI:-}" || { echo "Only for CI." >&2; exit 1; }
mkdir -p pictures
if [ "${1:-}" != session ]; then
  sudo apt-get update -qq
  sudo apt-get install -y -qq ./packages/*.deb policykit-1 policykit-1-gnome xvfb openbox xdotool imagemagick > /dev/null
  sudo systemd-run --wait --pipe --quiet --uid="$USER" -p PAMName=login -p WorkingDirectory="$PWD" -E CI=1 \
    /bin/bash .github/scripts/look-linux.sh session > pictures/log.txt 2>&1 || true
  cat pictures/log.txt
  grep -q '^ok: cancelled' pictures/log.txt
  exit
fi
loginctl list-sessions --no-legend
export DISPLAY=:7
Xvfb :7 -screen 0 1280x800x24 & sleep 2
openbox & sleep 1
/usr/lib/policykit-1-gnome/polkit-gnome-authentication-agent-1 & sleep 2
resik & window=$!
sleep 10
import -window root pictures/linux-window.png
resik --job elevation-check & job=$!
sleep 5
import -window root pictures/linux-dialog.png
xdotool search --onlyvisible --name . getwindowname %@ || true
xdotool key Escape
for _ in $(seq 20); do kill -0 $job 2> /dev/null || break; sleep 1; done
if kill -0 $job 2> /dev/null; then echo "FAILED: still waiting"; kill $job; code=99; else code=0; wait $job || code=$?; fi
echo "elevation-check ended with $code"
[ $code = 3 ] && echo "ok: cancelled" || true
kill $window; kill %1 %2 %3 2> /dev/null || true
