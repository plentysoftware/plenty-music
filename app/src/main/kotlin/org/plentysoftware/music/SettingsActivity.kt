package org.plentysoftware.music

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.widget.SeekBar
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.connect.MusicConnect
import org.plentysoftware.music.listen.Links
import org.plentysoftware.music.listen.ListenHistory
import org.plentysoftware.music.player.Eq
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.music.sources.Source
import org.plentysoftware.settings.ConnectPage
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.showPlenty
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/** Plenty Music's settings: music first, then the pages every Plenty app has. */
@UnstableApi
class SettingsActivity : MusicBase() {
    private lateinit var screen: PlentySettingsScreen
    private val prefs by lazy { MusicPrefs(this) }
    private val lib by lazy { Library.get(this) }
    private val changed: () -> Unit = { runOnUiThread { if (!isDestroyed && ::screen.isInitialized) screen.draw() } }

    // What the household's Plenty Connect server offers, fetched away from the main thread (Requests and Speakers)
    @Volatile private var joined = false
    @Volatile private var server: MusicConnect.Config? = null
    @Volatile private var mine: List<MusicConnect.MyRequest> = emptyList()
    @Volatile private var serverChecked = false

    private fun loadServer(fresh: Boolean = false) {
        ensureBackgroundThread {
            val j = MusicConnect.joined(this)
            val c = if (j) MusicConnect.config(this, fresh) else null
            val m = if (j && c != null) MusicConnect.myRequests(this) else emptyList()
            joined = j; server = c; mine = m; serverChecked = true
            changed()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row -> if (SharedPages.changesLook(row, this)) { Widgets.refreshAll(this); recreate() } }
        screen.onCreate()
        lib.onChange(changed)
        loadServer()
    }

    override fun onDestroy() {
        lib.removeListener(changed)
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        screen.onResume()
    }

    private fun page(id: String): SettingsPage? = when (id) {
        PlentySettingsScreen.MAIN -> main()
        SOURCES -> sources()
        SOUND -> sound()
        DOWNLOADS -> downloads()
        LISTEN -> listen()
        REQUESTS -> requests()
        SPEAKERS -> speakers()
        CAR -> car()
        ABOUT -> about()
        HOME -> home()
        PRIVACY_MUSIC -> privacyMusic()
        ConnectPage.ID -> ConnectPage.page(
            activity = this,
            kinds = listOf(
                "finds" to "Songs you found with Listen, and music requests",
                "nowplaying" to "What's playing, so another phone or tablet of yours can carry on",
                "settings" to "Your music sources, pins and Plenty Music settings (in this phone's backups on the server)",
            ),
            syncNow = { toast(org.fossify.commons.R.string.plenty_connect_syncing); org.plentysoftware.connect.ConnectSync.soon(this, 1); loadServer(fresh = true) },
            redraw = { screen.draw() },
        )
        else -> SharedPages.shared(this, id) { screen.draw() }
    }

    private fun main(): SettingsPage {
        SharedPages.issuesUrl = "$REPO/issues"
        return SharedPages.main(
            context = this,
            icon = R.drawable.mu_ic_listen,
            description = "Your music from your servers and this phone, in one place.",
            appSections = listOf(
                SettingsSection("Music", listOf(
                    SettingsRow.Page("Music sources", R.drawable.mu_ic_server, SOURCES, summary = { "${lib.accounts.count { it.enabled }} on" }),
                    SettingsRow.Page("Home and Library", R.drawable.mu_ic_home_layout, HOME, summary = { HomeLayout.TABS.firstOrNull { it.first == with(HomeLayout) { this@SettingsActivity.startTab } }?.let { "Opens on ${it.second}" } }),
                    SettingsRow.Page("Sound", R.drawable.mu_ic_eq, SOUND, summary = { "${prefs.eqPreset(MusicPlayer.output)} on ${MusicPlayer.output}" }),
                    SettingsRow.Page("Streaming and downloads", R.drawable.mu_ic_download, DOWNLOADS, summary = { if (prefs.offline) "Offline mode on" else if (prefs.smartOn) "Smart downloads on" else null }),
                    SettingsRow.Page("Listen", R.drawable.mu_ic_listen, LISTEN, summary = { when (prefs.recognizer) { "audd" -> "AudD"; "acrcloud" -> "ACRCloud"; else -> "Shazam" } }),
                    SettingsRow.Page("Requests", R.drawable.mu_ic_request, REQUESTS),
                    SettingsRow.Page("Speakers and Music Assistant", R.drawable.mu_ic_speaker, SPEAKERS),
                    SettingsRow.Page("In the car", R.drawable.mu_ic_car, CAR, summary = { if (prefs.carAuto) "Car mode opens by itself" else null }),
                )),
            ),
            privacyRows = listOf(SettingsRow.Page("What Plenty Music sends", R.drawable.mu_ic_info, PRIVACY_MUSIC)),
            // nothing in Plenty Music goes to a recycle bin (sources, downloads and finds are asked about first)
            bin = false,
            helpUrl = "$REPO/blob/main/docs/help.md",
            aboutPage = ABOUT,
        )
    }

    // ---------------------------------------------------------------- sources

    private fun sources(): SettingsPage {
        val rows = mutableListOf<SettingsRow>()
        lib.accounts.forEach { a ->
            val status = lib.status(a.id)
            val problem = prefs.problem(a.id)
            val snap = lib.snapshotOf(a.id)
            val skipped = prefs.skipped(a.id)
            val skippedText = if (skipped.isEmpty()) "" else " ${fmtCount(skipped.values.sum(), "file")} (${skipped.keys.joinToString(", ") { it.uppercase() }}) can't play on a phone by themselves: play them from Jellyfin, Emby or Navidrome, which convert them."
            rows += SettingsRow.Action(a.name, Source.kindName(a.kind) + (if (a.kind == "local") ": songs Android's media library knows about." else ": ${a.url}") + skippedText, value = {
                when {
                    !a.enabled -> "Off"
                    status != null -> status
                    problem != null -> "Problem: $problem"
                    skipped.isNotEmpty() -> "${fmtCount(snap.tracks.size, "song")} · ${skipped.values.sum()} skipped"
                    else -> "${fmtCount(snap.tracks.size, "song")}"
                }
            }, icon = if (a.kind == "local") R.drawable.mu_ic_phone else if (a.kind == "webdav" || a.kind == "smb") R.drawable.mu_ic_folder else R.drawable.mu_ic_server) { sourceMenu(a) }
        }
        return SettingsPage(SOURCES, "Music sources", R.drawable.mu_ic_server, "Where your music comes from. Everything shows up together in one library.", listOf(
            SettingsSection(null, rows + listOfNotNull(
                SettingsRow.Action("Add from Plenty Connect", "Your household's Jellyfin, set up once on the server: pick who you are and you're signed in, no password needed.", icon = R.drawable.mu_ic_cloud, visible = { joined }) { LinkedAccounts.start(this) { screen.draw() } },
                SettingsRow.Action("Add a source", "Jellyfin, Emby, Navidrome (or any Subsonic server), a WebDAV or SMB folder.", icon = R.drawable.mu_ic_plus) { open(SourceActivity::class.java) },
            )),
            SettingsSection("Library", listOf(
                SettingsRow.Toggle("Merge duplicates", "When the same song is in two sources, show it once, from the source higher in this list.", get = { prefs.mergeDuplicates }, set = { prefs.mergeDuplicates = it; lib.refresh() }),
                SettingsRow.Action("Refresh every source now", value = { if (lib.isRefreshing) "Refreshing…" else null }) { lib.refresh { p -> runOnUiThread { toast(p ?: "Up to date") } } },
            )),
            SettingsSection("File types", listOf(SettingsRow.Note(Formats.SUMMARY))),
        ))
    }

    private fun sourceMenu(a: Account) {
        val choices = mutableListOf<org.plentysoftware.ui.PlentyChoice>()
        if (a.kind != "local") choices += org.plentysoftware.ui.PlentyChoice("Change") { open(SourceActivity::class.java) { putExtra("id", a.id) } }
        choices += org.plentysoftware.ui.PlentyChoice("Refresh now") { lib.refresh(a.id) { p -> runOnUiThread { toast(p ?: "${a.name} is up to date") } } }
        choices += org.plentysoftware.ui.PlentyChoice(if (a.enabled) "Turn off" else "Turn on") { lib.addOrUpdate(a.copy(enabled = !a.enabled)); if (!a.enabled) lib.refresh(a.id) }
        choices += org.plentysoftware.ui.PlentyChoice("Move up (preferred for duplicates)") { lib.move(a.id, true) }
        choices += org.plentysoftware.ui.PlentyChoice("Move down") { lib.move(a.id, false) }
        if (a.kind != "local") choices += org.plentysoftware.ui.PlentyChoice("Remove", "Its songs leave your library here (nothing changes on the server)", danger = true) {
            PlentyDialogs.show(this, "Remove ${a.name}?", "Its songs and downloads leave this phone. Nothing changes on the server.", "Remove", { lib.remove(a.id) }, "Keep")
        }
        PlentyDialogs.choose(this, a.name, Source.kindName(a.kind), choices)
    }

    // ---------------------------------------------------------------- sound

    private fun presetOptions() = Eq.PRESETS.keys.map { it to it }

    private fun sound(): SettingsPage {
        val out = MusicPlayer.output
        val outputs = (prefs.knownOutputs + out + "This phone").toList()
        return SettingsPage(SOUND, "Sound", R.drawable.mu_ic_eq, "Each output remembers its own sound. Now playing on: $out.", listOf(
            SettingsSection("Equaliser", listOf(
                SettingsRow.Toggle("Equaliser", "A 10-band equaliser inside Plenty Music, so it sounds the same on every phone.", get = { prefs.eqOn }, set = { prefs.eqOn = it; MusicPlayer.applyEq() }),
            ) + outputs.distinct().map { o ->
                SettingsRow.Choice(o, "The sound for $o. Custom uses the sliders below.", options = { presetOptions() }, get = { prefs.eqPreset(o) }, set = { prefs.setEqPreset(o, it); MusicPlayer.applyEq() })
            } + SettingsRow.Custom("Custom ($out)") { a -> eqSliders(a, out) }),
            SettingsSection("Playback", listOf(
                SettingsRow.Toggle("Gapless playback", "No gap between songs that run into each other (live albums, mixes). Always on: Plenty Music plays every song back to back.", get = { true }, set = { toast("Gapless is always on") }),
                SettingsRow.Choice("Volume levelling", "Evens out loudness using the levels your server worked out (ReplayGain or Jellyfin's normalisation).", options = { listOf("album" to "By album", "track" to "By song", "off" to "Off") }, get = { prefs.levelling }, set = { prefs.levelling = it }),
                SettingsRow.Toggle("Keep the screen on with lyrics", get = { prefs.keepScreenOnLyrics }, set = { prefs.keepScreenOnLyrics = it }),
            )),
        ))
    }

    private fun eqSliders(a: Activity, output: String): android.view.View {
        val box = vbox().apply { setPadding(dp(12), dp(8), dp(12), dp(12)) }
        val gains = prefs.eqCustom(output)
        Eq.LABELS.forEachIndexed { i, label ->
            val row = hbox()
            row.addView(text(label + " Hz", 0.82f, muted).apply { minWidth = dp(64) })
            val value = text(fmtDb(gains[i]), 0.82f, muted).apply { minWidth = dp(48); gravity = Gravity.END }
            row.addView(SeekBar(a).apply {
                max = 24; progress = (gains[i] + 12).toInt(); contentDescription = "$label hertz"
                val tint = android.content.res.ColorStateList.valueOf(org.plentysoftware.theme.PlentyTheme.accentColor(this@SettingsActivity))
                thumbTintList = tint; progressTintList = tint
                setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                    override fun onProgressChanged(sb: SeekBar, p: Int, fromUser: Boolean) {
                        if (!fromUser) return
                        gains[i] = (p - 12).toFloat(); value.text = fmtDb(gains[i])
                        prefs.setEqCustom(output, gains); prefs.setEqPreset(output, "Custom"); MusicPlayer.applyEq()
                    }
                    override fun onStartTrackingTouch(sb: SeekBar) {}
                    override fun onStopTrackingTouch(sb: SeekBar) { screen.draw() }
                })
            }, weight())
            row.addView(value)
            box.addView(row, matchW())
        }
        return box
    }

    private fun fmtDb(v: Float) = (if (v > 0) "+" else "") + v.toInt() + " dB"

    // ---------------------------------------------------------------- streaming and downloads

    private fun qualityOptions(original: String) = listOf("original" to original, "320" to "320 kbps", "192" to "192 kbps", "128" to "128 kbps", "96" to "96 kbps")

    private fun downloads(): SettingsPage {
        val dl = Downloads.get(this)
        return SettingsPage(DOWNLOADS, "Streaming and downloads", R.drawable.mu_ic_download, "How much data songs use, and which songs stay on this phone.", listOf(
            SettingsSection(null, listOf(
                SettingsRow.Toggle("Offline mode", "Shows and plays only downloaded music and songs on this phone, and nothing is fetched from your servers. Handy on a plane, out bush or to save data. Also in Library, next to Sort.",
                    get = { prefs.offline }, set = { lib.setOffline(it); if (!it) lib.refreshIfOld() }),
            )),
            SettingsSection("Streaming", listOf(
                SettingsRow.Choice("On Wi-Fi", "Original sends the file as it is. A lower number asks the server to convert it as it plays.", options = { qualityOptions("Original") }, get = { prefs.wifiQuality }, set = { prefs.wifiQuality = it }),
                SettingsRow.Choice("On mobile data", options = { qualityOptions("Original") }, get = { prefs.mobileQuality }, set = { prefs.mobileQuality = it }),
                SettingsRow.Choice("Downloads", "Smaller saves space; original keeps every detail.", options = { qualityOptions("Original") }, get = { prefs.downloadQuality }, set = { prefs.downloadQuality = it }),
                SettingsRow.Toggle("Download only on Wi-Fi", get = { prefs.downloadsWifiOnly }, set = { prefs.downloadsWifiOnly = it }),
            )),
            SettingsSection("Smart downloads", listOf(
                SettingsRow.Toggle("Smart downloads", "Keeps the music you play most on this phone automatically, never going over your limit. Songs you download yourself are never removed.", get = { prefs.smartOn }, set = { prefs.smartOn = it; dl.scheduleSmart(); ensureBackgroundThread { dl.runSmart() } }),
                SettingsRow.Choice("Limit", options = { listOf("25" to "25 songs", "50" to "50 songs", "100" to "100 songs", "250" to "250 songs", "1g" to "1 GB", "2g" to "2 GB", "5g" to "5 GB", "10g" to "10 GB") }, get = { prefs.smartLimit }, set = { prefs.smartLimit = it; ensureBackgroundThread { dl.runSmart() } }, visible = { prefs.smartOn }),
                SettingsRow.Toggle("Liked songs", "Newest first", get = { prefs.smartLiked }, set = { prefs.smartLiked = it; ensureBackgroundThread { dl.runSmart() } }, visible = { prefs.smartOn }),
                SettingsRow.Toggle("Most played", "Your top songs from the last 30 days", get = { prefs.smartMost }, set = { prefs.smartMost = it; ensureBackgroundThread { dl.runSmart() } }, visible = { prefs.smartOn }),
                SettingsRow.Toggle("New in your library", "Added in the last 2 weeks", get = { prefs.smartNew }, set = { prefs.smartNew = it; ensureBackgroundThread { dl.runSmart() } }, visible = { prefs.smartOn }),
                SettingsRow.Action("Chosen playlists", value = { prefs.smartPlaylists.size.takeIf { it > 0 }?.let { "$it chosen" } ?: "None" }, visible = { prefs.smartOn }) { pickPlaylists() },
                SettingsRow.Toggle("Only on Wi-Fi", get = { prefs.smartWifiOnly }, set = { prefs.smartWifiOnly = it }, visible = { prefs.smartOn }),
                SettingsRow.Toggle("Only while charging", get = { prefs.smartChargingOnly }, set = { prefs.smartChargingOnly = it }, visible = { prefs.smartOn }),
            )),
            SettingsSection("On this phone", listOf(
                SettingsRow.Action("Space used", value = { android.text.format.Formatter.formatShortFileSize(this, dl.usedBytes()) + " · " + fmtCount(dl.all().size, "song") }) {},
                SettingsRow.Action("Remove every download", danger = true) {
                    PlentyDialogs.show(this, "Remove every download?", "The songs stay in your library; they just need a connection to play.", "Remove", { dl.removeAll(); screen.draw() }, "Keep")
                },
            )),
        ))
    }

    private fun pickPlaylists() {
        val pls = lib.merged().playlists
        if (pls.isEmpty()) { toast("No playlists yet"); return }
        val chosen = prefs.smartPlaylists.toMutableSet()
        val names = pls.map { it.name }.toTypedArray()
        val checked = pls.map { it.key in chosen }.toBooleanArray()
        androidx.appcompat.app.AlertDialog.Builder(this).setTitle("Keep these playlists")
            .setMultiChoiceItems(names, checked) { _, i, on -> if (on) chosen += pls[i].key else chosen -= pls[i].key }
            .setPositiveButton("Save") { _, _ -> prefs.smartPlaylists = chosen; ensureBackgroundThread { Downloads.get(this).runSmart() }; screen.draw() }
            .setNegativeButton("Cancel", null)
            .showPlenty(this)
    }

    // ---------------------------------------------------------------- Listen

    private fun listen(): SettingsPage {
        val linkRows = Links.SERVICES.map { s ->
            SettingsRow.Toggle(s.name, get = { s.id in prefs.linkServices }, set = { on -> prefs.linkServices = if (on) prefs.linkServices + s.id else prefs.linkServices - s.id })
        }
        return SettingsPage(LISTEN, "Listen", R.drawable.mu_ic_listen, "Name a song playing near you. If it isn't in your library, get links only to the services you use.", listOf(
            SettingsSection("Show links to", linkRows),
            SettingsSection("Recognition", listOf(
                SettingsRow.Choice("Song finder", "Shazam needs no account. AudD and ACRCloud need your own key from their websites; ACRCloud can also find a song you hum, if your project has humming turned on.",
                    options = { listOf("shazam" to "Shazam", "audd" to "AudD", "acrcloud" to "ACRCloud") }, get = { prefs.recognizer }, set = { prefs.recognizer = it }),
                SettingsRow.Action("AudD token", value = { if (prefs.auddToken.isEmpty()) "Not set" else "Set" }, visible = { prefs.recognizer == "audd" }) { PlentyDialogs.ask(this, "AudD token", "From dashboard.audd.io", prefs.auddToken) { prefs.auddToken = it; screen.draw() } },
                SettingsRow.Action("ACRCloud host", value = { prefs.acrHost.ifEmpty { "Not set" } }, visible = { prefs.recognizer == "acrcloud" }) { PlentyDialogs.ask(this, "ACRCloud host", "identify-ap-southeast-1.acrcloud.com", prefs.acrHost) { prefs.acrHost = it; screen.draw() } },
                SettingsRow.Action("ACRCloud access key", value = { if (prefs.acrKey.isEmpty()) "Not set" else "Set" }, visible = { prefs.recognizer == "acrcloud" }) { PlentyDialogs.ask(this, "Access key", "Access key", prefs.acrKey) { prefs.acrKey = it; screen.draw() } },
                SettingsRow.Action("ACRCloud access secret", value = { if (prefs.acrSecret.isEmpty()) "Not set" else "Set" }, visible = { prefs.recognizer == "acrcloud" }) { PlentyDialogs.ask(this, "Access secret", "Access secret", "", password = true) { prefs.acrSecret = it; screen.draw() } },
                SettingsRow.Action("Odesli key", "Odesli (song.link) finds the same song on every service. Plenty Connect does this for the household; without it, add your own key (email developers@song.link), or plain search links are used.", value = { if (prefs.odesliKey.isEmpty()) "Not set" else "Set" }) {
                    PlentyDialogs.ask(this, "Odesli key", "Key", prefs.odesliKey) { prefs.odesliKey = it; screen.draw() }
                },
            )),
            SettingsSection("Finds", listOf(
                SettingsRow.Toggle("Keep a list of finds", get = { prefs.listenHistory }, set = { prefs.listenHistory = it }),
                SettingsRow.Toggle("Save with no internet", "Keeps the sound and identifies it once you're back online.", get = { prefs.listenOfflineQueue }, set = { prefs.listenOfflineQueue = it }),
                SettingsRow.Action("Clear the list of finds", danger = true) { PlentyDialogs.show(this, "Clear your finds?", "The list of songs you found is deleted from this phone, and from Plenty Connect if you've joined.", "Clear", { ListenHistory.get(this).clear(); org.plentysoftware.connect.ConnectSync.soon(this) }, "Keep") },
                SettingsRow.Note("Add a Listen button to your quick settings: swipe down, tap the pencil, and drag Listen in."),
            )),
        ))
    }

    // ---------------------------------------------------------------- requests and speakers

    private fun requests(): SettingsPage {
        val c = server
        val rows = mutableListOf<SettingsRow>()
        rows += SettingsRow.Note(when {
            !serverChecked -> "Checking your Plenty Connect server…"
            !joined -> "Requests go through your household's Plenty Connect server, which asks Lidarr for you (Lidarr's key stays on the server). Join one in Plenty Connect."
            c == null -> "Your Plenty Connect server couldn't be reached."
            !c.requests -> c.why ?: "Your Plenty Connect server doesn't have Lidarr connected yet. An admin adds it on the server's Music tab."
            else -> "Lidarr is ready." + (if (c.approval) " An admin approves requests first." else "") + (if (c.wholeArtist) "" else " Whole-artist requests are off.")
        })
        rows += SettingsRow.Toggle("Offer requests", "Show Request for songs and albums that aren't in your library.", get = { prefs.offerRequests }, set = { prefs.offerRequests = it })
        val list = mine.take(30).map { r -> SettingsRow.Action("${r.title} · ${r.artist}", value = { r.status }) {} }
        return SettingsPage(REQUESTS, "Requests", R.drawable.mu_ic_request, "Ask for music that isn't in your library yet.", listOf(
            SettingsSection(null, rows),
            SettingsSection(if (list.isEmpty()) null else "Your requests", list),
        ))
    }

    private fun speakers(): SettingsPage {
        val fromServer = server?.maUrl
        val usingServer = prefs.maFromConnect && fromServer != null
        val status = when {
            usingServer -> "Using your household's, from Plenty Connect"
            prefs.maUrl.isNotBlank() -> "Using the one set on this phone"
            !serverChecked -> "Checking…"
            else -> "Not set up"
        }
        return SettingsPage(SPEAKERS, "Speakers and Music Assistant", R.drawable.mu_ic_speaker, "Play on Music Assistant speakers (and through it Chromecast, AirPlay and Sonos), or DLNA speakers on your Wi-Fi.", listOf(
            SettingsSection(null, listOf(
                SettingsRow.Action("Play on a speaker", icon = R.drawable.mu_ic_speaker) { open(PlayOnActivity::class.java) },
                SettingsRow.Note("Music Assistant: $status."),
            )),
            SettingsSection("Music Assistant from Plenty Connect (recommended)", listOf(
                SettingsRow.Toggle("Use your household's", "An admin sets Music Assistant up once on the Plenty Connect server (its Music tab) and everyone in the household can use it. Nothing to type here.",
                    get = { prefs.maFromConnect }, set = { prefs.maFromConnect = it; MusicConnect.forget(); loadServer(fresh = true) },
                    summary = { fromServer ?: if (!serverChecked) "Checking…" else if (!joined) "This phone isn't on a Plenty Connect server" else "Not set up on your server yet" }),
            )),
            SettingsSection("Music Assistant on this phone only", listOf(
                SettingsRow.Note(if (usingServer) "Not needed: your household's is in use." else "For when there's no Plenty Connect server, or it doesn't have Music Assistant."),
                SettingsRow.Action("Address", "Your Music Assistant's address, like http://192.168.1.10:8095", value = { prefs.maUrl.ifEmpty { "Not set" } }, visible = { !usingServer }) {
                    PlentyDialogs.ask(this, "Music Assistant address", "http://192.168.1.10:8095", prefs.maUrl) { v ->
                        val u = v.trim().trimEnd('/')
                        prefs.maUrl = if (u.isNotEmpty() && !u.startsWith("http")) "http://$u" else u
                        screen.draw()
                    }
                },
                SettingsRow.Action("Token", "Make one in Music Assistant: Settings › Users › Create token. It's locked on this phone.", value = { if (prefs.maToken.isEmpty()) "Not set" else "Set" }, visible = { !usingServer }) {
                    PlentyDialogs.ask(this, "Music Assistant token", "Token", "", password = true) { prefs.maToken = it.trim(); screen.draw() }
                },
                SettingsRow.Action("Forget this phone's Music Assistant", danger = true, visible = { !usingServer && prefs.maUrl.isNotBlank() }) { prefs.maUrl = ""; prefs.maToken = ""; screen.draw() },
            )),
            SettingsSection(null, listOf(SettingsRow.Note("Speakers play Jellyfin and Navidrome songs straight from your server, so the song's web address includes a sign-in key for that song. Only play on speakers you trust."))),
        ))
    }

    private fun car(): SettingsPage {
        val known = prefs.knownOutputs.filter { it != "This phone" && it != "Headphones" && it != "USB audio" }
        return SettingsPage(CAR, "In the car", R.drawable.mu_ic_car, "Android Auto, and big buttons for driving.", listOf(
            SettingsSection("Android Auto", listOf(
                SettingsRow.Note("Plenty Music shows up in Android Auto by itself: Home (pins, Liked songs, Recently played), Playlists, Albums, Artists and Downloads, plus \"Hey Google, play … on Plenty Music\". If it doesn't appear, open Android Auto's settings on the phone and turn on Plenty Music under Customise launcher."),
            )),
            SettingsSection("Car mode", listOf(
                SettingsRow.Toggle("Open by itself in the car", "When your car's Bluetooth connects and Plenty Music is open. Most cars say they're a car; tick yours below if it doesn't.", get = { prefs.carAuto }, set = { prefs.carAuto = it }),
                SettingsRow.Action("Open car mode now", icon = R.drawable.mu_ic_car) { open(CarModeActivity::class.java) },
            )),
            SettingsSection(if (known.isEmpty()) null else "These are cars", known.map { name ->
                SettingsRow.Toggle(name, get = { name in prefs.carDevices }, set = { on -> prefs.carDevices = if (on) prefs.carDevices + name else prefs.carDevices - name })
            } + SettingsRow.Note("Bluetooth speakers you've played on show up here.")),
        ))
    }

    private fun about() = SettingsPage(
        ABOUT, "About Plenty Music", org.fossify.commons.R.drawable.plenty_ic_about, "Free and open source. Your music stays on your servers and your phone.", listOf(
            SettingsSection(null, listOf(
                SettingsRow.Action("Version", value = { BuildConfig.VERSION_NAME + if (BuildConfig.VERSION_NAME.startsWith("0.")) " (testing)" else "" }) {},
                SettingsRow.Action("What's new", value = { "Release notes" }) { open(it, "$REPO/releases") },
                SettingsRow.Action("Made by", value = { "Plenty Software" }) { open(it, "https://apps.plentysoftware.org") },
                SettingsRow.Action("Support", value = { "support@plentysoftware.org" }) { a ->
                    try { a.startActivity(Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:support@plentysoftware.org")).putExtra(Intent.EXTRA_SUBJECT, "Plenty Music ${BuildConfig.VERSION_NAME}")) } catch (_: Exception) {}
                },
                SettingsRow.Action("Licence", value = { "GPL-3.0" }) { open(it, "$REPO/blob/main/LICENSE") },
                SettingsRow.Action("Source code", value = { REPO.removePrefix("https://") }) { open(it, REPO) },
                SettingsRow.Action("Your listening story", icon = R.drawable.mu_ic_stats) { open(StatsActivity::class.java) },
            )),
            SettingsSection("Thanks to", listOf(
                SettingsRow.Note("Finamp (MPL-2.0): the inspiration and much of how a Jellyfin music player should behave."),
                SettingsRow.Note("Audile (GPL-3.0, Aleksey Saenko) and SongRec (GPL-3.0): how Listen makes the Shazam fingerprint."),
                SettingsRow.Note("Jellyfin's Media3 FFmpeg decoder (GPL-3.0) and FFmpeg: ALAC, AC-3, DTS and TrueHD on every phone."),
                SettingsRow.Note("Fossify Commons (GPL-3.0), AndroidX Media3 (Apache-2.0), smbj (Apache-2.0), OkHttp (Apache-2.0), ZXing (Apache-2.0), Glide, MusicBrainz, Cover Art Archive, LRCLIB and Odesli."),
            )),
            SettingsSection(null, listOf(SettingsRow.Note("Plenty Music collects nothing. Your sign-ins stay on this phone (and in your own Plenty Connect server's backups, if you've joined one); songs come straight from your own servers. See Settings › Privacy and security › What Plenty Music sends."))),
        )
    )

    // ---------------------------------------------------------------- Home and Library

    private fun home(): SettingsPage {
        val sections = HomeLayout.sections(this)
        val pins = Pins.all(this)
        return SettingsPage(HOME, "Home and Library", R.drawable.mu_ic_home_layout, "Choose what Home shows, in what order, and which tab Plenty Music opens on.", listOf(
            SettingsSection(null, listOf(
                SettingsRow.Choice("Opens on", "The tab you see when you open Plenty Music.", options = { HomeLayout.TABS }, get = { with(HomeLayout) { this@SettingsActivity.startTab } }, set = { v -> with(HomeLayout) { this@SettingsActivity.startTab = v } }),
            )),
            SettingsSection("Home shows", sections.mapIndexed { i, (sec, on) ->
                SettingsRow.Custom(sec.name) { a -> orderRow(a, sec.name, sec.about, on, i > 0, i < sections.size - 1,
                    onToggle = { v -> HomeLayout.set(this, sec.id, v); screen.draw() },
                    onMove = { up -> HomeLayout.move(this, sec.id, up); screen.draw() }) }
            }),
            SettingsSection("Pinned", if (pins.isEmpty()) listOf(SettingsRow.Note("Nothing pinned yet. Open an album, artist or playlist and tap the pin at the top. Pins show on Home, at the top of Library and in Android Auto."))
            else pins.mapIndexed { i, p ->
                SettingsRow.Custom(p.name) { a -> orderRow(a, p.name, when (p.kind) { "artist" -> "Artist"; "playlist" -> "Playlist"; "liked" -> "Liked songs"; else -> "Album" } + (sourceName(p.sourceId).takeIf { it.isNotEmpty() }?.let { " · $it" } ?: ""),
                    null, i > 0, i < pins.size - 1, onToggle = null, onMove = { up -> Pins.move(this, p, up); screen.draw() }, onRemove = { Pins.remove(this, p); screen.draw() }) }
            }),
            SettingsSection("Library", listOf(
                SettingsRow.Toggle("Pinned and recently played at the top", get = { with(HomeLayout) { this@SettingsActivity.libraryTop } }, set = { v -> with(HomeLayout) { this@SettingsActivity.libraryTop = v } }),
            )),
            SettingsSection("Carry on elsewhere", listOf(
                SettingsRow.Toggle("Carry on between your devices", "Through your Plenty Connect server, your other phones and tablets can pick up the song you were playing, at the same spot. Only your own devices see it.",
                    get = { CarryOn.enabled(this) }, set = { CarryOn.setEnabled(this, it) }, summary = { if (!joined) "Needs Plenty Connect" else null }),
            )),
            SettingsSection(null, listOf(
                SettingsRow.Action("Put Home back the way it was", danger = true) { HomeLayout.reset(this); screen.draw(); toast("Home is back to how it started") },
            )),
        ))
    }

    /** A row with a name, a line about it, an on/off switch (if [on] isn't null), and up / down (and remove) buttons. */
    private fun orderRow(a: Activity, title: String, about: String, on: Boolean?, canUp: Boolean, canDown: Boolean, onToggle: ((Boolean) -> Unit)?, onMove: (Boolean) -> Unit, onRemove: (() -> Unit)? = null): android.view.View {
        val row = hbox().apply { setPadding(dp(14), dp(8), dp(6), dp(8)); minimumHeight = dp(56); gravity = Gravity.CENTER_VERTICAL }
        val words = vbox()
        words.addView(text(title, 1f, bold = true))
        words.addView(text(about, 0.82f, muted, lines = 2))
        row.addView(words, weight())
        val c = org.plentysoftware.theme.PlentyTheme.textAccent(this)
        row.addView(iconButton(R.drawable.mu_ic_up, "Move $title up", if (canUp) c else muted, 0) { if (canUp) onMove(true) }.apply { alpha = if (canUp) 1f else 0.3f; isEnabled = canUp })
        row.addView(iconButton(R.drawable.mu_ic_down, "Move $title down", if (canDown) c else muted, 0) { if (canDown) onMove(false) }.apply { alpha = if (canDown) 1f else 0.3f; isEnabled = canDown })
        if (onRemove != null) row.addView(iconButton(R.drawable.mu_ic_close, "Unpin $title", muted, 0) { onRemove() })
        if (on != null && onToggle != null) row.addView(android.widget.Switch(a).apply {
            isChecked = on
            contentDescription = "Show $title on Home"
            val accent = org.plentysoftware.theme.PlentyTheme.accentColor(this@SettingsActivity)
            thumbTintList = android.content.res.ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(accent, 0xFFBDBDBD.toInt()))
            trackTintList = android.content.res.ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(org.plentysoftware.theme.PlentyTheme.mix(accent, 0xFFFFFFFF.toInt(), 0.5f), 0xFF9E9E9E.toInt()))
            setOnCheckedChangeListener { _, v -> onToggle(v) }
        })
        return row
    }

    // ---------------------------------------------------------------- privacy

    private fun privacyMusic() = SettingsPage(PRIVACY_MUSIC, "What Plenty Music sends", R.drawable.mu_ic_info,
        "Plenty Music collects nothing for us. Here's everything it talks to, and the switches to turn each off.", listOf(
            SettingsSection("Your own servers", listOf(
                SettingsRow.Note("Songs, covers, lyrics and playlists come from the servers you add (Jellyfin, Emby, Navidrome, WebDAV, SMB). Your sign-ins are locked on this phone with Android's key store."),
                SettingsRow.Toggle("Report plays to your server", "Plays count towards play counts and show in your server's dashboard, like any other app. Your listening story is always kept on this phone only.", get = { prefs.reportPlays }, set = { prefs.reportPlays = it }),
            )),
            SettingsSection("Plenty Connect (if you've joined)", listOf(
                SettingsRow.Note("Your household's own server keeps your Listen finds and requests, what's playing (for Carry on) and this phone's backups (your sources and settings, passwords included, so a new phone works straight away). Nothing goes anywhere else."),
                SettingsRow.Toggle("Carry on between your devices", get = { CarryOn.enabled(this) }, set = { CarryOn.setEnabled(this, it) }),
            )),
            SettingsSection("Listen", listOf(
                SettingsRow.Note("Only while the Listen screen is listening: a short sound fingerprint (not a recording) goes to Shazam, or the audio clip to AudD or ACRCloud if you picked them. With no internet, the clip waits on this phone until you're back online."),
                SettingsRow.Toggle("Keep a list of finds", get = { prefs.listenHistory }, set = { prefs.listenHistory = it }),
                SettingsRow.Toggle("Save where you found a song", "Off by default. The place stays with the find on this phone (and your own server).", get = { prefs.listenSaveLocation }, set = { prefs.listenSaveLocation = it }),
            )),
            SettingsSection("Lookups on the internet", listOf(
                SettingsRow.Note("Discover asks MusicBrainz about the artists you play most (just their MusicBrainz IDs) and fetches covers from the Cover Art Archive. Lyrics your server doesn't have come from LRCLIB (song name and artist). \"Open in\" links come from Odesli (song name, artist and the song's code), through Plenty Connect when you've joined. Offline mode stops all of these."),
            )),
            SettingsSection("Speakers and exports", listOf(
                SettingsRow.Note("Speakers play Jellyfin and Navidrome songs straight from your server, so the song's web address includes a sign-in key. Only use speakers you trust."),
                SettingsRow.Note("\"Move your data\" and Export everything include your server passwords and keys, so they work on a new phone. Lock the file with a password when you're asked, and keep it somewhere safe."),
            )),
        ))

    private fun open(activity: Activity, url: String) {
        try { activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } catch (_: Exception) {}
    }

    companion object {
        const val PAGE = PlentySettingsScreen.EXTRA_PAGE
        const val SOURCES = "sources"
        const val SOUND = "sound"
        const val DOWNLOADS = "downloads"
        const val LISTEN = "listen"
        const val REQUESTS = "requests"
        const val SPEAKERS = "speakers"
        const val CAR = "car"
        const val ABOUT = "about"
        const val HOME = "home"
        const val PRIVACY_MUSIC = "privacy_music"
        private const val REPO = "https://github.com/plentysoftware/plenty-music"
    }
}
