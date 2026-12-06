# Household check: org.plentysoftware.music.debug

## Problems

None found.
Screen: normal, 1080x2400


## Plenty Connect app first


![Plenty Connect app: joined](shots/001-plenty-connect-app-joined.png)  
Plenty Connect app: joined

- the Plenty Connect app joined the test household


## light


![light: first open 1](shots/002-light-first-open-1.png)  
light: first open 1

![light: first open 2](shots/003-light-first-open-2.png)  
light: first open 2

![light: first open 3](shots/004-light-first-open-3.png)  
light: first open 3

![light: main screen](shots/005-light-main-screen.png)  
light: main screen

![light: tab Home, tab 1 of 4](shots/006-light-tab-home-tab-1-of-4.png)  
light: tab Home, tab 1 of 4

![light: tab Search, tab 2 of 4](shots/007-light-tab-search-tab-2-of-4.png)  
light: tab Search, tab 2 of 4

![light: tab Library, tab 3 of 4](shots/008-light-tab-library-tab-3-of-4.png)  
light: tab Library, tab 3 of 4

![light: tab Library, tab 3 of 4: Liked songs, Playlist · 0 songs](shots/009-light-tab-library-tab-3-of-4-liked-songs-playlist-0-songs.png)  
light: tab Library, tab 3 of 4: Liked songs, Playlist · 0 songs

- light: tab Library, tab 3 of 4: opened Liked songs, Playlist · 0 songs

![light: tab Library, tab 3 of 4: Liked songs, Playlist · 0 songs > Pin to Home (changed)](shots/010-light-tab-library-tab-3-of-4-liked-songs-playlist-0-songs-pi.png)  
light: tab Library, tab 3 of 4: Liked songs, Playlist · 0 songs > Pin to Home (changed)

![light: tab Discover, tab 4 of 4](shots/011-light-tab-discover-tab-4-of-4.png)  
light: tab Discover, tab 4 of 4

![light: top bar Your listening story](shots/012-light-top-bar-your-listening-story.png)  
light: top bar Your listening story

![light: top bar Listen: find out what's playing](shots/013-light-top-bar-listen-find-out-what-s-playing.png)  
light: top bar Listen: find out what's playing

![light: top bar New releases](shots/014-light-top-bar-new-releases.png)  
light: top bar New releases

![light: settings](shots/015-light-settings.png)  
light: settings

![Settings > Plenty Connect](shots/016-settings-plenty-connect.png)  
Settings > Plenty Connect

- Settings > Plenty Connect: opened a new screen or dialog

![Settings > Plenty Connect > Sync now](shots/017-settings-plenty-connect-sync-now.png)  
Settings > Plenty Connect > Sync now

- Settings > Plenty Connect > Sync now: opened a new screen or dialog


## Scenarios (checked on the server)


- first install, after the Plenty Connect app: {"devices": [["s1:odx287mge0MU8g1KRGD6CUXkmml5MNv1yJbcKGRKpeNhMiKULEPOY6ym6MTipaUHk7JPz9JO", "dev__dB3ZvpW.", "on", null]], "records": {}}

![reinstalled: first open 1](shots/018-reinstalled-first-open-1.png)  
reinstalled: first open 1

![reinstalled: first open 2](shots/019-reinstalled-first-open-2.png)  
reinstalled: first open 2

![reinstalled: first open 3](shots/020-reinstalled-first-open-3.png)  
reinstalled: first open 3

![reinstalled: after Use Plenty Connect](shots/021-reinstalled-after-use-plenty-connect.png)  
reinstalled: after Use Plenty Connect

- uninstalled and installed again: {"devices": [["s1:odx287mge0MU8g1KRGD6CUXkmml5MNv1yJbcKGRKpeNhMiKULEPOY6ym6MTipaUHk7JPz9JO", "dev__dB3ZvpW.", "removed", "dev_0avMGbr3O7Lt"], ["s1:odx287mge0MU8g1KRGD6CUXkmml5MNv1yJbcKGRKpeNhMiKULEPOY6ym6MTipaUHk7JPz9JO", "dev_0avMGbr3.", "on", null]], "records": {}}

![reinstalled: main screen](shots/022-reinstalled-main-screen.png)  
reinstalled: main screen

![Plenty Connect page](shots/023-plenty-connect-page.png)  
Plenty Connect page

![left Plenty Connect](shots/024-left-plenty-connect.png)  
left Plenty Connect

- left and joined again: {"devices": [["s1:odx287mge0MU8g1KRGD6CUXkmml5MNv1yJbcKGRKpeNhMiKULEPOY6ym6MTipaUHk7JPz9JO", "dev__dB3ZvpW.", "removed", "dev_0avMGbr3O7Lt"], ["s1:odx287mge0MU8g1KRGD6CUXkmml5MNv1yJbcKGRKpeNhMiKULEPOY6ym6MTipaUHk7JPz9JO", "dev_0avMGbr3.", "on", null]], "records": {}}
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
Plenty Connect 0.20.0 on port 8787, data in /tmp/household-Z6HxWQ
```
