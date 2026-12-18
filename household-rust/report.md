# Household check: org.plentysoftware.music.debug

## Problems

- Fresh install after Plenty Connect was joined: the app didn't join through Use Plenty Connect?
- screenshots allowed in org.plentysoftware.music.debug before its first start (run-as)

Screen: normal, 1080x2400, text 1x (set up by the workflow)


## Plenty Connect app first


- screenshots allowed in org.plentysoftware.connect.debug before its first start (run-as)

![Plenty Connect app: joined](shots/001-plenty-connect-app-joined.png)  
Plenty Connect app: joined

- the Plenty Connect app joined the test household


## light


![light: first open 1](shots/002-light-first-open-1.png)  
light: first open 1

![light: main screen](shots/003-light-main-screen.png)  
light: main screen

![light: tab Home](shots/004-light-tab-home.png)  
light: tab Home

![light: tab Search](shots/005-light-tab-search.png)  
light: tab Search

![light: tab Library](shots/006-light-tab-library.png)  
light: tab Library

![light: tab Library: Liked songs](shots/007-light-tab-library-liked-songs.png)  
light: tab Library: Liked songs

- light: tab Library: opened Liked songs

![light: tab Library: Liked songs > More (changed)](shots/008-light-tab-library-liked-songs-more-changed.png)  
light: tab Library: Liked songs > More (changed)

![light: tab Discover](shots/009-light-tab-discover.png)  
light: tab Discover

![light: top bar Listen](shots/010-light-top-bar-listen.png)  
light: top bar Listen

![light: top bar Your listening story](shots/011-light-top-bar-your-listening-story.png)  
light: top bar Your listening story

![light: top bar New releases](shots/012-light-top-bar-new-releases.png)  
light: top bar New releases

![light: settings](shots/013-light-settings.png)  
light: settings

![Settings > Plenty Connect](shots/014-settings-plenty-connect.png)  
Settings > Plenty Connect

- Settings > Plenty Connect: opened a new screen

![Settings > Plenty Connect > Join Plenty Connect](shots/015-settings-plenty-connect-join-plenty-connect.png)  
Settings > Plenty Connect > Join Plenty Connect

- Settings > Plenty Connect > Join Plenty Connect: opened a new screen

![Settings > Plenty Connect > Join Plenty Connect > Scan the QR code](shots/016-settings-plenty-connect-join-plenty-connect-scan-the-qr-code.png)  
Settings > Plenty Connect > Join Plenty Connect > Scan the QR code

- Settings > Plenty Connect > Join Plenty Connect > Scan the QR code: opened a dialog

- Settings > Plenty Connect > Join Plenty Connect > Paste: changed something on the page

![Settings > Plenty Connect > Join Plenty Connect > Paste (changed)](shots/017-settings-plenty-connect-join-plenty-connect-paste-changed.png)  
Settings > Plenty Connect > Join Plenty Connect > Paste (changed)

- Settings > Plenty Connect > Join Plenty Connect > Join: changed something on the page

![Settings > Plenty Connect > Join Plenty Connect > Join (changed)](shots/018-settings-plenty-connect-join-plenty-connect-join-changed.png)  
Settings > Plenty Connect > Join Plenty Connect > Join (changed)

![Settings > Other ways to sync](shots/019-settings-other-ways-to-sync.png)  
Settings > Other ways to sync

- Settings > Other ways to sync: opened a new screen

![Settings > Other ways to sync > Sync with another device, Off](shots/020-settings-other-ways-to-sync-sync-with-another-device-off.png)  
Settings > Other ways to sync > Sync with another device, Off

- Settings > Other ways to sync > Sync with another device, Off: opened a new screen

![Settings > Other ways to sync > Sync with another device, Off > Pair a device](shots/021-settings-other-ways-to-sync-sync-with-another-device-off-pai.png)  
Settings > Other ways to sync > Sync with another device, Off > Pair a device

- Settings > Other ways to sync > Sync with another device, Off > Pair a device: opened a new screen

![Settings > Your data](shots/022-settings-your-data.png)  
Settings > Your data

- Settings > Your data: opened a new screen

- Settings > Your data > Choose what to export: changed something on the page

![Settings > Your data > Choose what to export (changed)](shots/023-settings-your-data-choose-what-to-export-changed.png)  
Settings > Your data > Choose what to export (changed)

- Settings > Your data > Choose what to import: changed something on the page

![Settings > Your data > Choose what to import (changed)](shots/024-settings-your-data-choose-what-to-import-changed.png)  
Settings > Your data > Choose what to import (changed)

- Settings > Your data > Transfer between devices: opened another app (com.google.android.documentsui)

- Settings > Your data > What's stored: changed something on the page

![Settings > Your data > What's stored (changed)](shots/025-settings-your-data-what-s-stored-changed.png)  
Settings > Your data > What's stored (changed)

![Settings > Backups](shots/026-settings-backups.png)  
Settings > Backups

- Settings > Backups: opened a new screen

- Settings > Backups > Backup folder, Not chosen: opened another app (com.google.android.documentsui)

- Settings > Backups > How often, Off: changed something on the page

![Settings > Backups > How often, Off (changed)](shots/027-settings-backups-how-often-off-changed.png)  
Settings > Backups > How often, Off (changed)

![Settings > Backups > Keep, The newest 7](shots/028-settings-backups-keep-the-newest-7.png)  
Settings > Backups > Keep, The newest 7

- Settings > Backups > Keep, The newest 7: opened a new screen

![Settings > Backups > Keep, The newest 7 > The newest 2](shots/029-settings-backups-keep-the-newest-7-the-newest-2.png)  
Settings > Backups > Keep, The newest 7 > The newest 2

- Settings > Backups > Keep, The newest 7 > The newest 2: opened a new screen


## Scenarios (checked on the server)


- first install, after the Plenty Connect app: {"devices": [], "records": {}}
# The test household

- Declan (admin): the app on the emulator joins as him.
- Sam: shares a calendar (Sam's footy), a note (Holiday ideas) and a list (Camping gear) with Declan, can edit;
  keeps a diary note and a text to himself (Declan must not see them).
- The household: Family calendar (with Dinner at Nan's), School terms (a calendar link, from the server),
  Groceries shopping list, a Wi-Fi note (view only), Aunty May (a family contact), a library card in Wallet.
- Declan's old phone (removed from the server): one of each thing for every app, "From your old phone (…)". They must come back.
- Declan's work phone (still on the server): one of each, "From your other phone (…)". They stay that phone's.
- Recordings (with their audio): from the old phone, a plain one, a WAV meeting with a description, transcript and markers, a FLAC
  song idea and a 41 MB WAV lecture (sent in pieces); one from the work phone; and "Sam's voice memo" shared with Declan, view only.
- Recipes: a meal on the plan with each recipe. Warranty: a warranty. Plants: a home with a plant in it. Files: Declan's settings with two clouds, from the old phone.
- Talk: a contact, a call and a text from each phone (and the same for Contacts, Phone and Messages on their own).

## Server log
```
plenty-connect: not set up yet. Open the web page and use this setup code: TEST-HOUS-EHLD
Plenty Connect 0.34.0 on port 8787, data in /tmp/household-a1QUFZ
```
