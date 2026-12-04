<p align="center">
  <img src="docs/icon.svg" width="112" alt="Plenty Music icon">
</p>

<h1 align="center">Plenty Music</h1>

<p align="center">
  <strong>Your music, your server.</strong><br>
  Free and open source, for Android. Private by design: no account, no ads, no tracking.
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-music/releases"><img alt="Testing version" src="https://img.shields.io/github/v/release/plentysoftware/plenty-music?include_prereleases&label=testing&color=ffcd00"></a>
  <img alt="Android 8.0 or newer" src="https://img.shields.io/badge/Android-8.0%2B-0B6E4F">
  <img alt="Licence: GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-0F1F3A">
  <img alt="No account, no ads, no tracking" src="https://img.shields.io/badge/no%20account%20·%20no%20ads%20·%20no%20tracking-grey">
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-music/releases/latest"><img alt="Download the APK from GitHub" src="docs/badge-download-apk.svg" height="54"></a>
  <a href="https://apps.plentysoftware.org/music/#install"><img alt="Get it on F-Droid from the Plenty Apps repo" src="docs/badge-fdroid.svg" height="54"></a>
  <a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plentysoftware/plenty-music"><img alt="Get it on Obtainium" src="https://raw.githubusercontent.com/ImranR98/Obtainium/main/assets/graphics/badge_obtainium.png" height="62"></a>
</p>

<p align="center">
  <a href="#install">Get it</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#build">Build it</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="https://apps.plentysoftware.org/music/">Website</a> ·
  <a href="#part-of-plenty-apps">All Plenty apps</a>
</p>


<p align="center">
  <img src="https://apps.plentysoftware.org/music/shots/1.webp" width="200" alt="Plenty Music: main screen">
  <img src="https://apps.plentysoftware.org/music/shots/2.webp" width="200" alt="Plenty Music: Search, tab 2 of 4">
  <img src="https://apps.plentysoftware.org/music/shots/3.webp" width="200" alt="Plenty Music: Library, tab 3 of 4">
  <img src="https://apps.plentysoftware.org/music/shots/4.webp" width="200" alt="Plenty Music: Discover, tab 4 of 4">
</p>

Plenty Music plays your own music library from Jellyfin, Emby, Navidrome or any Subsonic server, folders on your NAS, and the songs on your phone, all in one familiar app. Hear a song you like? Listen names it, plays it if you already have it, and can ask your server to get it.

> **Testing.** Plenty Music is in testing (versions 0.x; the badge above shows the newest). It works, but expect rough edges, and back up anything important. Releases marked "(testing)" may not have been tried on a phone yet.

## What it does

- **All your music together**: Jellyfin, Emby, Navidrome and Subsonic servers, SMB and WebDAV folders, and this phone, merged into one library with no doubles.
- **Sounds right**: Gapless playback, a 10-band equaliser saved for each pair of headphones or speaker, volume levelling and a sleep timer.
- **Listen**: Names the song playing around you, plays it from your library if you have it, or opens it in Apple Music, Spotify, YouTube Music, Qobuz, Tidal and more.
- **Request**: Ask for a song, album or whole artist and Plenty Connect sends it to Lidarr, with approval if the household wants it.
- **Discover**: Recently added songs, albums and artists, new releases from artists you have, and your requests.
- **Smart downloads**: Keeps your favourites and most-played songs on the phone, within a limit you set.
- **Your server stays in charge**: Likes are your server's favourites, playlists are its playlists and plays are reported to it, so the Jellyfin app sees the same. Share playlists with people on your Jellyfin server.
- **No lock-in**: Import playlists from Spotify, Apple Music, M3U, XSPF, JSPF or CSV, with a check screen for near matches, and export any playlist the same ways.
- **Jam and speakers**: Friends on the same Wi-Fi add songs to the queue from their phone's browser, and music plays on Music Assistant and DLNA speakers.
- **Your listening story**: What you played most, by week, month and year, kept on your phone.
- **Car mode and alarms**: Big buttons that open by themselves when the phone connects to your car, and Plenty Clock can wake you to a playlist.
- **Plenty Connect**: sync and back up with your household's own server, over an encrypted link. Scan its QR code once and every Plenty app on the phone can join; an app installed later says Welcome back and joins with a tap. Syncs every 15 minutes (or as often as you pick) and a few seconds after you change something.
- **Move your data**: back up to a folder you pick, or send it to another phone by QR code over Wi-Fi.
- **Make it yours** and **Accessibility**: its own colours or the Plenty Apps family colours, any colour from a wheel, corners, spacing, date format, light, dark or true black, text size, contrast and more.
- **Privacy and security**: App lock (fingerprint, PIN or pattern) and Hide from screenshots.
- **For tinkerers**: save your settings as a readable JSON file, bring them into another phone, and see exactly what the app stores.


> Listen sends a short fingerprint of the sound (never the recording) to Shazam to name the song. Lyrics come from LRCLIB and new releases from MusicBrainz.

## Install

| | |
|---|---|
| **F-Droid** (recommended) | Add the Plenty Apps repo: on your phone, open [https://apps.plentysoftware.org/music/](https://apps.plentysoftware.org/music/) and tap **Add the Plenty Apps repo**, or in F-Droid go to Settings → Repositories → + and paste the link below. Then search for Plenty Music. |
| **Obtainium** | [Add Plenty Music to Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plentysoftware/plenty-music), or add `https://github.com/plentysoftware/plenty-music`. |
| **APK** | Download it from [Releases](https://github.com/plentysoftware/plenty-music/releases/latest). |

```
https://apps.plentysoftware.org/repo?fingerprint=DA44D65827E471D60B6237021C0DF362D208F990466E1C71A360FDCD469E2A87
```

Every Plenty app is signed with the same key, so all three give you exactly the same app. To check you have the
real thing (SHA-256):

- App signing certificate: `1A:5E:1A:45:D5:A3:11:F2:80:6E:65:D2:73:CE:D9:68:AE:A7:37:F7:D7:0C:9C:5C:8E:B4:BF:E6:2A:45:D8:3B`
- F-Droid repo key: `DA:44:D6:58:27:E4:71:D6:0B:62:37:02:1C:0D:F3:62:D2:08:F9:90:46:6E:1C:71:A3:60:FD:CD:46:9E:2A:87`

## Build

```
git clone --recurse-submodules https://github.com/plentysoftware/plenty-music
cd plenty-music
./gradlew :app:assembleFossDebug
```

## Credits

Built on [Audile](https://github.com/aleksey-saenko/MusicRecognizer), [SongRec](https://github.com/marin-m/SongRec), [Media3 ExoPlayer](https://github.com/androidx/media), [LRCLIB](https://lrclib.net/), [MusicBrainz](https://musicbrainz.org/) and [Fossify Commons](https://github.com/FossifyOrg/Commons). Thank you to everyone who made them.

| Also uses | Licence |
|---|---|
| [Media3 ExoPlayer](https://github.com/androidx/media) | Apache-2.0 |
| [OkHttp](https://github.com/square/okhttp) | Apache-2.0 |
| [smbj](https://github.com/hierynomus/smbj) | Apache-2.0 |

And the libraries in every Plenty app (Android Jetpack, Material Components, Glide, ZXing and more): [every one, with its licence](https://apps.plentysoftware.org/credits/).

## Privacy

No ads, no account, no analytics, no tracking. Your data stays on your phone, and on your own Plenty Connect server if you join one.

## Part of Plenty Apps

<p align="center"><a href="https://apps.plentysoftware.org/"><img src="https://apps.plentysoftware.org/brand/plenty-apps-logo.svg" width="300" alt="Plenty Apps"></a></p>

<p align="center">A family of free, open-source, local-first Android apps. Private by design, open for anyone to
check, and built to keep working for years without anyone's cloud.</p>

<p align="center"><a href="https://apps.plentysoftware.org/talk/"><img src="https://apps.plentysoftware.org/brand/icons/talk.svg" width="52" alt="Plenty Talk" title="Plenty Talk"></a> <a href="https://apps.plentysoftware.org/phone/"><img src="https://apps.plentysoftware.org/brand/icons/phone.svg" width="52" alt="Plenty Phone" title="Plenty Phone"></a> <a href="https://apps.plentysoftware.org/messages/"><img src="https://apps.plentysoftware.org/brand/icons/messages.svg" width="52" alt="Plenty Messages" title="Plenty Messages"></a> <a href="https://apps.plentysoftware.org/contacts/"><img src="https://apps.plentysoftware.org/brand/icons/contacts.svg" width="52" alt="Plenty Contacts" title="Plenty Contacts"></a> <a href="https://apps.plentysoftware.org/calendar/"><img src="https://apps.plentysoftware.org/brand/icons/calendar.svg" width="52" alt="Plenty Calendar" title="Plenty Calendar"></a> <a href="https://apps.plentysoftware.org/notes/"><img src="https://apps.plentysoftware.org/brand/icons/notes.svg" width="52" alt="Plenty Notes" title="Plenty Notes"></a> <a href="https://apps.plentysoftware.org/to-do/"><img src="https://apps.plentysoftware.org/brand/icons/to-do.svg" width="52" alt="Plenty To Do" title="Plenty To Do"></a> <a href="https://apps.plentysoftware.org/clock/"><img src="https://apps.plentysoftware.org/brand/icons/clock.svg" width="52" alt="Plenty Clock" title="Plenty Clock"></a> <a href="https://apps.plentysoftware.org/calculator/"><img src="https://apps.plentysoftware.org/brand/icons/calculator.svg" width="52" alt="Plenty Calculator" title="Plenty Calculator"></a> <a href="https://apps.plentysoftware.org/voice-recorder/"><img src="https://apps.plentysoftware.org/brand/icons/voice-recorder.svg" width="52" alt="Plenty Voice Recorder" title="Plenty Voice Recorder"></a> <a href="https://apps.plentysoftware.org/wallet/"><img src="https://apps.plentysoftware.org/brand/icons/wallet.svg" width="52" alt="Plenty Wallet" title="Plenty Wallet"></a> <a href="https://apps.plentysoftware.org/recipes/"><img src="https://apps.plentysoftware.org/brand/icons/recipes.svg" width="52" alt="Plenty Recipes" title="Plenty Recipes"></a> <a href="https://apps.plentysoftware.org/files/"><img src="https://apps.plentysoftware.org/brand/icons/files.svg" width="52" alt="Plenty Files" title="Plenty Files"></a> <a href="https://apps.plentysoftware.org/maps/"><img src="https://apps.plentysoftware.org/brand/icons/maps.svg" width="52" alt="Plenty Maps" title="Plenty Maps"></a> <a href="https://apps.plentysoftware.org/connect/"><img src="https://apps.plentysoftware.org/brand/icons/connect.svg" width="52" alt="Plenty Connect" title="Plenty Connect"></a></p>

<p align="center"><a href="https://apps.plentysoftware.org/">See all the apps</a> · <a href="https://github.com/plentysoftware/plenty-apps">The shared code</a></p>

## Licence

GPL-3.0. See [LICENSE](LICENSE).
