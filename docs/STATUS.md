# Plenty Music: status

## Version

0.20.4 (beta) released. Rust rewrite on branch `rust`: 0.21.0, VERSION_CODE 10, Plenty Core on `music-core`.

## Rust rewrite: part A done (two passes, 15–16 Dec)

- Outline: `/srv/plenty-inbox/4-Apps/Music/20261216 Plenty Music Rust outline 1.0.0.md`. Inventory: `docs/REWRITE.md`.
- Engine `crates/music` (Play on, Jam, playlists, downloads, the takeover byte for byte), logic `crates/logic` (downloads, playlists, Play on, Jam's server, widgets, the round), app `crates/app`, `android/` with 0.20.4's names (widgets, tile, Clock's hooks, CarReceiver, PlaybackService, ConnectJoinActivity).
- Shared pieces as Plants: Plenty Connect join and round, Backups, Transfer between devices, App lock, Make it yours, 0.20.4's look taken over.
- Screens, household and music checks build the Rust app (`android/`'s `:app:checkDebug` runs `tools/build-rust.sh` first).
- **Not in yet:** the sound and Listen's microphone (wait for Plenty Core 0.21.0: plenty-audio, AAudio; a third pass); Sync with another device; Request from the import page; the downloads notification.

## Decisions made for Declan

- 16 Dec: deleting a playlist goes straight to the bin with Undo, no dialog (family answer 36, as every app). Changes the outline's decision.
- 16 Dec: Jellyfin's device id stays `plenty-music-<ANDROID_ID>`: Android gives the same ID to the same signing key, read through Plenty Core's new `phone::android_id`.
- 16 Dec: the Listen tile starts listening as 0.20.4's did; only Music's own widget carries the key.
- 16 Dec: Plenty Clock's "Wake up to" is Android's own list dialog (Plenty Core's `PlentyMedia.WakePick`), not a full screen.
- 16 Dec: the Now playing widget shows the album icon, not the cover (widgets draw only the app's drawables).
- 16 Dec: Transfer saves Music's file (its sign-ins inside) and offers a password; backups need the backup password.

## Held (waiting for Declan's go)

- SMB (family answer 81: one SMB client for Files and Music in Plenty Core).
- Android Auto's typed search: a noted gap.

## Part B checks first

- The update over 0.20.4: sources play-ready without typing passwords; Jellyfin shows no new device; widgets and the tile stay.
- Downloads, playlist edits and delete/Undo against a real server; import a playlist; Play on and Jam on the Wi-Fi.
- Plenty Connect join and Use Plenty Connect?; App lock; Transfer to a phone nearby; Backups to a folder.

## For the Plenty Connect chat

- Nothing.
