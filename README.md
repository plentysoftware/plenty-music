<p align="center">
  <img src="docs/icon.svg" width="112" alt="Plenty Music icon">
</p>

<h1 align="center">Plenty Music</h1>

<p align="center">
  <strong>Your music, your server.</strong><br>
  Free and open source, for Android. Private by design: no account, no ads, no tracking.
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-music/releases"><img alt="Beta version" src="https://img.shields.io/github/v/release/plentysoftware/plenty-music?include_prereleases&label=beta&color=ffcd00"></a>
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
  <a href="#help">Help</a> ·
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

> **Beta.** Plenty Music is in beta (versions 0.x; the badge above shows the newest). It works, but expect the odd rough edge, and back up anything important. Releases marked "(beta)" may not have been tried on a phone yet.

## What it does

- **All your music together**: Jellyfin, Emby, Navidrome and Subsonic servers, SMB and WebDAV folders, and this phone, merged into one library with no doubles.
- **Plays nearly everything**: MP3, AAC, ALAC, FLAC, Ogg, Opus, WAV, WebM, AMR, AC-3, E-AC-3, DTS and TrueHD on the phone. WMA, APE, WavPack, AIFF, DSD, TTA and Musepack play from Jellyfin, Emby and Navidrome, which convert them as they play.
- **Sounds right**: Gapless playback, a 10-band equaliser saved for each pair of headphones or speaker, volume levelling and a sleep timer.
- **Android Auto**: your pins, Liked songs, playlists, albums, artists and downloads on the car's screen, and "Hey Google, play … on Plenty Music".
- **Home your way**: pin albums, artists and playlists; choose which sections Home shows and in what order, and which tab it opens on. Recently played and pinned items sit at the top of Library too.
- **Offline mode**: one switch shows only downloaded songs and music on the phone, and nothing is fetched.
- **Carry on elsewhere**: start a song on your phone and pick it up at the same spot on your tablet (through Plenty Connect 0.20.0 or newer).
- **Share with someone**: send a song, album or playlist as a link, by QR code or any app.
- **Sync with another device**: your sources, pins and settings, end to end encrypted between your own devices on the same Wi-Fi (Settings › Plenty Connect › Other ways to sync). Never the music itself.
- **Widgets**: Now playing on your home screen, and a one-tap Listen button.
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
- **Transfer between devices and backups**: back up to a folder you pick (locked with your backup password), or send everything to another device by QR code over Wi-Fi.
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

## Help

### Plenty Music

<details>
<summary><b>Which servers does it work with?</b></summary>

Jellyfin, Emby, Navidrome and any Subsonic server, SMB and WebDAV folders (like a NAS), and the music on your phone, all merged into one library with no doubles. Add each one as a source in the app.

</details>

<details>
<summary><b>Do my likes and playlists stay on my server?</b></summary>

Yes. Likes are your server's favourites, playlists are its playlists and plays are reported to it, so the Jellyfin app (or your other players) see the same.

</details>

<details>
<summary><b>How does Listen name a song? Does it record me?</b></summary>

It sends a short fingerprint of the sound (never the recording itself) to Shazam to name the song, then plays it from your library if you have it, or opens it in another app.

</details>

<details>
<summary><b>How do music requests work?</b></summary>

Ask for a song, album or artist, and your Plenty Connect server sends it to Lidarr (with an admin's approval if the household wants that). An admin sets Lidarr up on the server's **Music** page.

</details>

<details>
<summary><b>Can I play to speakers?</b></summary>

Yes, to Music Assistant (set up on the server) and DLNA speakers. **Jam** lets friends on the same Wi-Fi add songs to the queue from their phone's browser.

</details>

<details>
<summary><b>Can I listen offline?</b></summary>

Yes. Download albums and playlists, or turn on **Smart downloads** (Settings › Streaming and downloads) to keep your favourites and most-played songs on the phone within a limit you set. Then turn on **Offline mode** (in Library, next to Sort, or in Settings › Streaming and downloads): only music that plays with no connection shows, and nothing is fetched.

</details>

<details>
<summary><b>Which kinds of music file does it play?</b></summary>

On the phone: MP3, AAC and ALAC (M4A), FLAC, Ogg Vorbis, Opus, WAV, WebM and Matroska audio, AMR, AC-3, E-AC-3, DTS and TrueHD. Files the phone can't open by itself (WMA, APE, WavPack, AIFF, DSD, TTA, Musepack, TAK) play from Jellyfin and Emby, which convert them to FLAC as they play, or from Navidrome (converted to MP3). In a folder or on the phone, those files are counted under Settings › Music sources instead of failing to play.

</details>

<details>
<summary><b>Can my household's Jellyfin be set up once for everyone?</b></summary>

Yes, with Plenty Connect 0.20.0 or newer. An admin signs the server in to Jellyfin on its **Music** page and says which Jellyfin user each person is (or lets people pick). Then on any phone: Settings › Music sources › **Add from Plenty Connect**, and you're signed in without typing a password. Your sources, pins and settings are in your phone's backups on the server, so a new phone gets them back. (Emby has no Quick Connect, and Jellyfin's can be turned off: then the address and user name are filled in and you type the password once.)

</details>

<details>
<summary><b>Does it work with Android Auto?</b></summary>

Yes. Plug in or connect to your car and Plenty Music is there with Home (pins, Liked songs, Recently played), Playlists, Albums, Artists and Downloads. If it doesn't show, open Android Auto's settings on the phone and turn Plenty Music on under Customise launcher.

</details>

<details>
<summary><b>What's "Carry on"?</b></summary>

If you've joined Plenty Connect, Home on your other phone or tablet shows what you were playing and where you were up to, with **Play here**. Only your own devices see it. Turn it off in Settings › Home and Library.

</details>

<details>
<summary><b>Can I bring my Spotify playlists?</b></summary>

Yes: import playlists from Spotify, Apple Music, M3U, XSPF, JSPF or CSV, with a check screen for near matches, and export any playlist the same ways.

</details>

### Every Plenty app

The same in every app, so you only learn it once. Also on [the help page](https://apps.plentysoftware.org/help/).

**Getting started**

<details>
<summary><b>Is it really free? What's the catch?</b></summary>

There isn't one. Every Plenty app is free and open source (GPL-3.0): no ads, no account, no analytics, no tracking and nothing to pay for. The code is all on GitHub for anyone to read and check.

</details>

<details>
<summary><b>Do I need a server or an account?</b></summary>

No. Every app works fully on its own phone, offline. **Plenty Connect** is an optional server you can run at home so your phones and your household stay in step and backed up. Nobody needs an account anywhere.

</details>

<details>
<summary><b>Which Android do I need?</b></summary>

Android 8 or newer, on any phone or tablet. No Google Play services needed, so they run on GrapheneOS, CalyxOS, /e/OS and LineageOS too.

</details>

<details>
<summary><b>How do I get updates?</b></summary>

If you installed from the [Plenty F-Droid repo](https://apps.plentysoftware.org/), F-Droid (or Droid-ify, Neo Store) updates them for you. With Obtainium, use the **Add to Obtainium** button on each app's page. From GitHub, download the newest APK from the app's releases and open it: it installs over the old one and keeps everything.

</details>

<details>
<summary><b>Why is it called "beta"?</b></summary>

Versions starting with 0 (like 0.20.0) are beta releases: they work, and people use them every day, but expect the odd rough edge and keep a backup of anything important. Version 1.0 means the app is finished and checked on real phones.

</details>

<details>
<summary><b>Android says the app is from an unknown source, or blocks a setting</b></summary>

That's normal for apps not from the Play Store. Allow your app store (or browser) to install apps when Android asks. On Android 13 and newer, some settings (like being the default phone app, or reading notifications) are blocked for side-loaded apps until you allow them: open **Settings › Apps ›** the app, tap the three dots at the top right, then **Allow restricted settings**, and confirm with your screen lock.

</details>

<details>
<summary><b>I had the apps before December 2026, and now there are two of each</b></summary>

The apps moved to Plenty Software, so each one has a new app ID (`org.plentysoftware.…`; it was `family.plenty.…`) and Android treats it as a new app. Install the new one, bring your things across (join Plenty Connect again, or **Move your data** in the old app and bring it in on the new one), check everything is there, then uninstall the old one. If you used the F-Droid repo, remove the old repo and add the new one: the fingerprint is the same.

</details>

**Your data**

<details>
<summary><b>Where is my data kept? Is any of it sent anywhere?</b></summary>

On your phone. It only leaves when you send it: to your own Plenty Connect server, an account you added (like Nextcloud or Jellyfin), or a person you share with. There is no analytics, crash reporting or advertising ID in any Plenty app.

</details>

<details>
<summary><b>How do I back up?</b></summary>

Open **Settings › Your data › Choose what to export**: one file with your data, settings and look (tick what goes in), locked with a password if you like: keep it somewhere safe, like a USB stick or a cloud folder. Some apps (Notes, To Do and others) also make automatic backups to a folder you pick (**Settings › Backups**). With Plenty Connect, your things are on your server too, and the server backs itself up every night.

</details>

<details>
<summary><b>How do I move to a new phone?</b></summary>

**With Plenty Connect:** install the apps on the new phone and join (scan the QR code in the Plenty Connect app and tap **Join all my apps**, or answer **Use Plenty Connect?** when an app starts for the first time). Everything of yours comes straight down.

**Without a server:** on the old phone, open **Settings › Your data › Move to a new phone**, and follow the steps on both phones. Both phones need the same Wi-Fi (or one phone's hotspot). It's encrypted and goes straight from phone to phone. Or save a file on the old phone and bring it in on the new one.

</details>

<details>
<summary><b>Does bringing something in replace what I have?</b></summary>

No. Bringing things in always adds: anything with the same name is kept twice rather than written over, and nothing you have is removed. With **Export everything**, you tick exactly what comes back.

</details>

<details>
<summary><b>I deleted something by mistake</b></summary>

Look in the app's **Recycle bin** (in Settings, or the app's menu): deleted things wait there for 30 days. With Plenty Connect, an admin can also put back anything deleted in the last 30 days from **Recently deleted** on the server's web page or in the Plenty Connect app, and it comes back on every phone it was on.

</details>

<details>
<summary><b>What does the backup password do? I forgot it.</b></summary>

It locks every automatic backup, so a copied backup is no use to anyone else. It's kept sealed by your phone's secure hardware. If you forget it, backups made with it can't be opened: nobody (us included) can get it back. Set a new one and make a fresh backup straight away.

</details>

**Plenty Connect (optional)**

<details>
<summary><b>How do I join my household's server?</b></summary>

Easiest: install the **Plenty Connect** app, scan the QR code from the server's web page (**Add a device**), then tap **Join all my apps**. Every Plenty app on the phone joins as you. Apps installed later ask **Use Plenty Connect?** when they start, or say **Welcome back**: one tap and they're in. You can also join one app on its own from its **Settings › Plenty Connect › Scan the QR code**.

</details>

<details>
<summary><b>How do I share something with my family?</b></summary>

Join Plenty Connect first. Then open the list, calendar, note, card or recipe and tap **Share** (**Who sees it**), and choose **Shared with family**: **Everyone in the household** or the people you pick, each able to edit or view only. (**On your account** keeps it to yourself on all your phones; **This phone only** keeps it off the server altogether.) You stay the owner: only you can change who it's shared with, or delete it. Taking a share away takes it off their phones. Without a server, you can still send one thing to a phone nearby with a QR code.

</details>

<details>
<summary><b>Something shared with me says "View only"</b></summary>

Whoever shared it chose view only. Ask them to change you to **Can edit**.

</details>

<details>
<summary><b>How do I stop syncing, or leave the server?</b></summary>

In the app's **Settings › Plenty Connect**: **Disconnect this app** stops only that app (your data stays on the server). **Leave the server** takes you off on every phone: choose to keep your data on the server, or have it deleted in 30 days. What's on your phones stays on your phones either way.

</details>

<details>
<summary><b>Is it safe? Who can see my things on the server?</b></summary>

Only you, and the people you share with. The link between phone and server is encrypted (even at home), the data is encrypted on the server's disk, and each app signs every request with its own key. Admins run the server, but each person has their own space.

</details>

<details>
<summary><b>Where do I find the full guide?</b></summary>

The [Plenty Connect guide](https://github.com/plentysoftware/plenty-connect/blob/main/docs/guide.md) covers setting the server up, people and admins, passphrases, phones, sharing, backups, updates, Home Assistant and getting to it away from home.

</details>

**Settings and privacy**

<details>
<summary><b>How do I lock the app?</b></summary>

Open **Settings › Privacy and security › App lock** and choose fingerprint or face, a PIN or a pattern, and how long it stays unlocked after you leave it. The PIN and pattern are kept on the phone as a salted hash. Turn on **Hide from screenshots** there too: it also blanks the app's preview in your recent apps.

</details>

<details>
<summary><b>Every app's settings are in the same order</b></summary>

On purpose: **Plenty Connect** (and Other ways to sync), **Your data**, **Backups** and **Recycle bin**, then the app's own settings, **Notifications**, **Permissions**, **Make it yours** (colours, dark mode, widgets), **Accessibility**, **Language and region**, **Format**, **Privacy and security**, and **Help**, **Send feedback** and **About**. Search settings is at the top of every page.

</details>

<details>
<summary><b>Can I copy my look and settings to another app or phone?</b></summary>

Yes: **Settings › Your data › Choose what to export**, tick only **Settings**, then bring the file in on the other phone (**Choose what to import**). It holds settings only (colours, layout, accessibility), never your data or anything secret. **Reset settings** puts every setting back without touching your data or app lock.

</details>

<details>
<summary><b>Reminders or notifications come late, or not at all</b></summary>

Some phones close apps in the background to save battery. In the app's settings, allow **Alarms and reminders** if it asks, turn notifications on, and set the app's battery use to **Unrestricted** (**Settings › Apps ›** the app **› Battery**). [dontkillmyapp.com](https://dontkillmyapp.com/) has steps for each phone brand.

</details>

**Problems and ideas**

<details>
<summary><b>The app closed unexpectedly</b></summary>

Sorry about that. The next time you open it, it says so and offers **Copy details**. Those details stay on your phone: nothing is sent anywhere. Paste them into an email or a GitHub issue (**Settings › Send feedback**) and we'll fix it.

</details>

<details>
<summary><b>How do I report a problem or suggest something?</b></summary>

**Settings › Send feedback**: email Plenty Software (no account needed; tick the box to add the app and Android versions and the phone's model), or report it on GitHub (needs a GitHub account; everyone can see it). Or email [support@plentysoftware.org](mailto:support@plentysoftware.org) yourself. Security problems: please follow the app's **SECURITY.md** instead of a public issue.

</details>

<details>
<summary><b>Can I help?</b></summary>

Yes: report bugs, suggest ideas, or send a pull request. Every app builds with Android Studio from its GitHub repo (see **Build** on its page).

</details>

Still stuck? [Open an issue](https://github.com/plentysoftware/plenty-music/issues/new) or email [support@plentysoftware.org](mailto:support@plentysoftware.org).

## Build

From 0.21.0 Plenty Music is written in Rust on Plenty Core (`crates/`), with a thin Android shell (`android/`). GitHub
Actions builds it (`.github/workflows/build.yml`); to build on your own computer you need Rust, the Android NDK and
`cargo-ndk`:

```
git clone --recurse-submodules https://github.com/plentysoftware/plenty-music
cd plenty-music
cargo test --workspace                 # the engine and the app logic
tools/build-rust.sh                    # the app's library for the emulator (x86_64)
cd android && ./gradlew :app:checkDebug
```

## Credits

Built on [Audile](https://github.com/aleksey-saenko/MusicRecognizer), [SongRec](https://github.com/marin-m/SongRec), [Media3 ExoPlayer](https://github.com/androidx/media), [LRCLIB](https://lrclib.net/), [MusicBrainz](https://musicbrainz.org/) and [Fossify Commons](https://github.com/FossifyOrg/Commons). Thank you to everyone who made them.

| Also uses | Licence |
|---|---|
| [Media3 ExoPlayer](https://github.com/androidx/media) | Apache-2.0 |
| [Jellyfin's Media3 FFmpeg decoder](https://github.com/jellyfin/jellyfin-androidx-media) and [FFmpeg](https://ffmpeg.org/) | GPL-3.0 |
| [OkHttp](https://github.com/square/okhttp) | Apache-2.0 |
| [smbj](https://github.com/hierynomus/smbj) | Apache-2.0 |

And the libraries in every Plenty app (Android Jetpack, Material Components, Glide, ZXing and more): [every one, with its licence](https://apps.plentysoftware.org/credits/).

## Privacy

No ads, no account, no analytics, no tracking. Your data stays on your phone, and on your own Plenty Connect server if you join one.

## Part of Plenty Apps

<p align="center"><a href="https://apps.plentysoftware.org/"><img src="https://apps.plentysoftware.org/brand/plenty-apps-logo.svg" width="300" alt="Plenty Apps"></a></p>

<p align="center">A family of free, open-source, local-first Android apps. Private by design, open for anyone to
check, and built to keep working for years without anyone's cloud.</p>

<p align="center"><a href="https://apps.plentysoftware.org/talk/"><img src="https://apps.plentysoftware.org/brand/icons/talk.svg" width="52" alt="Plenty Talk" title="Plenty Talk"></a> <a href="https://apps.plentysoftware.org/phone/"><img src="https://apps.plentysoftware.org/brand/icons/phone.svg" width="52" alt="Plenty Phone" title="Plenty Phone"></a> <a href="https://apps.plentysoftware.org/messages/"><img src="https://apps.plentysoftware.org/brand/icons/messages.svg" width="52" alt="Plenty Messages" title="Plenty Messages"></a> <a href="https://apps.plentysoftware.org/contacts/"><img src="https://apps.plentysoftware.org/brand/icons/contacts.svg" width="52" alt="Plenty Contacts" title="Plenty Contacts"></a> <a href="https://apps.plentysoftware.org/calendar/"><img src="https://apps.plentysoftware.org/brand/icons/calendar.svg" width="52" alt="Plenty Calendar" title="Plenty Calendar"></a> <a href="https://apps.plentysoftware.org/notes/"><img src="https://apps.plentysoftware.org/brand/icons/notes.svg" width="52" alt="Plenty Notes" title="Plenty Notes"></a> <a href="https://apps.plentysoftware.org/to-do/"><img src="https://apps.plentysoftware.org/brand/icons/to-do.svg" width="52" alt="Plenty To Do" title="Plenty To Do"></a> <a href="https://apps.plentysoftware.org/clock/"><img src="https://apps.plentysoftware.org/brand/icons/clock.svg" width="52" alt="Plenty Clock" title="Plenty Clock"></a> <a href="https://apps.plentysoftware.org/calculator/"><img src="https://apps.plentysoftware.org/brand/icons/calculator.svg" width="52" alt="Plenty Calculator" title="Plenty Calculator"></a> <a href="https://apps.plentysoftware.org/voice-recorder/"><img src="https://apps.plentysoftware.org/brand/icons/voice-recorder.svg" width="52" alt="Plenty Voice Recorder" title="Plenty Voice Recorder"></a> <a href="https://apps.plentysoftware.org/wallet/"><img src="https://apps.plentysoftware.org/brand/icons/wallet.svg" width="52" alt="Plenty Wallet" title="Plenty Wallet"></a> <a href="https://apps.plentysoftware.org/recipes/"><img src="https://apps.plentysoftware.org/brand/icons/recipes.svg" width="52" alt="Plenty Recipes" title="Plenty Recipes"></a> <a href="https://apps.plentysoftware.org/files/"><img src="https://apps.plentysoftware.org/brand/icons/files.svg" width="52" alt="Plenty Files" title="Plenty Files"></a> <a href="https://apps.plentysoftware.org/weather/"><img src="https://apps.plentysoftware.org/brand/icons/weather.svg" width="52" alt="Plenty Weather" title="Plenty Weather"></a> <a href="https://apps.plentysoftware.org/warranty/"><img src="https://apps.plentysoftware.org/brand/icons/warranty.svg" width="52" alt="Plenty Warranty" title="Plenty Warranty"></a> <a href="https://apps.plentysoftware.org/gallery/"><img src="https://apps.plentysoftware.org/brand/icons/gallery.svg" width="52" alt="Plenty Gallery" title="Plenty Gallery"></a> <a href="https://apps.plentysoftware.org/mail/"><img src="https://apps.plentysoftware.org/brand/icons/mail.svg" width="52" alt="Plenty Mail" title="Plenty Mail"></a> <a href="https://apps.plentysoftware.org/maps/"><img src="https://apps.plentysoftware.org/brand/icons/maps.svg" width="52" alt="Plenty Maps" title="Plenty Maps"></a> <a href="https://apps.plentysoftware.org/plants/"><img src="https://apps.plentysoftware.org/brand/icons/plants.svg" width="52" alt="Plenty Plants" title="Plenty Plants"></a> <a href="https://apps.plentysoftware.org/connect/"><img src="https://apps.plentysoftware.org/brand/icons/connect.svg" width="52" alt="Plenty Connect" title="Plenty Connect"></a></p>

<p align="center"><a href="https://apps.plentysoftware.org/">See all the apps</a> · <a href="https://github.com/plentysoftware/plenty-apps">The shared code</a></p>

## Licence

GPL-3.0. See [LICENSE](LICENSE).
