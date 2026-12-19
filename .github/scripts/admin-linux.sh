#!/usr/bin/env bash
# Admin actions through a real pkexec, and a real ClamAV scan. Only for a throwaway CI machine.
set -euo pipefail
test -n "${CI:-}" || { echo "Only for CI: this changes the system." >&2; exit 1; }
failed=0
check() { if eval "$2"; then echo "ok: $1"; else echo "FAILED: $1"; failed=1; fi; }

sudo apt-get update -qq
sudo apt-get install -y -qq ./packages/*.deb policykit-1 clamav jq > /dev/null
data="$HOME/.local/share/resik"
mkdir -p "$data/ipc" "$HOME/.config/resik" "$HOME/Downloads"

# Without a rule and without anyone to ask, pkexec refuses.
code=0; resik --job elevation-check || code=$?
check "a refused pkexec changes nothing and is told (exit $code)" "[ $code = 1 ] || [ $code = 3 ]"

# The answer "yes" of the admin, for this user only.
sudo mkdir -p /etc/polkit-1/localauthority/50-local.d
printf '[resik-test]\nIdentity=unix-user:%s\nAction=org.freedesktop.policykit.exec\nResultAny=yes\nResultInactive=yes\nResultActive=yes\n' "$USER" |
  sudo tee /etc/polkit-1/localauthority/50-local.d/resik-test.pkla > /dev/null
code=0; resik --job elevation-check || code=$?
check "elevation through pkexec, there and back (exit $code)" "[ $code = 0 ]"

# The same call that the window makes. The answer is in $answer.
ask() {
  local id; id=$(cat /proc/sys/kernel/random/uuid)
  jq -nc --arg a "$1" --argjson p "$2" '{action: $a, payload: $p}' > "$data/ipc/$id.in.json"
  pkexec /usr/bin/resik --elevated "$1" --id "$id" --user-data "$data" || echo "exit $?"
  answer=$(cat "$data/ipc/$id.out.json" 2> /dev/null || echo '{}')
  owner=$(stat -c %U "$data/ipc/$id.out.json" 2> /dev/null || echo none)
  echo "$1 -> ${answer:0:600}"
}
status() { jq -r .status <<< "$answer"; }

ask optimize '"trim"'
check "TRIM" '[ "$(status)" = ok ]'
check "the answer belongs to the user" '[ "$owner" = "$USER" ]'

sudo apt-get install -y -qq --download-only --reinstall hello > /dev/null 2>&1 || sudo apt-get install -y -qq --download-only hello > /dev/null
ls /var/cache/apt/archives/*.deb | wc -l
ask clean '["apt","journal"]'
check "clean apt and journal" '[ "$(jq -r "[.result[].status] | unique | join(\",\")" <<< "$answer")" = cleaned ]'
check "apt packages are gone" '! ls /var/cache/apt/archives/*.deb 2> /dev/null'

sudo bash -c 'sleep 900 & echo $! > /tmp/root-sleep'
pid=$(cat /tmp/root-sleep)
started=$(sed 's/.*) //' "/proc/$pid/stat" | cut -d' ' -f20)
ask end-processes "[{\"pid\":$pid,\"started\":\"1\"}]"
check "a process with another start time is left alone" "[ -e /proc/$pid ]"
ask end-processes "[{\"pid\":$pid,\"started\":\"$started\"}]"
check "a process of root is ended" '[ "$(jq -r .result.ended <<< "$answer")" = 1 ] && [ ! -e /proc/'"$pid"' ]'

ask analyze '{"mount":"/"}'
check "full analysis as admin" '[ "$(status)" = ok ] && [ "$(jq -r .result.summary.counted <<< "$answer")" -gt 1000000000 ]'

sudo systemctl start clamav-freshclam
ask update-definitions null
check "update the ClamAV definitions" '[ "$(status)" = ok ]'
check "the update service runs again" 'systemctl is-active clamav-freshclam'
sudo ls -l /var/lib/clamav

# The harmless EICAR test file, put together here so that this script is not a find itself.
printf '%s%s' 'X5O!P%@AP[4\PZX54(P^)7CC)7}$EICAR-STANDARD-' 'ANTIVIRUS-TEST-FILE!$H+H*' > "$HOME/Downloads/eicar.com"
echo clean > "$HOME/Downloads/note.txt"
printf 'XDG_DOWNLOAD_DIR="$HOME/Downloads"\n' > "$HOME/.config/user-dirs.dirs"
echo '{"schedule":{"scan":{"every":"weekly","day":7,"hour":12}}}' > "$HOME/.config/resik/settings.json"
code=0; resik --job scan || code=$?
entry=$(cat "$data"/logs/*.jsonl | grep virus-scan | tail -1)
echo "$entry"
check "the scan finds EICAR (exit $code)" 'jq -e ".data.report.threats | length == 1 and (.[0].path | endswith(\"eicar.com\"))" <<< "$entry" > /dev/null'
check "the file stays where it is" '[ -e "$HOME/Downloads/eicar.com" ]'
left=$(ls "$data/ipc" | grep -vE '\.(in|out)\.json$|\.progress$' || true)
check "nothing else is left in ipc" '[ -z "$left" ]'
exit $failed
