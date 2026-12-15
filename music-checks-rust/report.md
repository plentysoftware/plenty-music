# Music checks: org.plentysoftware.music.debug

## Problems

- Ogg Vorbis: didn't play (player state PAUSED).
- Opus: didn't play (player state PAUSED).
- AC-3: 'Tone AC3' isn't in the library.
- Matroska audio: 'Tone MKA' isn't in the library.
- Listen didn't stay open (on org.plentysoftware.music.MainActivity now).
- Library's Offline switch wasn't found.

# Music checks: org.plentysoftware.music.debug


- Widget NowPlayingWidget is offered on the home screen.

- Widget ListenWidget is offered on the home screen.

- Android Auto can find Plenty Music's library (MediaBrowserService).

![Home after first open](shots/001-home-after-first-open.png)  
Home after first open

![Library: Songs](shots/002-library-songs.png)  
Library: Songs

- The WMA file was skipped, not listed.


## Formats


- WAV: plays.

- MP3: plays.

- FLAC: plays.

- AAC (M4A): plays.

- ALAC (M4A): plays.

**Problem:** Ogg Vorbis: didn't play (player state PAUSED).

![Problem: Ogg Vorbis: didn't play (player state PAUSED).](shots/003-problem-ogg-vorbis-didn-t-play-player-state-paused.png)  
Problem: Ogg Vorbis: didn't play (player state PAUSED).

![Ogg Vorbis didn't play](shots/004-ogg-vorbis-didn-t-play.png)  
Ogg Vorbis didn't play

**Problem:** Opus: didn't play (player state PAUSED).

![Problem: Opus: didn't play (player state PAUSED).](shots/005-problem-opus-didn-t-play-player-state-paused.png)  
Problem: Opus: didn't play (player state PAUSED).

![Opus didn't play](shots/006-opus-didn-t-play.png)  
Opus didn't play

**Problem:** AC-3: 'Tone AC3' isn't in the library.

![Problem: AC-3: 'Tone AC3' isn't in the library.](shots/007-problem-ac-3-tone-ac3-isn-t-in-the-library.png)  
Problem: AC-3: 'Tone AC3' isn't in the library.

**Problem:** Matroska audio: 'Tone MKA' isn't in the library.

![Problem: Matroska audio: 'Tone MKA' isn't in the library.](shots/008-problem-matroska-audio-tone-mka-isn-t-in-the-library.png)  
Problem: Matroska audio: 'Tone MKA' isn't in the library.


## Listen while music plays


![Listen, started while music played (player was PAUSED)](shots/009-listen-started-while-music-played-player-was-paused.png)  
Listen, started while music played (player was PAUSED)

**Problem:** Listen didn't stay open (on org.plentysoftware.music.MainActivity now).

![Problem: Listen didn't stay open (on org.plentysoftware.mus](shots/010-problem-listen-didn-t-stay-open-on-org-plentysoftware-mus.png)  
Problem: Listen didn't stay open (on org.plentysoftware.mus


## Offline mode


**Problem:** Library's Offline switch wasn't found.

![Problem: Library's Offline switch wasn't found.](shots/011-problem-library-s-offline-switch-wasn-t-found.png)  
Problem: Library's Offline switch wasn't found.


## Pinning


![Home with a pin](shots/012-home-with-a-pin.png)  
Home with a pin

- Pinned the album, and Home shows it.

![Settings: Home and Library](shots/013-settings-home-and-library.png)  
Settings: Home and Library


- No Rust panics in the log.
