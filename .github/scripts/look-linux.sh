#!/usr/bin/env bash
# Shows the admin dialog of a desktop, then cancels it. A login session is needed for that.
set -euo pipefail
test -n "${CI:-}" || { echo "Only for CI." >&2; exit 1; }
mkdir -p pictures
if [ "${1:-}" != session ]; then
  sudo apt-get update -qq
  sudo apt-get install -y -qq ./packages/*.deb policykit-1 policykit-1-gnome xvfb openbox xdotool imagemagick x11-utils gdb zenity > /dev/null
  sudo systemd-run --wait --pipe --quiet --uid="$USER" -p PAMName=login -p WorkingDirectory="$PWD" -E CI=1 \
    /bin/bash .github/scripts/look-linux.sh session > pictures/log.txt 2>&1 || true
  cat pictures/log.txt
  grep -q '^ok: cancelled' pictures/log.txt
  exit
fi
loginctl list-sessions --no-legend
export DISPLAY=:7
Xvfb :7 -screen 0 1024x600x24 & sleep 2
openbox & sleep 1
/usr/lib/policykit-1-gnome/polkit-gnome-authentication-agent-1 & sleep 2
# Without a desktop, the first GTK app of a session waits for the portal; measure that apart.
zenity --info --text=plain & plain=$!
for second in $(seq 60); do
  xdotool search --onlyvisible --pid $plain > /dev/null 2>&1 && break
  sleep 1
done
echo "a plain GTK app shows after $second seconds"
kill $plain || true
resik & window=$!
found=
for second in $(seq 60); do
  found=$(xdotool search --onlyvisible --pid $window 2> /dev/null | tail -1) && [ -n "$found" ] && break
  kill -0 $window 2> /dev/null || { code=0; wait $window || code=$?; echo "FAILED: resik ended with $code"; break; }
  sleep 1
done
echo "window '${found:-none}' after $second seconds"
env | grep -E "^(DBUS|XDG|GDK|WEBKIT|DISPLAY|HOME)" || true
ps -eo pid,ppid,stat,etimes,args | grep -iE "resik|webkit|dbus|portal" | grep -v grep || true
xwininfo -root -tree | head -40 || true
if [ -z "$found" ] && kill -0 $window 2> /dev/null; then
  sudo cat /proc/$window/wchan; echo
  sudo gdb -p $window -batch -ex "thread apply all bt 25" 2> /dev/null | grep -E "^(Thread|#)" | head -80 || true
fi
sleep 5
import -window root pictures/linux-window.png
for page in 2 3 4 5 6; do
  [ -n "$found" ] || break
  xdotool windowactivate --sync "$found" key "ctrl+$page" || true
  sleep 5
  import -window root "pictures/linux-$page.png"
done
resik --job elevation-check & job=$!
sleep 5
import -window root pictures/linux-dialog.png
xdotool search --onlyvisible --name . getwindowname %@ || true
xdotool key Escape
for _ in $(seq 20); do kill -0 $job 2> /dev/null || break; sleep 1; done
if kill -0 $job 2> /dev/null; then echo "FAILED: still waiting"; kill $job; code=99; else code=0; wait $job || code=$?; fi
echo "elevation-check ended with $code"
[ $code = 3 ] && echo "ok: cancelled" || true
kill $window || true; kill %1 %2 %3 2> /dev/null || true
