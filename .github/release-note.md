**What's new in Plenty Music 0.20.0 (beta)**

Every Plenty app moves to 0.20.0 together, and "testing" is now called **beta**.

- **Sign in to your household's Jellyfin with no password.** Settings › Music sources › **Add from Plenty Connect**: pick who you are (if your admin lets you) and you're in. If your server is Emby, or Quick Connect is off in Jellyfin, the form opens filled in and you type your password once. If something's not right (an admin hasn't said who you are yet, or someone else already is that user), it says so in plain words.
- **Carry on elsewhere.** Play on your phone, pause, and Home on your tablet offers **Play here** at the same song and spot. Only your own devices see it.
- **Share with someone.** Any song (its ⋯ menu), album or playlist (the ⋯ at the top): send a link as a QR code their camera reads, or through any app. The link opens it on your music server, and a song or album also gets a search link on the music service you use.
- **Sync with your other phone.** Settings › Plenty Connect › **Other ways to sync**: pair two phones once with a QR code, and your music sources, pins and settings stay the same on both, over your Wi-Fi, end to end encrypted. The music itself never goes (it stays on your servers).
- **Settings are in the same order as every Plenty app.** Plenty Connect first, then Your data and Backups, Plenty Music's own settings, Notifications, **Permissions** (each one, what it's for, and whether it's allowed), Make it yours (the widgets are here now), Accessibility, Language and region, Format, Privacy and security, then Help, **Send feedback** (email or GitHub) and About.
- **Your settings reach a new phone.** Move to a new phone, a settings file and phone sync now bring every Plenty Music setting, not only the ones you'd changed. Keys and passwords never go in a settings file.
- **Safer.** Plain http is now only used for addresses at home: away from home, use your server's https address, so your sign-in can't be read on the way. Song finder keys are typed hidden and never shown again. Files another app hands to Import a playlist can't reach Plenty Music's own files.
- **Easier to read and tap.** Quieter grey words are darker, buttons and chips are bigger to tap, screen readers say which chip is selected, and the hints in the add-a-source form are easier to read. Next and Done on the keyboard move through the form.
- **Fixes:** "Save where you found a song" is gone (it never did anything); Carry on sends what's playing at most every 15 seconds and once when you pause.

**Update your Plenty Connect server to 0.20.0** for Add from Plenty Connect and Carry on. With an older server, Plenty Music quietly does without them: Add from Plenty Connect offers Add a source, and Carry on shows nothing.

**Your data:**
- Your sources, downloads, pins, plays, finds and settings stay as they are.
- If one of your sources uses a plain http address that isn't on your home network, it stops playing until you change it to https (Settings › Music sources, tap it › Change).
- Nothing is deleted from the phone or the server.

This is a beta version.
