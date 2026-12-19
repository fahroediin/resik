#!/usr/bin/env bash
# Shows the admin dialog of a desktop, then cancels it. A login session is needed for that.
set -euo pipefail
test -n "${CI:-}" || { echo "Only for CI." >&2; exit 1; }
mkdir -p pictures
if [ "${1:-}" != session ]; then
  sudo apt-get update -qq
  sudo apt-get install -y -qq ./packages/*.deb policykit-1 policykit-1-gnome xvfb openbox xdotool imagemagick x11-utils gdb zenity gnome-calculator > /dev/null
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
# Seconds until the window of a program shows; its pid is in $window, the window in $found.
show() {
  local name=$1; shift
  "$@" & window=$!
  found=; local start; start=$(date +%s%N)
  for _ in $(seq 400); do
    found=$(xdotool search --onlyvisible --pid $window 2> /dev/null | tail -1) && [ -n "$found" ] && break
    kill -0 $window 2> /dev/null || { echo "FAILED: $name ended"; return; }
    if [ "$name" = cold ] && [ $(( ($(date +%s%N) - start) / 1000000000 )) -ge 4 ] && [ ! -e traced ]; then
      touch traced
      sudo gdb -p $window -batch -ex "bt 40" 2> /dev/null | grep -E "^#" | cut -c1-160 || true
    fi
    sleep 0.1
  done
  echo "start $name: $(( ($(date +%s%N) - start) / 1000000 )) ms, window ${found:-none}"
}
stop() { kill $window || true; wait $window 2> /dev/null || true; }
portal_off() { systemctl --user stop xdg-desktop-portal xdg-desktop-portal-gtk 2> /dev/null || true; sleep 1; }
portal() { busctl --user --timeout=3 call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.Settings Read ss org.freedesktop.appearance color-scheme 2>&1 || true; }
show plain zenity --info --text=plain; stop
echo "portal answers: $(portal)"
show cold resik; stop
show "another GTK app, same portal" gnome-calculator; stop
journalctl --user -u xdg-desktop-portal --no-pager 2> /dev/null | tail -5 || true
# What every desktop has: a portal with its GTK part, which knows the screen.
portal_off
dbus-update-activation-environment --systemd DISPLAY XDG_CURRENT_DESKTOP=GNOME
sudo apt-get install -y -qq xdg-desktop-portal-gtk > /dev/null 2>&1
systemctl --user daemon-reload
echo "portal answers: $(portal)"
show "working portal" resik; stop
portal_off
systemctl --user mask --runtime xdg-desktop-portal > /dev/null 2>&1
show "no portal" resik
env | grep -E "^(DBUS|XDG|GDK|WEBKIT|DISPLAY|HOME)" || true
ps -eo pid,ppid,stat,etimes,args | grep -iE "resik|webkit|dbus|portal" | grep -v grep || true
xwininfo -root -tree | head -40 || true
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
