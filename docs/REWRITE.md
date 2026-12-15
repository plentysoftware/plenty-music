# Plenty Music: the Rust rewrite's inventory

Everything 0.20.4 does (handover §10), as the new app does it. Marks: **E** the engine (`crates/music`) has its rules
and tests; **L** the app logic (`crates/logic`) with tests; **S** on screen or wired on Android (`crates/app`,
`android/`), built by GitHub's Build; **P** seen working on the Pixel 9a (part B). A tick goes in only with **P**.

## Data and the takeover

- [ ] Every 0.20.4 file read where it is, written back byte for byte (settings, state, sources, libraries, downloads, plays, finds, the queue) — E L S
- [ ] Sign-ins kept locked with 0.20.4's Keystore key — E L S
- [ ] The shared look, Make it yours and App lock taken over from 0.20.4's main preferences — L S
- [ ] Plenty Connect's join details taken over (the same install, group and key) — S
- [ ] Jellyfin's device id `plenty-music-<ANDROID_ID>`, as 0.20.4 (Android gives the same ID for the same key) — S

## Playing

- [ ] The queue, shuffle, repeat, sleep timer, lock screen, notification, Bluetooth buttons — L S
- [ ] Android Auto's browsing with 0.20.4's ids, and voice search — L S
- [ ] The sound (decoding, AAudio, gapless, crossfade, equaliser, levelling): **waits for Plenty Core 0.21.0** (Voice Recorder's plenty-audio)
- [ ] Listen's microphone: waits for Plenty Core 0.21.0
- [ ] Lyrics: the server's first (Jellyfin, OpenSubsonic), then LRCLIB — L S

## Library and playlists

- [ ] Downloads by hand (an album, artist, playlist or song), to 0.20.4's folder, one at a time; Wi-Fi only when set — L S
- [ ] Smart downloads (followed playlists, liked, most played, new; the limit), every 6 hours in the background — E L S
- [ ] New playlist (which server, then a name), add to a playlist, remove from it, rename — L S
- [ ] Delete a playlist: straight to the bin with Undo (family answer 36); putting it back makes it again on its server — L S
- [ ] Share a Jellyfin playlist with people; make a Navidrome playlist public or private — L S
- [ ] Export as M3U, CSV, JSPF or XSPF — E L S
- [ ] Import a playlist (Library's ⋮, Share, opening an M3U or XSPF) with its check page — E L S
- [ ] Request missing songs from the import page — not built (needs Plenty Connect's requests on that page)

## Speakers, car, Clock, widgets

- [ ] Play on: Music Assistant's speakers, DLNA speakers and TVs on the Wi-Fi, Next, Volume, Back to this phone — E L S
- [ ] Jam: the guests' page on the Wi-Fi with its one-time key and QR code, the rules, who added what, ends by itself after 30 idle minutes — E L S
- [ ] Car mode: full screen, Exit, big controls and tiles; opens by itself when a car's Bluetooth connects — S
- [ ] Plenty Clock: WAKE_PLAY, PICK_WAKE (Android's own list dialog), WAKE_PAUSE, under 0.20.4's names — S
- [ ] Now playing and Listen widgets, the Listen tile, under 0.20.4's class names (placed ones stay) — L S
- [ ] Opening at a place: Now playing, Listen (only Music's own widget's key, or the tile, starts it), Settings, a join link — L S

## Shared pieces

- [ ] Plenty Connect: join (scan, paste, link), Use Plenty Connect?, its page, Sync now, leave, the round every 15 minutes, the family door — L S
- [ ] Backups to a folder (locked with the backup password) and to Plenty Connect — S
- [ ] Transfer between devices: save, to a phone nearby, from a file, by the other phone's code; locked with a password if given — S
- [ ] App lock (PIN, pattern, fingerprint), locking after its time — S
- [ ] Make it yours (with the widgets' section) and Accessibility: Plenty Core's pages — S
- [ ] Sync with another device: **not built yet** (Plenty Core's pairing as Plants does it; the engine's records are ready)
- [ ] SMB: held (family answer 81)
- [ ] Android Auto's typed search: a noted gap
