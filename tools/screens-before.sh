#!/usr/bin/env bash
# Before the Screens check's first start (Plenty Core's screens check runs it as PLENTY_SCREENS_BEFORE, after the app is
# installed, with the package as $1): the made-up person has already answered "Allow screenshots in this app?" with
# Allow, so the pictures show the app (until it's answered, the app hides itself from screenshots and the pictures are
# black). Written only into the debug build's own folder on the test emulator (run-as), as Music keeps it: the shared
# settings under "shared" in files/rust/music-app.json's state, with nothing to take over (a new install), and first
# open still to come. A release build, and any real install, still starts hidden. A broken step fails the check.
set -euo pipefail
pkg="${1:-${PLENTY_PKG:?the package of the app}}"
file=files/rust/music-app.json
adb shell am force-stop "$pkg"
now='{"settings":{},"phoneOnly":{},"state":{"shared":"String:{\"plenty_theme_mode\":3,\"plenty_screenshots_asked\":true,\"plenty_secure_screen\":false}"},"takenOver":true,"opened":false}'
# handed over as base64 inside the command (adb exec-in's stdin didn't reach run-as on the emulator)
b64="$(printf '%s' "$now" | base64 -w0)"
adb shell "echo $b64 | run-as $pkg sh -c 'mkdir -p files/rust && base64 -d > $file.tmp && mv $file.tmp $file'"
back="$(adb exec-out run-as "$pkg" cat "$file")"
if [ "$back" != "$now" ]; then
  echo "screenshots not allowed: $file wasn't written"
  exit 1
fi
echo "screenshots allowed ($file)"
