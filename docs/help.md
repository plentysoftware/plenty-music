# Plenty Music help

Short answers for the things people ask most. Still stuck? Email **support@plentysoftware.org** or
[open an issue](https://github.com/plentysoftware/plenty-music/issues).

## Getting started

**Add your music.** Settings (the cog, top right) › **Music sources** › **Add a source**. Pick Jellyfin, Navidrome,
Emby, a WebDAV folder or a network (SMB) folder and sign in. Songs on your phone are already in.

**At home and away.** A server can have two addresses: **Server address (at home)**, such as
`http://192.168.1.20:8096`, and **Server address (away from home)**, such as `https://music.example.com`. Either one
alone is enough. With both, Music uses whichever answers, wherever you are. To add one later: Settings › Music
sources, tap the source › **Change**.

**Your household has Plenty Connect?** Settings › Music sources › **Add from Plenty Connect**. Pick who you are and
you're signed in to the household's Jellyfin with no password.

## Playing

- Tap any song to play it with the rest of its album or list. Hold a song for more (play next, add to a playlist,
  download, song radio).
- The bar along the bottom is what's playing. Tap it for the big player, lyrics, the queue, the sleep timer and
  speakers.
- **Offline mode** (Library, next to Sort): only downloaded music and songs on the phone. Tap **Turn off** on the
  banner to go back.

## Home and Library

- **Pin** an album, artist or playlist: open it and tap the pin at the top. Pins show on Home, at the top of Library
  and in Android Auto.
- **Change Home**: Settings › **Home and Library**. Turn sections on or off, move them up or down, and pick the tab
  Music opens on.

## Listen (what's this song?)

Tap the Listen button at the top (or the Listen widget, or the Quick Settings tile) and hold the phone near the
music. If it's in your library, play it; if not, open it in the apps you picked in Settings › Listen, or request it.

## In the car

- **Android Auto**: Plenty Music shows up by itself. If not, Android Auto's settings › Customise launcher › turn on
  Plenty Music.
- **Car mode**: big buttons, opens by itself when your car's Bluetooth connects (Settings › In the car).

## Sharing and your other devices

- **Share with someone**: a song's ⋯ menu, or the ⋯ at the top of an album or playlist › **Share with someone**. It
  sends a link (a QR code their camera reads, or any app on your phone), never the music itself.
- **Carry on**: with Plenty Connect, Home on your other phone or tablet shows what you were playing, with
  **Play here** at the same spot. Turn it off in Settings › Home and Library.
- **Sync with your other phone**: Settings › Plenty Connect › **Other ways to sync**. Your sources, pins and
  settings go between your own two phones on the same Wi-Fi, end to end encrypted. Songs stay on your servers.

## Widgets

Settings › Make it yours shows them too. Hold an empty spot on your home screen › Widgets › Plenty Music.
**Now playing** has play, pause and skip; **Listen** names a song with one tap.

## Which files play?

MP3, AAC and ALAC (M4A), FLAC, Ogg, Opus, WAV, WebM and Matroska audio, AMR, AC-3, E-AC-3, DTS and TrueHD play
on the phone. WMA, APE, WavPack, AIFF, DSD, TTA, Musepack and TAK play from Jellyfin, Emby or Navidrome, which
convert them as they play.

## Something's wrong

- **A source says "Problem"**: Settings › Music sources, tap it › Change, and check the addresses, username and password. Try
  the address in a web browser on the phone.
- **A song won't play**: try Settings › Streaming and downloads › On Wi-Fi › 320 kbps, so the server converts it.
- **Listen can't hear**: Settings › **Permissions** › Microphone should say Allowed (tap it to ask again).
- **"Plain http is only used for addresses at home"**: away from home, use your server's https address (Settings ›
  Music sources, tap it › Change › Server address (away from home)). Plain http sends your sign-in in the open, so
  Music only uses it on your own network.
- **Requests or Music Assistant say "not set up"**: an admin sets them up once on the Plenty Connect web page
  (Music tab).

Your privacy: Settings › Privacy and security › **What Music sends**.
