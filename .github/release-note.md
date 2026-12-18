**Plenty Music 0.22.0 (beta)**

A fix-up release, on the same shared code as every other Plenty app. Your music sources, library, playlists, downloads and settings stay as they are when you update.

Fixed:

- **WebDAV folders** can be listed again (Nextcloud, ownCloud and other WebDAV servers).
- **Headphone and car buttons** start your music again after Android has closed Music.
- **Add a music source** shows only the boxes the kind you chose needs, and Save no longer sits over the password or the gesture bar.
- **Playlists** show their name once, on the tile.
- **Transfer between devices** and What's stored do what they say, and Help, Plenty Software and the privacy policy in Settings open their pages.
- No button says "That isn't ready in this test build yet." any more: Music Assistant's Forget works.
- Long rows no longer overlap the next one, and swiping over a text box no longer brings up the keyboard; tap it to type.

Changed:

- **Join Plenty Connect** is one page in every Plenty app: Use Plenty Connect? when another Plenty app here has joined, otherwise Scan the QR code or Paste a join link. The camera is asked for only when you tap Scan.
- **Choices** (a setting's options, a playlist for car mode) act on one tap.
- **Help** opens in the app, with Music's own answers first, and **Send feedback** writes an email or a GitHub report for you to send.

New:

- **Privacy and security**: offline mode (nothing leaves the phone), a proxy or Tor for outside services, and What this app sent (every outside address this month, how often and when). **About** says whether this is Plenty Software's own build (Is this app genuine?).
- **About** shows the version of the shared Plenty code, and Privacy is the last row.
- **Backups** keep the recycle bin.
- **Add from Plenty Connect** (Settings › Music sources, once you've joined): your household's Jellyfin or Emby, set up once on the Plenty Connect server. Pick who you are and Jellyfin signs you in with no password; Emby fills everything in and asks for your password once.
- **Chosen playlists** for Smart downloads: tick the playlists to keep on this phone, and they download and stay up to date by themselves.
- **Your own equaliser**: Settings › Sound › Custom has ten sliders for whatever is playing now (this phone, a speaker, the car), heard as you let go.
- **Android Auto search**: type in the car's search to find songs, albums and artists; a song plays the songs found from there.
- **Network folders (SMB)**: a NAS or a PC's shared folder, as a music source (Settings › Music sources › Add a source).
- **Settings › Requests** says whether your household's server has Lidarr ready, and lists your requests.
- **On a tablet or sideways**, an album, artist or playlist opens beside your library.
- Turning the equaliser on or off, or picking a preset, is heard straight away.
