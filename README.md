<p align="center">
  <img src="docs/icon.svg" width="112" alt="Plenty Music icon">
</p>

<h1 align="center">Plenty Music</h1>

<p align="center">
  <strong>All your music. Yours.</strong><br>
  Free and open source, for Android. Private by design: no account, no ads, no tracking.
</p>

<p align="center">
  <a href="https://github.com/d-plenty/plenty-music/releases"><img alt="Testing version" src="https://img.shields.io/github/v/release/d-plenty/plenty-music?include_prereleases&label=testing&color=ffcd00"></a>
  <img alt="Android 8.0 or newer" src="https://img.shields.io/badge/Android-8.0%2B-0B6E4F">
  <img alt="Licence: GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-0F1F3A">
</p>

<p align="center">
  <a href="https://github.com/d-plenty/plenty-music/releases/latest"><img alt="Download the APK from GitHub" src="docs/badge-download-apk.svg" height="54"></a>
  <a href="https://d-plenty.github.io/plenty-fdroid/#install"><img alt="Get it on F-Droid from the Plenty Apps repo" src="docs/badge-fdroid.svg" height="54"></a>
  <a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/d-plenty/plenty-music"><img alt="Get it on Obtainium" src="https://raw.githubusercontent.com/ImranR98/Obtainium/main/assets/graphics/badge_obtainium.png" height="62"></a>
</p>

Plenty Music plays your music from **Jellyfin, Emby, Navidrome (or any Subsonic server), WebDAV and SMB folders, and this phone**, all in one library, with a familiar streaming-app look. **Listen** names a song playing near you and plays it from your library, or opens it in the services you use.

> **Testing.** Plenty Music is in testing (versions 0.x). It works, but expect rough edges. Releases marked "(testing)" may not have been tried on a phone yet.

## What it does

- **One library from every source.** Albums, artists, playlists and songs from all your servers and this phone, with duplicates merged (your preferred source wins).
- **Your server stays in charge.** Likes are your server's favourites, playlists are its playlists, plays are reported to it: what you do here shows up in the Jellyfin app, and the other way round. Sign in with your own account (or Jellyfin Quick Connect).
- **Listen.** A Shazam-style song finder (Shazam, or AudD / ACRCloud with your own key). Found songs play straight from your library; otherwise open them in Apple Music, Spotify, YouTube Music, Qobuz, Tidal and more (you choose which), or **request** them.
- **Requests** go to your household's Lidarr through [Plenty Connect](https://github.com/d-plenty/plenty-connect): this song (its single or album), the album, or everything by the artist. Lidarr's key never leaves the server.
- **Sounds right.** Gapless playback, a 10-band equaliser that remembers a sound for each output (headphones, car, speaker), volume levelling, sleep timer.
- **Offline.** Download anything, or turn on **smart downloads**: liked songs, most played, new music and chosen playlists, within a limit you set (songs or GB), on Wi-Fi or while charging.
- **Discover.** New releases from the artists you play (MusicBrainz), recently added albums, artists and songs, song radio.
- **Bring playlists in, take them out.** Import from Spotify (Exportify, TuneMyMusic, Spotify's data download), Apple Music (library XML or playlist text), M3U, XSPF, JSPF or CSV, with a check screen for near matches. Export any playlist as M3U, CSV or JSPF. Nobody is locked in.
- **Share playlists** with people on your Jellyfin server: who can listen, who can edit.
- **Jam.** Friends scan a code and add songs to the queue from their own phones. No app needed.
- **Play on speakers.** Music Assistant (every room, groups, and Chromecast, AirPlay and Sonos through it) and DLNA speakers and TVs.
- **Your listening story.** Hours, top artists and songs, your busiest time: for the month, the year or all time. Worked out on your phone.
- **Car mode** opens by itself when your car's Bluetooth connects. **Plenty Clock** can wake you to a playlist.
- The Plenty look and settings: Make it yours, accessibility, Move your data, Plenty Connect.

## Privacy

Plenty Music collects nothing. Your sign-ins stay on this phone and music comes straight from your own servers. Listen sends only a fingerprint of the sound (never the recording) to the song finder you chose, and only when you tap it. New releases come from MusicBrainz, lyrics from LRCLIB when your server has none, covers of new releases from the Cover Art Archive.

## Build

```
git clone --recurse-submodules https://github.com/d-plenty/plenty-music
cd plenty-music
./gradlew :app:assembleFossDebug
```

## Credits

Inspired by [Finamp](https://github.com/jmshrv/finamp) (MPL-2.0). Listen's fingerprint follows [Audile](https://github.com/aleksey-saenko/MusicRecognizer) and SongRec (GPL-3.0). Built on [Fossify Commons](https://github.com/FossifyOrg/Commons) (GPL-3.0) through [plenty-apps](https://github.com/d-plenty/plenty-apps), AndroidX Media3 (Apache-2.0) and smbj (Apache-2.0).

## Licence

GPL-3.0. See [LICENSE](LICENSE).
