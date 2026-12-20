# Plenty Music: status

**Released:** 0.22.0 (beta) on Plenty Core 0.33.0, 19 Dec 2026, family key checked; F-Droid and the website list it. 0.21.0 kept as the fallback.

**Working on:** 0.23.0, the UI round (outcome letter 1.1.0), on branch `ui-0230` from `rust`. Part one stays on Core 0.33.0 (the rewritten `d69f3c9`); part two moves to Core 0.34.0. `VERSION_NAME` is still 0.22.0: raised when 0.23.0 is ready.

## Part one (Core 0.33.0), 20 Dec

- **Either address alone works (MUS-01):** at home, away from home, or both. **Any failure at one address tries the other** (no answer, plain http away, a moved address, another network's router or sign-in page); the address that answered goes first next time; the server that answered names the problem (MUS-02). An address typed without `http(s)://` is completed: `http://` for a name or number on your own network, else `https://`.
- **Wording (Declan):** Server name (e.g. "My Jellyfin"), Server address (at home) (e.g. `http://192.168.1.20:8096`), Server address (away from home) (e.g. `https://music.example.com`), Username, each box with its example; a line that either address is enough. WebDAV: Server address, Music folder; SMB: Computer, Share and folder (0.20.4's labels). Music Assistant: Server address, with an example.
- **Change a source** (0.20.4 had it; the Rust app had lost it): Settings › Music sources › a source › Change. The form filled in, its kind fixed, an empty password keeps the current one (and a Jellyfin sign-in is kept while the username and one address stay). This is where an away address is added later.
- **Backup password at the first source (MUS-04, decision 10):** after the first server source is added (by hand or from Plenty Connect) with no backup password yet, Music asks for one ("Not now" leaves it). Once chosen, on a phone joined to Plenty Connect with backups going nowhere, a daily backup to Plenty Connect is switched on. Backups hold the sources and their sign-ins, locked.
- **Words (MUS-06, W1, W4):** the English typed in the code is in `crates/music/words/en.json` (form, first open, bin, story, problems, Settings sections, downloads, widgets). Settings card `w("settings")` / `w("app_home_name")`; the short name "Music" inside the app.
- **Sweeps:** W5 GPL-3.0-or-later (Cargo, About); W6 the version from Cargo (`env!`), with a test that it matches `gradle.properties`, and Jellyfin's client version from it; W10 every action in `release.yml` pinned by commit (rust-cache v2.9.3, the notify workflow); W11 clearing every Listen find asks first, with the count (other deletes already follow §6.5); H1 check clean. P2 (README, SECURITY from plenty-fdroid) waits for P1.
- **Tests added:** either address, fallback, typed addresses, order remembered, away-only same source, version, Settings card.

## Waits for Core 0.34.0 (part two)

- MUS-03 sources and sign-ins synced to the account, sealed (`Single` records; restored on a new phone). Until then they come back from the backup.
- MUS-05 Core's `ServerForm` (the form above moves onto it); Jellyfin's Quick Connect button on the form (0.20.4 had it; only Add from Plenty Connect has it now): to build with `ServerForm`.
- Centred, blurred menus (C1); top-bar order (C2); loading bar (C3); search boxes (C4); one permission at a time (C7); honest "Synced" and the join runner (C9); W9 pictures as artifacts with the Core pin.

## Runs

- e6f893d: **Build 50572737429 green** (fmt, clippy, tests, Android). Screens 50572739521 and Household 50572741955 were still running when paused.
- Pixel 3a (debug, 20 Dec): first open's words, the form's labels per kind (Jellyfin, WebDAV, SMB), Save with only the away address tries it ("Can't reach the server right now"), Save with none asks for an address. Change not tried (needs a real server). Debug app uninstalled.
- **Paused for laptop heat (20 Dec).** On resume: read Screens and Household; if red, one round of fixes and run all three again.

## Decisions made for Declan

- 20 Dec: an address typed with no `http(s)://` gets `http://` on your own network (Jellyfin and Navidrome start on plain http there) and `https://` elsewhere.
- 20 Dec: the server name stays first in the form (Core 0.34.0's `ServerForm` order), now labelled "Server name" with an example, so it isn't mistaken for the username.
- 20 Dec: choosing the backup password after the first source turns on a daily backup to Plenty Connect when joined and no backup place is set (the default way is the best way); it can be changed in Settings › Backups.
- 20 Dec: deletes that ask (§6.5): a whole source, every download, an album's downloads, the whole list of finds. One playlist or one find goes straight to the bin with Undo.
- 16 to 19 Dec (still standing): Jellyfin's device id `plenty-music-<ANDROID_ID>`; Transfer and backups carry the sign-ins locked; folder sync stays off; the bin travels in backups. History: git and the inbox's Music card.
