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

## Rust rewrite (branch `rust`): part A, PAUSED 15 Dec (laptop warm)

- Outline: `/srv/plenty-inbox/4-Apps/Music/20261216 Plenty Music Rust outline 1.0.0.md`.
- Written, **not yet compiled or tested** (no Cargo run yet): `Cargo.toml` (workspace), `crates/music/` engine modules: json, model, prefs, matching, formats, library, plays, downloads, queue, listen, fingerprint, sources/{mod,jellyfin,subsonic,webdav}, playlists, carry, connect, export, devices (phone sync + Android Auto ids), takeover.
- Next, in order: `crates/music/src/lib.rs` (mod list, words), `words/en.json`; the takeover test files in `crates/music/testdata/takeover-0.20.4/` (shared_prefs/music.xml and music_state.xml, files/accounts.json, library/jf1.json and nd1.json, plays.jsonl, listen_history.json, listen_sent.txt, listen_removed.txt, listen_offline/<ms>.wav, downloads.json, downloads_pending.txt, queue.json, as the takeover tests expect); then `cargo test -j 4` (after `free -g` shows 4 GB); then Core pieces on `music-core` (worktree `~/plenty/plenty-core-music`, created at 31c14cd, nothing written yet; sample screen 29); then crates/logic, crates/app, android/, build.yml and release.yml.
- Not done yet: Plenty Core submodule on `rust` (add once `music-core` is pushed); VERSION 0.21.0 / VERSION_CODE 10 in gradle.properties.

## Held (waiting for Declan's go)

- Nothing.

## Known issues

- The normal-phone screen check ran past the shared 90-minute limit once (now 150). Otherwise see the latest screens report for checker noise.

## Click-test first

- Add from Plenty Connect with Quick Connect.
- Offline mode on one phone doesn't turn on for the other.

## For the Plenty Connect chat

- Nothing.
