# Plenty Music: status

## Version

0.20.4 (beta), December 2026. Shared code: plenty-apps 3c7eaa8.

## What it does now

One library from Jellyfin, Emby, Navidrome, Subsonic, SMB, WebDAV and the phone; Listen (song finder), Android Auto, Carry on between devices.

## In 0.20.1

- Offline mode and known speakers stay on this phone.
- Carry on, Report plays and Keep a list of finds can only be turned off by a file, never on.
- Plain http checked on every redirect, download and cover.
- The server's reasons in plain words.

## Rust rewrite (branch `rust`, 0.21.0, VERSION_CODE 10): part A

- Outline: `/srv/plenty-inbox/4-Apps/Music/20261216 Plenty Music Rust outline 1.0.0.md`. Plenty Core on `music-core` (submodule).
- Done: engine `crates/music` (92 tests, takeover byte for byte), `crates/logic` (20 tests), `crates/app`, `android/`, Rust `build.yml` and `release.yml`.
- Sound: waits for Plenty Core 0.21.0 (Voice Recorder's decoding, speaker and microphone). Until then the queue, screens, lock screen and Android Auto work, and play says so once.
- Not in part A (for part B or later): Plenty Connect join and round wiring, Backups, Transfer, Sync with another device, App lock, widgets and the Listen tile, Clock's wake hooks, downloads, import/export of playlists and files, Play on, Jam, SMB, new releases, opening places from the tile or a link.

## Held (waiting for Declan's go)

- Nothing.

## Known issues

- The normal-phone screen check ran past the shared 90-minute limit once (now 150). Otherwise see the latest screens report for checker noise.

## Click-test first

- Add from Plenty Connect with Quick Connect.
- Offline mode on one phone doesn't turn on for the other.

## For the Plenty Connect chat

- Nothing.
