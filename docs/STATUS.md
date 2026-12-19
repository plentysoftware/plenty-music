# Plenty Music: status

## 0.22.0 released (19 Dec 2026)

- **Released:** https://github.com/plentysoftware/plenty-music/releases/tag/v0.22.0 (pre-release, beta), from `main` 65b45a5, Release run 50434454956.
- **Signing:** all three APKs (arm64, armv7, x86_64) checked with `apksigner verify --print-certs`: SHA-256 `1a5e1a45d5a311f2806e65d273ced968aea737f7d70c9c5c8eb4bfe62a45d83b`, the family key.
- **F-Droid:** plenty-fdroid repo.yml 50436263675 green; https://apps.plentysoftware.org/repo/index-v1.json lists 0.22.0.
- **Website:** plentysoftware.org deploy.yml 50438771366 green; plentysoftware.org/apps/music/ shows 0.22.0.
- **Old releases:** 0.20.4 deleted; 0.21.0 kept as the fallback. Tags kept.

## 0.22.0 on Plenty Core 0.33.0 (19 Dec), on `rust` (released 19 Dec, above)

**Where it is:** Plenty Core submodule at `v0.33.0` (b75dbcd), `VERSION_CODE` 11, release note `.github/release-note.md`. Runs: see "Runs (19 Dec)" below.

- **Core 0.33.0's pieces:** Join Plenty Connect through Core's one flow (`join_glue!`, `JoinStart` over everything, `connect::open_join` from first open's Join and Settings' `Tapped::Join`; Music's own paste dialog, scan, "Use Plenty Connect?" screen and `joined_here`/`code_from` deleted; at first open with another Plenty app here joined, the flow opens on "Use Plenty Connect?" by itself, as 0.20.4 asked it first). Help (`HelpScreen`: Music's answers from `docs/help.md`, then the family's; More help on the web is the app's plentysoftware.org page) and Send feedback (`FeedbackScreen`: Email it, Report on GitHub). The privacy round through `privacy_round` (start, apply, privacy, Clear this list; Music's own copies deleted). Choice dialogs are `ChoiceDialog` (one tap). Two columns on a tablet or sideways: an album, artist or playlist opened from the tabs shows beside them (ListDetail's sizes); a tab tapped beside it closes it. Android Auto's typed search reaches Music (`Event::Find`, Core's `MediaBrowserServiceCompat`).
- **SMB network folders (family answer 81):** Core's `smb::Share` (`android-smb` in the Gradle build). `music_logic::smb`: the share and folder from the source (also 0.20.4's `smb://host` + "share/folder"), the share walked for songs (paths under the folder, as 0.20.4's ids), songs fetched whole into the cache to play, downloads copied through the client. "Network folder (SMB)" is in Add a music source. A background job run with Music not opened since the phone started can't reach a share (the client needs the app's own phone): those downloads wait for the next one.
- **Plenty Clock's wake-up music:** Music already answers `alarm::MUSIC_PICK` (`PICK_WAKE`: Android's list, answering `play` and `name`), the hand-over's `MUSIC_PLAY` (`WAKE_PLAY` with `play` and `fade_seconds`, OK when something will play) and `MUSIC_PAUSE` (`WAKE_PAUSE`), under 0.20.4's names and the family permission. Nothing to change.
- **Settings › Requests** said "Needs Plenty Connect" when joined (it never asked the server): it now says what the server says (checking, couldn't be reached, no Lidarr yet with the server's reason, or Lidarr ready with its rules) and lists your requests, as 0.20.4.
- **Household:** Music runs plenty-apps' shared household workflow (one walk, its reinstall scenario inside the shared check), not a workflow of its own: the "first walk ‖ touch first-walk-problems" change and the fresh join code are for the apps with their own (Talk's). Debug builds are signed with one kept key (`android/app/debug.keystore`, as Talk e05337c8).
- **Phone click-through (Music, 18 Dec):** the one-item bottom bar isn't in the code (all four tabs are always set; Screens' pictures show four); the add-source form shows each kind's boxes and Save clear (fixed in 0.32.0's round); "a source is needed" is Home's empty screen with Add a music source and Use the songs on this phone; Listen works with no source (it names a song and links it), as 0.20.4.

- **Core 0.32.0 (from 0.23.0):** WebDAV folders can be listed (Core 0.25.0's network piece takes PROPFIND; alignment 1); media buttons after Android has closed Music (Core 0.30.0; alignment 2); Transfer between devices' buttons and What's stored through `Tapped::Move` (Music answered each in `glue.rs`); Help, Plenty Software and the privacy policy through `Tapped::Open`; licence `GPL-3.0-only`; Slint from `plenty-core/tools/slint.sh` (Build, Release, `tools/build-rust.sh`); Household on `rust` too. With the move come Plenty Core's fixes for every app: About shows the Core version and Privacy is last; wrapped rows no longer drawn over the next; scrolling shared pages keep clear of the gesture bar; tap to type (a swipe over a text box no longer opens the keyboard); first open's buttons scroll with the words at large text; bottom-bar labels keep their room; the screens walk reaches Settings' end and reports one that stops early.
- **Screens is Plenty Core's check** (it was plenty-apps' shared one; alignment 3): six screens, 180 minutes each, and `tools/screens-before.sh` (as `PLENTY_SCREENS_BEFORE`) writes Music's settings file before the first start with screenshots allowed and first open still to come (the old seed edited it after first open, so first open's pictures were black). Core's "dark" is plenty-apps' "dim-dark".
- **Add a music source:** a Network folder (SMB) is hidden until Plenty Core's SMB client (it only said "later"); each kind shows its own boxes; Save sits clear of the gesture bar (finding 2).
- **A playlist's name** is on its tile only (it was in the tile and under it; alignment 5).

**18 Dec evening (on Core 0.32.0):** the missing features a46e5ff, ed6e19b, car mode 4b8c19a: Build 50279586365, Household 50279587306 and Screens 50279586371 all green. Plenty Core PR #18 (Auto search) was folded into Core 0.33.0.

### Runs (19 Dec)

- eb3373b: Build 50373560994 compiled and tested all the Rust, then failed at Java (androidx.media; Screens 50373561167 and Household 50373561804 the same). Fixed in 0f6341e.
- 0f6341e: **Screens 50376823874 green** (all six screens, Core 0.33.0's check); Household 50376824294 debug green, release out of memory in R8; Build 50376823730 out of memory packaging. Gradle run with `-p android` never read the repo's gradle.properties: `android/gradle.properties` gives it 4 GB.
- **65b45a5: all green.** Build 50404744494, Household 50404744774 (debug and release), Screens 50404744400 (all six screens; small-phone first failed on GitHub's own checkout timing out fetching plenty-apps, with no problem found, and passed on its re-run).
- **Ready to release:** 65b45a5 (0.22.0, VERSION_CODE 11, Core v0.33.0 b75dbcd); `main` fast-forwards to it. The push to `main` waits for Declan's own go in this session (the helper's push was refused by the permission check). After it: check every APK's fingerprint (`1a5e1a45…d83b`), keep 0.22.0 and 0.21.0 and delete 0.20.4's release (its tag stays), check plenty-fdroid's repo.yml and the website's deploy.yml.

### Feature parity (0.22.0)

Against 0.20.4 and everything agreed since; REWRITE.md has each line's marks (much of the third pass waits only for a phone check).

- [x] Sources: Jellyfin, Emby, Navidrome/Subsonic, WebDAV folders, the songs on this phone; the library, search, Discover, Home
- [x] Playback: gapless, crossfade, equaliser presets, levelling, the sleep timer, lyrics, the queue, plays reported
- [x] Downloads and offline; the downloads notification; Smart downloads (liked, most played, new)
- [x] Listen (the microphone's find), Request, Play on, Jam, Car mode, Android Auto, widgets and the tile
- [x] Plenty Clock's hooks (WAKE_PLAY, PICK_WAKE, WAKE_PAUSE) — Clock's side isn't built yet (Plenty Clock's STATUS)
- [x] Plenty Connect, Sync with another device; Your data, Backups, the recycle bin, App lock
- [x] **SMB network folders** (19 Dec): Core 0.33.0's SMB client; see above. Tests: `smb::a_sources_share_and_folder`, `smb::walking_a_share`.
- [x] **Smart downloads' Chosen playlists** (18 Dec evening): Settings › Streaming and downloads › Chosen playlists (with Smart downloads on) ("None" or "2 chosen") opens "Keep these playlists" with a tick per playlist; Save keeps them and smart downloads runs (their songs first, then liked, most played, new; never past the limit). A chosen playlist whose server is off stays chosen, as 0.20.4. Tests: `downloads::chosen_playlists`, `pages::the_rows_that_were_hidden_are_back`.
- [x] **Add from Plenty Connect** (18 Dec evening): Settings › Music sources, once joined. Plenty Connect's `music-accounts` (`GET /api/v1/music/accounts`): an older server or none set up offers Add a source; several: "Which music server?"; linked already: straight on; people may pick: "Which one are you?"; else "Waiting for an admin" with Sign in myself. Jellyfin with Quick Connect: started at the home address, then the away one; Plenty Connect approves the code (`/accounts/link`), the phone signs in with its own key (15 tries a second apart), no password typed. Emby, Quick Connect off or refused with a password way on: Add a music source filled in, only the password to type. 0.20.4's refusal words (409, 403, 429). Tests: `connect::shared_servers_read`, `the_link_body`, `sign_in_words`, `jellyfin::quick_connect`, `listing_the_households_servers`, `signing_in_with_no_password`, `signing_in_tries_away_and_says_why_not`.
- [x] **The custom equaliser** (18 Dec evening): Settings › Sound › "Custom (This phone)" (the output playing now) opens ten sliders, 32 Hz to 16 kHz, −12 to 12 dB, each spoken "32 hertz, plus 3 decibels"; letting go keeps it and makes Custom that output's sound, heard straight away (as 0.20.4's `eqSliders`). The equaliser's switch and preset are heard straight away too (they waited for the next song). Test: `pages::the_custom_equaliser`.
- [x] **Android Auto's typed search** (18 Dec evening): 0.20.4's `AutoLibrary.search`: up to 30 songs, 10 albums (play) and 5 artists (open); a song plays the songs found from it, Now playing saying what was typed. Test: `player::android_auto`. Core 0.33.0 passes the car's search on (it said it could search but never did).
- **Screens' car mode problems (18 Dec evening, found by Plenty Core 0.32.0's stricter walk):** Shuffle and Repeat in car mode had no words with nothing playing (two nameless buttons); Playlists left car mode for the Library, so Back couldn't return. Both fixed: car mode's Shuffle and Repeat are named and work; Playlists picks a playlist over car mode and plays it.

### Left, and why

- "Your requests are here" waits for Plenty Connect 0.35.0 (`music.requests.ready`).
- Library's "0 songs" on a new playlist until it's reopened, and the second line in capitals ("NAVIDROME / SUBSO…") (alignment 5): not found in the code; to see on the phone with a real server.
- "Use Plenty Connect?" can't show in CI (it needs another app signed with the family key); unit-tested in Core, one click-check on the Pixel with a family-signed build.

## Alignment round, first pass (18 Dec)

- No row shows "That isn't ready in this test build yet." any more: Music Assistant's Forget works (the token and address cleared); Add from Plenty Connect, Chosen playlists (Smart downloads) and the custom equaliser's page are hidden until built; Space used only shows the size.
- 746ffd2: Build 50074630284, Screens 50074631090 green.

## Version

Released: **0.21.0 (beta), rewritten in Rust** (16 Dec 2026, `v0.21.0 at 310c2f0`), on `main` and `rust`, VERSION_CODE 10 (APKs 101, 102, 103), on **Plenty Core 0.23.0** (b0e71d0, Music's pieces released; the shell's what's-playing piece is `playing` / `PlentyPlaying`). Before it: 0.20.4 (beta), Kotlin. Part B on the Pixel done (16 Dec).

## Rust rewrite: part A done (three passes, 15–16 Dec)

- Outline: `/srv/plenty-inbox/4-Apps/Music/20261216 Plenty Music Rust outline 1.0.0.md`. Inventory: `docs/REWRITE.md`.
- Engine `crates/music`, logic `crates/logic` (with `devices`: Sync with another device's records), app `crates/app`, `android/` with 0.20.4's names. Plenty Core: branch `music-core` (0.21.0 merged), pinned in the submodule.
- Third pass: **the sound** (`crates/app/src/sound.rs`: Plenty Core's deck, songs read by plenty-audio from a download, this phone or streamed while they download, AAudio out; gapless, crossfade, equaliser, levelling, the sleep timer's fade, plays counted and reported); **the media service plays by itself while Music is closed** (`android.rs`: the widget's buttons, Plenty Clock's wake-up music with its fade-in, the lock screen, Bluetooth, Android Auto); **Listen's microphone** (`listen.rs`, the shell's recorder pieces, asked at 4, 8, 12 s, the find card); **Sync with another device** (`othersync.rs`, Plenty Core's runner as Plants); **Request** from the import page and Listen; **the downloads notification** with Pause and Try again.
- Builds: see "Last green" below.

## Last green

- `rust` 4620e61 (last code commit; 94d1f3b and later only change STATUS): Build 49678029739, Music checks 49678160198, Household 49678165449 green; Screens 49678170927 was still running when part B ended (check it before release) (the first Screens run, on 4b39878, failed on a Maven Central resolve error, a known flake).
- Earlier part A: 8a9ec1f, Build 49639766744, Screens 49642093074, Household 49642099347, Music checks 49642107164.
- Plenty Core `music-core` 6c2d926 (the audio write fix 96129c1 is in it; Check not re-run since 998f5af, which was green: run 49636232011). Only `plenty-shell`'s audio write changed in Rust.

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
- 16 Dec (Pixel): Privacy › Going online lists what Music reaches (your servers, MusicBrainz, Cover Art Archive, LRCLIB, Odesli, Shazam while Listen runs, Plenty Connect once joined).
- 16 Dec: audio "duck" (a short sound) doesn't lower Music to 20% yet: Android's own ducking applies. A call or another app pauses and carries on after.
- 16 Dec: the old Kotlin app/ removed (Declan); main gets it at the next release, when Build checks it. The root settings.gradle.kts, build.gradle.kts and gradle/libs.versions.toml went with it (the Rust build uses android/'s own); gradlew, gradle/wrapper and gradle.properties stay.
- 17 Dec, Declan ("all yes"): **every app's backup carries the bin.** The Export everything file a backup (and Move to a new phone) writes gains a top-level `bin` list (deleted song finds and playlists, as music-app.json keeps them), which 0.20.4 passes over; bringing it in puts each back in the bin with its deletion time (not ones here already, nor ones 30 days old), and a find waiting in this phone's bin is no longer brought back live. Also: Screens pictures keep showing the app already set up for first open; the privacy round's design calls are accepted as in Plenty Core's STATUS.

## Held (waiting for Declan's go)

- Nothing (18 Dec evening: "you want to add all features straight away"; SMB is being built in Core, Auto search built).

## Part B on the Pixel 9a (16 Dec): done

_Part B finished 16 Dec; the test server, the debug app and plenty-test are gone from the phone and laptop._

Debug build from GitHub's Build, a throwaway Navidrome on the laptop (10 made-up songs: a FLAC and an MP3 album with drawn covers, 20 s each), made-up names and passwords, all removed at the end. Screenshots (test content only): `/srv/plenty-inbox/4-Apps/Music/20261216 Music 0.21.0 Pixel screenshots/`.

**Checked and working:** first open and adding a Navidrome source; Home, Library (playlists, albums), Search, an album, Now playing with seeking, Next and Previous; **gapless** (FLAC streamed and MP3 downloaded: a new song every 20.0 s, five songs each); the media session's buttons by `cmd media_session dispatch` (play, pause, next, previous) with the screens open and with them closed; downloads by hand (the notification says "Downloading 1 of 5" with Pause; after the server stopped, "1 song couldn't download" with Try again); playlists (new, add, remove, rename, delete with Undo, Bring it back from the bin), export as M3U to a folder under plenty-test, import an M3U with its check page; Listen (the microphone question, "Only this time", the listening pause, "Couldn't name that one" on silence); every Settings page with Back; About (App 0.21.0, Core 0.21.0); Permissions (asks, shows Allowed); Make it yours (the page); App lock (PIN set, asked on opening, removed); Backups to a folder (locked file written); the takeover from 0.20.4-shaped files (accounts, libraries, queue, plays, finds, prefs: pins, crossfade, Home order, offline mode; a plain-password source worked straight away).

**Found and fixed (all in the green Build below):**
- Subsonic covers were fetched in a loop (about 100 a second) and never shown: the cover cache was named after the address, which carries a new salt every time. It's named after the cover now.
- **No sound came out in practice:** `ndk` 0.9 reports AAudio's frame count as an error, so Plenty Core's deck closed and reopened the speaker 50 times a second. Fixed in Plenty Core (`music-core` 96129c1, `plenty-shell` audio): a write that took frames is a success. Every app that plays through `plenty_shell::audio::Output` (Music's deck) needs this.
- Permissions rows did nothing when tapped and always said Not allowed: they ask now (or open Android's page once allowed) and show Allowed.
- Privacy › Going online said "This app doesn't go online": it lists the servers, song details and lyrics services, Shazam and Plenty Connect now.
- Tiles in a row took their width from their words (a playlist's tile filled the row): equal widths.
- Now playing's "This phone", "Lyrics" and "Up next" were cut off on a 411 dp phone: Lyrics and Up next lose their icons.
- "1 songs couldn't download" is "1 song couldn't download".

**Not checked on the Pixel (and why):**
- The downloads notification's Pause and Try again buttons: they are not exported, so adb can't press them; pressing them means the notification shade. The code path is small and read, not run.
- Plenty Clock's wake-up hooks (WAKE_PLAY, PICK_WAKE, WAKE_PAUSE): protected by the family signature permission, so the shell user is refused (Permission Denial). Needs Plenty Clock's debug build signed alike.
- Audio focus (a short test sound): no test app to make one without real apps. A call pausing the music, Bluetooth and headphones, Android Auto, widgets and the Quick Settings tile (home screen, Quick Settings, hardware).
- Crossfade, the equaliser, levelling, the sleep timer, lyrics, Request, Play on, Jam, Smart downloads, Sync with another device (needs two phones), Transfer, Plenty Connect joining, CSV/JSPF/XSPF, a real Jellyfin, a result card from Listen (silence in the room, so Shazam had nothing to name).
- The takeover can't be tried beside Declan's real Music (a different ID and key): the Keystore-locked sign-ins (`ks1:`) can't be opened by a debug build, so a server that was signed in that way shows a problem here. The real update is the place for that check.
- The Help row opened Declan's GitHub app, which took the help page link; nothing was tapped there.

**Found and not fixed:** after Android has closed Music's process (killed it here with `kill -9`), a media-button press (headphones, the car) does nothing: the media session has no media-button receiver to start the service again, and the first press after a restart needs the queue back first. I tried a receiver in Plenty Core's `PlentyMedia` (a PendingIntent that starts the service) and backed it out: a service started that way with nothing to play never calls `startForeground`, and Android crashed the app ten seconds later (`ForegroundServiceDidNotStartInTimeException`). To do in Core: start it as a foreground service with the paused queue's notification, then play. With Music open or in Recents (service alive), the buttons work.

**Looked at and left:** the Going online note's first line is Plenty Core's "Switch off any you don't want", but there are no switches on Music's list (a Core wording for the family). A playlist's tile shows its count before the first refresh ("0 songs" until reopened). Playlist tiles show a second line in capitals, cut off ("NAVIDROME / SUBSO…").

## Part B checks still worth a second look (a real server, a real phone)

- The update over 0.20.4 on Declan's phone: sources play-ready without typing passwords; Jellyfin shows no new device; widgets and the tile stay.
- Headphones unplugged pauses; a call pauses and carries on; Bluetooth buttons after Music was closed; Plenty Clock's wake-up music (it fades in); Android Auto.
- Listen names a song (Shazam) with music playing nearby.
- Sync with another device: pair two phones by QR code, a source and pins arrive.
- Plenty Connect join and Use Plenty Connect?; Transfer to a phone nearby; Play on and Jam on the Wi-Fi.

## For the Plenty Connect chat

- Nothing.

## Screens pictures (17 Dec 2026)

- Screens screenshots were black (the app hides itself from screenshots until "Allow screenshots?" is answered, and the check never answered it). Fixed on `rust` dbf0c6d: Screens now runs on `rust` too, and plenty-apps' shared check runs `tools/screens_seed.sh` after first open. The seed allows screenshots under `shared` in `files/rust/music-app.json` (the look chosen at first open stays) on the emulator's debug build only (run-as), and a broken seed fails the check. Screens 49894172286 green (all six screens); every picture after first open shows the app (ci-results `screens-rust*`). First open's own pictures are still empty: the shared check runs the seed only after first open (its report lists them as problems). Release builds still start hidden.
