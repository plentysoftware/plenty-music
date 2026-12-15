# Plenty Music: status

## Version

0.20.4 (beta) released. Rust rewrite on branch `rust`: 0.21.0, VERSION_CODE 10, Plenty Core on `music-core`.

## Rust rewrite: part A done (three passes, 15–16 Dec)

- Outline: `/srv/plenty-inbox/4-Apps/Music/20261216 Plenty Music Rust outline 1.0.0.md`. Inventory: `docs/REWRITE.md`.
- Engine `crates/music`, logic `crates/logic` (with `devices`: Sync with another device's records), app `crates/app`, `android/` with 0.20.4's names. Plenty Core: branch `music-core` (0.21.0 merged), pinned in the submodule.
- Third pass: **the sound** (`crates/app/src/sound.rs`: Plenty Core's deck, songs read by plenty-audio from a download, this phone or streamed while they download, AAudio out; gapless, crossfade, equaliser, levelling, the sleep timer's fade, plays counted and reported); **the media service plays by itself while Music is closed** (`android.rs`: the widget's buttons, Plenty Clock's wake-up music with its fade-in, the lock screen, Bluetooth, Android Auto); **Listen's microphone** (`listen.rs`, the shell's recorder pieces, asked at 4, 8, 12 s, the find card); **Sync with another device** (`othersync.rs`, Plenty Core's runner as Plants); **Request** from the import page and Listen; **the downloads notification** with Pause and Try again.
- Builds: see "Last green" below.

## Last green

- `rust` 8a9ec1f: Build 49639766744; Screens 49642093074 (six variants; one Maven Central re-run), Household 49642099347, Music checks 49642107164, all green.
- Plenty Core `music-core` 998f5af: Check 49636232011 green (the native job's whisper.cpp test hit SIGILL on one runner and passed on its re-run; not Music's code).

## Decisions made for Declan

- 16 Dec: deleting a playlist goes straight to the bin with Undo, no dialog (family answer 36, as every app). Changes the outline's decision.
- 16 Dec: Jellyfin's device id stays `plenty-music-<ANDROID_ID>`: Android gives the same ID to the same signing key, read through Plenty Core's new `phone::android_id`.
- 16 Dec: the Listen tile starts listening as 0.20.4's did; only Music's own widget carries the key.
- 16 Dec: Plenty Clock's "Wake up to" is Android's own list dialog (Plenty Core's `PlentyMedia.WakePick`), not a full screen.
- 16 Dec: the Now playing widget shows the album icon, not the cover (widgets draw only the app's drawables).
- 16 Dec: Transfer saves Music's file (its sign-ins inside) and offers a password; backups need the backup password.

- 16 Dec: songs streamed from a server play while they download into the cache (`plenty_audio::growing`), so seeking back is free; a skipped song's download stops.
- 16 Dec: with Music closed, the media service keeps its own copy of the queue (read from `queue.json`) and plays the widget's buttons, Clock's wake-up music and Android Auto by itself; the screens take over what's playing when they open.
- 16 Dec: Sync with another device carries the sources (with sign-ins, locked end to end) and pins, in 0.20.4's records. The settings record waits for Plenty Core's settings file (not in Rust yet); settings travel in the backup and Transfer. Folder sync stays off.
- 16 Dec: the downloads notification's bar is Plenty Core's new `notify::show_progress`; Settings › Notifications has Downloads (on). "Your requests are here" shows that the server needs an update (no server has `music.requests.ready`).
- 16 Dec: Listen with the microphone not yet allowed asks for it and says why; the next tap listens.
- 16 Dec: audio "duck" (a short sound) doesn't lower Music to 20% yet: Android's own ducking applies. A call or another app pauses and carries on after.

## Held (waiting for Declan's go)

- SMB (family answer 81: one SMB client for Files and Music in Plenty Core).
- Android Auto's typed search: a noted gap.

## Part B checks first

- **The sound first:** a FLAC and an MP3 album from Jellyfin play with no gap between songs; a seek; the lock screen and notification buttons; headphones unplugged pauses; a call pauses and carries on.
- **Music closed** (swiped from Recents): the Now playing widget's Play, Next and Previous; Plenty Clock's wake-up music (it fades in); Bluetooth buttons.
- Listen names a song (Shazam) and the music pauses meanwhile; the microphone question on first use.
- Downloads: the notification counts, Pause stops, Try again after a failure.
- Sync with another device: pair two phones by QR code, a source and pins arrive.

- The update over 0.20.4: sources play-ready without typing passwords; Jellyfin shows no new device; widgets and the tile stay.
- Downloads, playlist edits and delete/Undo against a real server; import a playlist; Play on and Jam on the Wi-Fi.
- Plenty Connect join and Use Plenty Connect?; App lock; Transfer to a phone nearby; Backups to a folder.

## For the Plenty Connect chat

- Nothing.
