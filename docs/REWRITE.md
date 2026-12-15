# Plenty Music: the Rust rewrite's inventory

Everything 0.20.4 does (handover §10), as the new app does it. Marks: **E** the engine (`crates/music`) has its rules
and tests; **L** the app logic (`crates/logic`) with tests; **S** on screen or wired on Android (`crates/app`,
`android/`), built by GitHub's Build; **P** seen working on the Pixel 9a (part B). A tick goes in only with **P**.

## Data and the takeover

- [x] Every 0.20.4 file read where it is, written back byte for byte (settings, state, sources, libraries, downloads, plays, finds, the queue) — E L S — **P** (16 Dec, Pixel 9a: accounts, libraries, queue, plays, finds and prefs read from the debug app's folder before first open; Home shows the pins, recents and Now playing, crossfade 4 s, a plain-password source worked at once; Keystore-locked sign-ins can't be opened by a debug build, the real update can't be tried beside the real Music)
- [ ] Sign-ins kept locked with 0.20.4's Keystore key — E L S
- [ ] The shared look, Make it yours and App lock taken over from 0.20.4's main preferences — L S
- [ ] Plenty Connect's join details taken over (the same install, group and key) — S
- [ ] Jellyfin's device id `plenty-music-<ANDROID_ID>`, as 0.20.4 (Android gives the same ID for the same key) — S

## Playing

- [x] The queue, shuffle, repeat, sleep timer (fading over its last 10 seconds), lock screen, notification, Bluetooth buttons — L S — **P** (notification and media keys: Play, Pause, Next, Previous; seek; the queue came back after the process was killed; shuffle, repeat, the sleep timer and Bluetooth not tried)
- [ ] With Music closed: the media service plays the widget's buttons, Plenty Clock's wake-up music, Bluetooth and Android Auto by itself — S
- [ ] Android Auto's browsing with 0.20.4's ids, and voice search — L S
- [x] The sound: plenty-audio decoding (MP3, AAC, ALAC, FLAC, Vorbis, WAV, AIFF, MP4, Ogg, Matroska/WebM), streamed songs played while they download, AAudio at 48 kHz, gapless (LAME, iTunSMPB, the MP4 edit list), crossfade never inside an album, equaliser per output, levelling — E S (Plenty Core's deck and source tests) — **P** (FLAC streamed from Navidrome and MP3 played from a download, five 20 s songs each, one song every 20.0 s: no gap; equaliser, crossfade, levelling and the other formats not tried by ear)
- [x] Plays counted after 10 seconds; reported to Jellyfin and Subsonic when Report plays is on — L S — **P** (the listening story counted 10 plays; no reporting server)
- [ ] Listen's microphone (the shell's recorder pieces, 16 kHz mono), asked at 4, 8 and 12 seconds; music pauses meanwhile; the find card with Play or Request, the services' links, Listen again — L S
- [ ] Lyrics: the server's first (Jellyfin, OpenSubsonic), then LRCLIB — L S

## Library and playlists

- [x] Downloads by hand (an album, artist, playlist or song), to 0.20.4's folder, one at a time; Wi-Fi only when set — L S — **P** (an album; the notification said 'Downloading 1 of 5' with Pause)
- [ ] Smart downloads (followed playlists, liked, most played, new; the limit), every 6 hours in the background — E L S
- [x] New playlist (which server, then a name), add to a playlist, remove from it, rename — L S — **P** (one server, so no choice asked)
- [x] Delete a playlist: straight to the bin with Undo (family answer 36); putting it back makes it again on its server — L S — **P** (with Undo, and Bring it back from the bin made it again on the server)
- [ ] Share a Jellyfin playlist with people; make a Navidrome playlist public or private — L S
- [x] Export as M3U, CSV, JSPF or XSPF — E L S — **P** (M3U only)
- [x] Import a playlist (Library's ⋮, Share, opening an M3U or XSPF) with its check page — E L S — **P** (an M3U with one missing song: the check page, 2 of 3 found)
- [ ] Request missing songs from the import page (each, or Request all), and from Listen's find — S
- [ ] The downloads notification: "Downloading 12 of 40", the song, a bar, Pause; afterwards "3 songs couldn't download" with Try again; Settings › Notifications › Downloads — S

## Speakers, car, Clock, widgets

- [ ] Play on: Music Assistant's speakers, DLNA speakers and TVs on the Wi-Fi, Next, Volume, Back to this phone — E L S
- [ ] Jam: the guests' page on the Wi-Fi with its one-time key and QR code, the rules, who added what, ends by itself after 30 idle minutes — E L S
- [ ] Car mode: full screen, Exit, big controls and tiles; opens by itself when a car's Bluetooth connects — S
- [ ] Plenty Clock: WAKE_PLAY, PICK_WAKE (Android's own list dialog), WAKE_PAUSE, under 0.20.4's names — S
- [ ] Now playing and Listen widgets, the Listen tile, under 0.20.4's class names (placed ones stay) — L S
- [ ] Opening at a place: Now playing, Listen (only Music's own widget's key, or the tile, starts it), Settings, a join link — L S

## Shared pieces

- [ ] Plenty Connect: join (scan, paste, link), Use Plenty Connect?, its page, Sync now, leave, the round every 15 minutes, the family door — L S
- [x] Backups to a folder (locked with the backup password) and to Plenty Connect — S — **P** (a locked file written to a folder under plenty-test; Plenty Connect not tried)
- [ ] Transfer between devices: save, to a phone nearby, from a file, by the other phone's code; locked with a password if given — S
- [x] App lock (PIN, pattern, fingerprint), locking after its time — S — **P** (PIN set, asked again on opening, then turned off; pattern and fingerprint not tried)
- [x] Make it yours (with the widgets' section) and Accessibility: Plenty Core's pages — S — **P** (the page; placing a widget needs the home screen)
- [ ] Sync with another device: pairing by QR code, sister apps' pairings, Sync now, Unpair, every hour in the background; the sources (with sign-ins) and pins in 0.20.4's records — L S (the settings record waits for Plenty Core's settings file)
- [ ] SMB: held (family answer 81)
- [ ] Android Auto's typed search: a noted gap
