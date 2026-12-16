#!/usr/bin/env bash
# The Screens check's set-up (plenty-apps' shared check runs it after first open, with PLENTY_PKG set, then starts the
# app again): the made-up person answers "Allow screenshots in this app?" with Allow, so the pictures from here on show
# the app (until it's answered, the app hides itself from screenshots and the pictures are black; first open's still
# are, as it comes before this). Written only into the debug build's own folder on the test emulator (run-as); a
# release build, and any real install, still starts hidden. Kept the way Music keeps it: the shared settings under
# "shared" in files/rust/music-app.json's state, the look chosen at first open kept as it was.
set -euo pipefail
pkg="${PLENTY_PKG:?the package of the app}"
file=files/rust/music-app.json
adb shell am force-stop "$pkg"
was="$(adb exec-out run-as "$pkg" cat "$file")"
case "$was" in
  "{"*) ;;
  *) echo "screenshots not allowed: no $file after first open ($was)"; exit 1 ;;
esac
now="$(printf '%s' "$was" | python3 -I -c '
import json, sys
k = json.load(sys.stdin)
state = k.setdefault("state", {})
old = state.get("shared", "")
shared = json.loads(old[len("String:"):]) if old.startswith("String:") else {"plenty_theme_mode": 3}
shared["plenty_screenshots_asked"] = True
shared["plenty_secure_screen"] = False
state["shared"] = "String:" + json.dumps(shared, separators=(",", ":"))
print(json.dumps(k, separators=(",", ":")), end="")
')"
# handed over as base64 inside the command (adb exec-in's stdin didn't reach run-as on the emulator)
b64="$(printf '%s' "$now" | base64 -w0)"
adb shell "echo $b64 | run-as $pkg sh -c 'base64 -d > $file.tmp && mv $file.tmp $file'"
back="$(adb exec-out run-as "$pkg" cat "$file")"
if [ "$back" != "$now" ]; then
  echo "screenshots not allowed: $file wasn't written"
  exit 1
fi
echo "screenshots allowed ($file)"
