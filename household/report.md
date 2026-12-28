# Household check: org.plentysoftware.music.debug

## Problems

- The Plenty Connect app didn't join the test household
- Leave and join again: the app got a new device instead of its own back (its things aren't its own any more)
- screenshots allowed in org.plentysoftware.music.debug before its first start (run-as)

Screen: normal, 1080x2400, text 1x (set up by the workflow)


## Plenty Connect app first


- screenshots allowed in org.plentysoftware.connect.debug before its first start (run-as)

![Plenty Connect app: didn't join](shots/001-plenty-connect-app-didn-t-join.png)  
Plenty Connect app: didn't join


## light


![light: first open 1](shots/002-light-first-open-1.png)  
light: first open 1

![light: after Use Plenty Connect](shots/003-light-after-use-plenty-connect.png)  
light: after Use Plenty Connect

![light: first open 2](shots/004-light-first-open-2.png)  
light: first open 2

![light: main screen](shots/005-light-main-screen.png)  
light: main screen

![light: tab Home](shots/006-light-tab-home.png)  
light: tab Home

![light: tab Search](shots/007-light-tab-search.png)  
light: tab Search

![light: tab Library](shots/008-light-tab-library.png)  
light: tab Library

![light: tab Library: Liked songs](shots/009-light-tab-library-liked-songs.png)  
light: tab Library: Liked songs

- light: tab Library: opened Liked songs

![light: tab Library: Liked songs > More (changed)](shots/010-light-tab-library-liked-songs-more-changed.png)  
light: tab Library: Liked songs > More (changed)

![light: tab Discover](shots/011-light-tab-discover.png)  
light: tab Discover

![light: top bar Listen](shots/012-light-top-bar-listen.png)  
light: top bar Listen

![light: top bar Your listening story](shots/013-light-top-bar-your-listening-story.png)  
light: top bar Your listening story

![light: top bar New releases](shots/014-light-top-bar-new-releases.png)  
light: top bar New releases

![light: settings](shots/015-light-settings.png)  
light: settings

![Settings > Plenty Connect](shots/016-settings-plenty-connect.png)  
Settings > Plenty Connect

- Settings > Plenty Connect: opened a new screen

- Settings > Plenty Connect > Sync now: changed something on the page

![Settings > Plenty Connect > Sync now (changed)](shots/017-settings-plenty-connect-sync-now-changed.png)  
Settings > Plenty Connect > Sync now (changed)

![Settings > Plenty Connect > Sync in the background, Every 15 minutes](shots/018-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes

- Settings > Plenty Connect > Sync in the background, Every 15 minutes: opened a new screen

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Every 15 minutes: changed something on the page

![Settings > Plenty Connect > Sync in the background, Every 15 minutes > Every 15 minutes (changed)](shots/019-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes > Every 15 minutes (changed)

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Every 30 minutes: changed something on the page

![Settings > Plenty Connect > Sync in the background, Every 15 minutes > Every 30 minutes (changed)](shots/020-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes > Every 30 minutes (changed)

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Sync now, Synced: changed something on the page

![Settings > Plenty Connect > Sync in the background, Every 15 minutes > Sync now, Synced (changed)](shots/021-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes > Sync now, Synced (changed)

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Encrypted link, On: changed something on the page

![Settings > Plenty Connect > Sync in the background, Every 15 minutes > Encrypted link, On (changed)](shots/022-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes > Encrypted link, On (changed)

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Songs you found with Listen, and music requests: changed something on the page

![Settings > Plenty Connect > Sync in the background, Every 15 minutes > Songs you found with Listen, and music requests (changed)](shots/023-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes > Songs you found with Listen, and music requests (changed)

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > What's playing, so another device of yours can carry on: changed something on the page

![Settings > Plenty Connect > Sync in the background, Every 15 minutes > What's playing, so another device of yours can carry on (changed)](shots/024-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes > What's playing, so another device of yours can carry on (changed)


## Scenarios (checked on the server)


- first install, after the Plenty Connect app: {"devices": [["s1:xQl52BQBFaBXqkgoWsFtpOnRRzQDU_afP3VOBPcmv5SGtYGLrZ9oqeaL-j7tqXN7tsVNi_v9", "dev_ZcIt42GK.", "on", null]], "records": {}}

- screenshots allowed in org.plentysoftware.music.debug before its first start (run-as)

![reinstalled: first open 1](shots/025-reinstalled-first-open-1.png)  
reinstalled: first open 1

![reinstalled: after Use Plenty Connect](shots/026-reinstalled-after-use-plenty-connect.png)  
reinstalled: after Use Plenty Connect

![reinstalled: first open 2](shots/027-reinstalled-first-open-2.png)  
reinstalled: first open 2

- uninstalled and installed again: {"devices": [["s1:xQl52BQBFaBXqkgoWsFtpOnRRzQDU_afP3VOBPcmv5SGtYGLrZ9oqeaL-j7tqXN7tsVNi_v9", "dev_ZcIt42GK.", "removed", "dev_1GImQn1usZJu"], ["s1:xQl52BQBFaBXqkgoWsFtpOnRRzQDU_afP3VOBPcmv5SGtYGLrZ9oqeaL-j7tqXN7tsVNi_v9", "dev_1GImQn1u.", "on", null]], "records": {}}

![reinstalled: main screen](shots/028-reinstalled-main-screen.png)  
reinstalled: main screen

![Plenty Connect page](shots/029-plenty-connect-page.png)  
Plenty Connect page

![left Plenty Connect](shots/030-left-plenty-connect.png)  
left Plenty Connect

![join screen](shots/031-join-screen.png)  
join screen

- left and joined again: {"devices": [["s1:xQl52BQBFaBXqkgoWsFtpOnRRzQDU_afP3VOBPcmv5SGtYGLrZ9oqeaL-j7tqXN7tsVNi_v9", "dev_ZcIt42GK.", "removed", "dev_1GImQn1usZJu"], ["s1:xQl52BQBFaBXqkgoWsFtpOnRRzQDU_afP3VOBPcmv5SGtYGLrZ9oqeaL-j7tqXN7tsVNi_v9", "dev_1GImQn1u.", "on", null], ["s1:xQl52BQBFaBXqkgoWsFtpOnRRzQDU_afP3VOBPcmv5SGtYGLrZ9oqeaL-j7tqXN7tsVNi_v9", "dev__7rymb56.", "on", null]], "records": {}}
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
Plenty Connect 0.35.5 on port 8787, data in /data
```
