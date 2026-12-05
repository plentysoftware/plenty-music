# Security and privacy

Plenty Music is built on one rule: **your data is yours.** This page says exactly what that means, so you (or anyone)
can check it against the code.

## What it promises

- **No ads, no analytics, no tracking, no crash reporting, no account.** The app contains no advertising or
  analytics libraries and never talks to Plenty Apps or anyone else on its own.
- **Your data stays on the phone**, in the app's private storage, which other apps can't read.
- **No accidental cloud copies.** Android's cloud backup and device-to-device copy are switched off for the app
  (`allowBackup="false"` and `dataExtractionRules` excluding everything), so nothing ends up in Google's cloud.
  You move data yourself with *Move your data*, or through your own Plenty Connect server.
- **Encrypted when it leaves.** To a Plenty Connect server: every request is signed with a key made in the phone's
  hardware keystore (it can't be copied out), and the content is encrypted (P-256 key agreement, HKDF-SHA256,
  AES-256-GCM) to the server's key, which the phone checks against the fingerprint in the QR code. To another
  phone: encrypted with a one-time key that's only in the QR code, and only to a phone on the same Wi-Fi.
- **No plain http on the internet.** http:// is only used for addresses on your own network (192.168..., 10...,
  .local, Tailscale); anything going out to the internet must be https.
- **App lock**: fingerprint, PIN or pattern (Settings, Privacy and security). PINs and patterns are stored as a
  salted PBKDF2-SHA256 hash, not the PIN itself.
- **Hide from screenshots**: keeps the app out of screenshots, screen recordings and the recent-apps preview.
- **Only the permissions it needs**, each explained when it's asked for.
- **Settings files never hold secrets**: saving your settings to a file leaves out PINs, keys, tokens, passwords
  and server addresses.

## What it can't protect against

- Someone who has your unlocked phone, or a phone that's rooted or has malware with full access.
- What happens to data after you send it somewhere yourself (a file you share, an account you add).
- Your Plenty Connect server can read the household's data (that's how its web page shows it). It's encrypted on
  the server's disk, so a copied disk or backup can't be read without its key. See plenty-connect's SECURITY.md.

Home Assistant tokens are kept only in the app's private storage and never go into settings files.

## Plenty Music in particular

- **Sign-ins** (Jellyfin and Emby tokens, Subsonic, WebDAV and SMB passwords, and keys for AudD, ACRCloud, Odesli
  and Music Assistant) are locked with a key in Android's keystore. They go into *Move your data* files and your
  phone's backups on your own Plenty Connect server, so a new phone works straight away: lock export files with a
  password.
- **Signing in through Plenty Connect** uses Jellyfin's Quick Connect: the phone starts it, the server approves it
  for the Jellyfin user an admin linked to you, and the phone gets its own key. The admin's Jellyfin key never
  leaves the server.
- **Listen** only uses the microphone while its screen is listening and you started it (or its own widget or Quick
  Settings tile did). Other apps can open the screen but can't start the microphone.
- **Android Auto and other controllers**: anything can play, pause and skip (that's how Bluetooth and the lock
  screen work), but only Plenty Music, Android Auto, the system and other trusted controllers can browse your
  library.
- **Jam** only listens on your Wi-Fi, with a one-time key in the QR code, and ends by itself after 30 minutes with
  no guests and no music.
- **Speakers** (Music Assistant, DLNA) get the song's web address from your server, which includes a sign-in key for
  that song. Only play on speakers you trust.
- **What it talks to**: your own servers; Shazam (a sound fingerprint, only while Listen listens) or AudD/ACRCloud if
  you choose them; MusicBrainz and the Cover Art Archive (Discover); LRCLIB (lyrics your server doesn't have);
  Odesli (Listen's "open in" links, through Plenty Connect when you've joined). Offline mode stops all of these.
  Settings › Privacy and security › What Plenty Music sends lists the same, with switches.

## Reporting a problem

Found a way to get at someone's data, or anything else that weakens the promises below? Please tell us privately
first: open a [security advisory](https://github.com/plentysoftware/plenty-music/security/advisories/new) on this repo
(only the maintainers can see it). Say what you found and how to repeat it. You'll get an answer within a week,
and credit in the release notes if you'd like it.

Please don't open a public issue for security problems until they're fixed.
