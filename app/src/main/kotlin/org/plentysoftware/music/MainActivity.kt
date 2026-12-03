package org.plentysoftware.music

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.core.content.ContextCompat
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyBottomBar
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.util.Calendar

/** Home, Search, Library and Discover, with the mini player along the bottom. */
@UnstableApi
class MainActivity : MusicBase() {
    private lateinit var top: PlentyTopBar
    private lateinit var tabs: PlentyBottomBar
    private lateinit var content: LinearLayout
    private lateinit var scroll: ScrollView
    private lateinit var mini: MiniPlayer
    private val prefs by lazy { MusicPrefs(this) }
    private val lib by lazy { Library.get(this) }
    private var tab = "home"
    private var query = ""
    private val changed: () -> Unit = { runOnUiThread { if (!isDestroyed) draw() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        MusicPlayer.init(this)
        tab = savedInstanceState?.getString("tab") ?: "home"
        query = savedInstanceState?.getString("query") ?: ""
        discoverTab = savedInstanceState?.getString("discover") ?: "for"
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        root.addView(top)
        content = vbox().apply { setPadding(dp(16), dp(4), dp(16), dp(24)) }
        scroll = ScrollView(this).apply { addView(content) }
        root.addView(scroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        mini = MiniPlayer(this)
        root.addView(mini)
        tabs = PlentyBottomBar(this)
        tabs.setTabs(listOf(
            PlentyBottomBar.Tab("home", R.drawable.mu_ic_home, "Home"),
            PlentyBottomBar.Tab("search", R.drawable.mu_ic_search, "Search"),
            PlentyBottomBar.Tab("library", R.drawable.mu_ic_library, "Library"),
            PlentyBottomBar.Tab("discover", R.drawable.mu_ic_discover, "Discover"),
        ), tab)
        tabs.onSelect = { id -> tab = id; query = ""; setTop(); draw(); scroll.scrollTo(0, 0) }
        tabs.onReselect = { scroll.smoothScrollTo(0, 0) }
        root.addView(tabs)
        setContentView(root)
        setTop()
        lib.onChange(changed)
        Downloads.get(this).onChange(changed)
        org.plentysoftware.welcome.PlentyWelcome.maybeShow(this)
        askForMusicPermission()
        if (intent?.getBooleanExtra(OPEN_PLAYER, false) == true) startActivity(Intent(this, NowPlayingActivity::class.java))
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.getBooleanExtra(OPEN_PLAYER, false)) startActivity(Intent(this, NowPlayingActivity::class.java))
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("tab", tab)
        outState.putString("query", query)
        outState.putString("discover", discoverTab)
    }

    override fun onDestroy() {
        lib.removeListener(changed)
        Downloads.get(this).removeListener(changed)
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        tabs.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(PlentyTheme.shownBarColor(this))
        scroll.setBackgroundColor(page)
        lib.refreshIfOld()
        org.plentysoftware.connect.ConnectSync.schedule(this)
        CarMode.maybeOpen(this)
        draw()
    }

    private fun askForMusicPermission() {
        val perm = if (Build.VERSION.SDK_INT >= 33) Manifest.permission.READ_MEDIA_AUDIO else Manifest.permission.READ_EXTERNAL_STORAGE
        if (ContextCompat.checkSelfPermission(this, perm) != PackageManager.PERMISSION_GRANTED) {
            if (Build.VERSION.SDK_INT >= 33) requestPermissions(arrayOf(perm, Manifest.permission.POST_NOTIFICATIONS), 1) else requestPermissions(arrayOf(perm), 1)
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) lib.refresh("local")
    }

    private fun setTop() {
        top.clearActions()
        top.searchField?.let { (it.parent as? View)?.visibility = View.GONE }
        when (tab) {
            "home" -> top.setTitle(greeting())
            "search" -> top.setTitle("Search")
            "library" -> top.setTitle("Library")
            else -> top.setTitle("Discover")
        }
        top.setSubtitle(if (tab == "home") "Music" else null)
        when (tab) {
            "library" -> {
                top.addAction(R.drawable.mu_ic_plus, "New playlist") { newPlaylist() }
                top.addAction(R.drawable.mu_ic_import, "Import a playlist") { open(ImportActivity::class.java) }
            }
            "discover" -> top.addAction(R.drawable.mu_ic_stats, "Your listening story") { open(StatsActivity::class.java) }
        }
        top.addAction(R.drawable.mu_ic_listen, "Listen: find out what's playing") { open(ListenActivity::class.java) }
        top.addAction(org.fossify.commons.R.drawable.ic_settings_cog_vector, "Settings") { open(SettingsActivity::class.java) }
        if (tab == "search") {
            val field = top.enableSearch("Songs, albums, artists, playlists") { query = it; draw() }
            (field.parent as? View)?.visibility = View.VISIBLE
            if (query.isNotEmpty() && field.text.isNullOrEmpty()) { field.setText(query); field.setSelection(query.length) }
            field.requestFocus()
        }
        top.colour()
    }

    private fun greeting(): String {
        val h = Calendar.getInstance().get(Calendar.HOUR_OF_DAY)
        return when (h) { in 5..11 -> "Good morning"; in 12..16 -> "Good afternoon"; else -> "Good evening" }
    }

    private fun draw() {
        content.removeAllViews()
        mini.draw()
        when (tab) {
            "home" -> drawHome()
            "search" -> drawSearch()
            "library" -> drawLibrary()
            else -> drawDiscover()
        }
    }

    private fun hasMusic() = lib.accounts.any { it.kind != "local" } || lib.snapshotOf("local").tracks.isNotEmpty()

    private fun sourceChips(): View? {
        val list = lib.accounts.filter { it.enabled && (it.kind != "local" || lib.snapshotOf(it.id).tracks.isNotEmpty()) }
        if (list.size < 2) return null
        val items = listOf("" to "All") + list.map { it.id to it.name }
        return chips(items, prefs.homeSource.takeIf { s -> list.any { it.id == s } } ?: "") { prefs.homeSource = it; draw() }
    }

    private val only get() = prefs.homeSource.takeIf { s -> lib.accounts.any { it.id == s && it.enabled } }

    // ---------------------------------------------------------------- Home

    private fun drawHome() {
        if (!hasMusic()) {
            content.addView(empty(R.drawable.mu_ic_server, "Add your music",
                "Connect Jellyfin, Emby, Navidrome or a network folder, or let Plenty Music see the songs on this phone.",
                "Add a music source") { open(SourceActivity::class.java) })
            if (lib.isRefreshing) content.addView(note("Looking for music on this phone…").apply { gravity = Gravity.CENTER })
            return
        }
        sourceChips()?.let { content.addView(it, matchW(4)) }
        val m = lib.merged(only)
        if (m.tracks.isEmpty()) {
            content.addView(note(if (lib.isRefreshing) "Getting your library ready… this can take a minute the first time." else "Nothing here yet. Pull your sources in from Settings › Music sources."))
            return
        }
        // Jump back in: what you played lately, plus your liked songs
        val recent = PlayLog.get(this).since(System.currentTimeMillis() - 30L * 86_400_000).asReversed()
        val jump = mutableListOf<View>()
        val liked = m.tracks.filter { it.liked }
        if (liked.isNotEmpty()) jump += smallTile("", null, "Liked songs", R.drawable.mu_ic_heart) { ListActivity.openLiked(this) }
        recent.map { it.key.substringBefore('|') to it }.distinctBy { (_, p) -> p.album.ifEmpty { p.title } }.take(5).forEach { (src, p) ->
            val t = lib.track(p.key)
            if (t != null && t.albumId.isNotEmpty()) jump += smallTile(src, t.cover, t.album.ifEmpty { t.title }, null) { ListActivity.openAlbum(this, src, t.albumId, t.album) }
        }
        if (jump.isNotEmpty()) {
            content.addView(section("Jump back in"))
            jump.chunked(2).forEach { pair ->
                val row = hbox()
                pair.forEachIndexed { i, v -> row.addView(v, LinearLayout.LayoutParams(0, dp(56), 1f).apply { if (i == 0) marginEnd = dp(8) }) }
                if (pair.size == 1) row.addView(View(this), LinearLayout.LayoutParams(0, dp(56), 1f))
                content.addView(row, matchW(8))
            }
        }
        // Mixes, all from your own library
        content.addView(section("Mixes for you"))
        val mixes = mutableListOf<View>()
        if (liked.size >= 5) mixes += mixTile("Liked mix", "Your liked songs, shuffled", 0) { MusicPlayer.play(this, liked.shuffled(), 0, "Liked mix") }
        val playedKeys = PlayLog.get(this).since(System.currentTimeMillis() - 365L * 86_400_000).map { it.key }.toSet()
        val rediscover = m.tracks.filter { (it.playCount > 0 || it.liked) && it.key !in playedKeys }
        if (rediscover.size >= 5) mixes += mixTile("Rediscover", "Not played in a year", 2) { MusicPlayer.play(this, rediscover.shuffled().take(100), 0, "Rediscover") }
        val fresh = m.tracks.filter { it.added > System.currentTimeMillis() - 30L * 86_400_000 }
        if (fresh.isNotEmpty()) mixes += mixTile("Fresh in your library", "Added this month", 6) { MusicPlayer.play(this, fresh.shuffled(), 0, "Fresh in your library") }
        mixes += mixTile("Everything", "${m.tracks.size} songs, shuffled", 1) { MusicPlayer.play(this, m.tracks.shuffled().take(500), 0, "Everything") }
        content.addView(tileRow(mixes), matchW())
        // Recently added
        val added = m.albums.sortedByDescending { it.added }.take(15)
        if (added.isNotEmpty()) {
            content.addView(section("Recently added", "See all") { tabs.select("discover"); tab = "discover"; setTop(); draw() })
            content.addView(tileRow(added.map { al -> tile(al.sourceId, al.cover, al.title, al.artist, 120) { ListActivity.openAlbum(this, al.sourceId, al.id, al.title) } }), matchW())
        }
        val played = recent.distinctBy { it.key }.take(12)
        if (played.isNotEmpty()) {
            content.addView(section("Recently played"))
            val tracks = played.mapNotNull { lib.track(it.key) }
            tracks.forEachIndexed { i, t -> content.addView(trackRow(t, tracks, i, "Recently played")) }
        }
    }

    private fun smallTile(src: String, coverId: String?, title: String, iconRes: Int?, onClick: () -> Unit): View = hbox().apply {
        background = bg(card, 14)
        isClickable = true
        contentDescription = title
        setOnClickListener { onClick() }
        if (iconRes != null) addView(android.widget.FrameLayout(this@MainActivity).apply {
            background = PlentyUi.rounded(this@MainActivity, bar, 12, top = true, bottom = true)
            addView(icon(iconRes, PlentyTheme.onColor(bar), 24).apply { (layoutParams as? ViewGroup.MarginLayoutParams) }, android.widget.FrameLayout.LayoutParams(dp(24), dp(24), Gravity.CENTER))
        }, LinearLayout.LayoutParams(dp(56), dp(56)))
        else addView(cover(src, coverId, title, 56, 12))
        addView(text(title, 0.88f, bold = true, lines = 2).apply { setPadding(dp(10), 0, dp(8), 0) }, weight())
    }

    private fun mixTile(title: String, sub: String, colour: Int, onClick: () -> Unit): View = vbox().apply {
        isClickable = true
        contentDescription = "$title, $sub"
        setOnClickListener { onClick() }
        addView(android.widget.FrameLayout(this@MainActivity).apply {
            background = PlentyUi.rounded(this@MainActivity, AVATAR[colour % AVATAR.size], 18)
            addView(text(title, 1.02f, 0xFFFFFFFF.toInt(), bold = true, lines = 3).apply { setPadding(dp(10), dp(10), dp(10), dp(10)) },
                android.widget.FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM))
        }, LinearLayout.LayoutParams(dp(132), dp(132)))
        addView(text(sub, 0.8f, muted, lines = 2).apply { setPadding(0, dp(6), 0, 0); maxWidth = dp(132) })
    }

    // ---------------------------------------------------------------- Search

    private fun drawSearch() {
        if (query.isBlank()) {
            val finds = org.plentysoftware.music.listen.ListenHistory.get(this).all().take(3)
            content.addView(note("Search everything in your library: every source at once, and it works offline."))
            content.addView(button("Listen: what's this song?", R.drawable.mu_ic_listen) { open(ListenActivity::class.java) }, wrap().apply { topMargin = dp(12) })
            if (finds.isNotEmpty()) {
                content.addView(section("Recently found with Listen"))
                finds.forEach { f -> content.addView(text("${f.title} · ${f.artist}", 0.95f).apply { setPadding(dp(4), dp(8), dp(4), dp(8)) }) }
            }
            return
        }
        val r = lib.search(query)
        if (r.tracks.isEmpty() && r.albums.isEmpty() && r.artists.isEmpty() && r.playlists.isEmpty()) {
            content.addView(empty(R.drawable.mu_ic_search, "Nothing matches", "Try fewer words, or Listen if it's playing near you."))
            return
        }
        if (r.artists.isNotEmpty()) {
            content.addView(section("Artists"))
            content.addView(tileRow(r.artists.take(15).map { ar -> tile(ar.sourceId, ar.image, ar.name, "", 96, round = true) { ListActivity.openArtist(this, ar.sourceId, ar.id, ar.name) } }), matchW())
        }
        if (r.tracks.isNotEmpty()) {
            content.addView(section("Songs"))
            r.tracks.take(30).forEachIndexed { i, t -> content.addView(trackRow(t, r.tracks, i, "Search · $query")) }
        }
        if (r.albums.isNotEmpty()) {
            content.addView(section("Albums"))
            content.addView(tileRow(r.albums.take(15).map { al -> tile(al.sourceId, al.cover, al.title, al.artist, 120) { ListActivity.openAlbum(this, al.sourceId, al.id, al.title) } }), matchW())
        }
        if (r.playlists.isNotEmpty()) {
            content.addView(section("Playlists"))
            r.playlists.forEach { p -> content.addView(listRow(p.sourceId, p.cover, p.name, "Playlist · ${fmtCount(p.trackCount, "song")}") { ListActivity.openPlaylist(this, p) }) }
        }
    }

    fun listRow(src: String, coverId: String?, title: String, sub: String, round: Boolean = false, badge: String? = null, onClick: () -> Unit): View = hbox().apply {
        background = bg(page, 14)
        setPadding(dp(4), dp(6), dp(4), dp(6))
        minimumHeight = dp(64)
        isClickable = true
        contentDescription = "$title, $sub"
        setOnClickListener { onClick() }
        addView(cover(src, coverId, title, 52, 12, round))
        val words = vbox().apply { setPadding(dp(12), 0, dp(6), 0) }
        words.addView(text(title, 1f, bold = true))
        words.addView(text(sub, 0.84f, muted))
        addView(words, weight())
        if (badge != null) addView(text(badge, 0.7f, muted, bold = true).apply { background = PlentyUi.rounded(this@MainActivity, card, 8); setPadding(dp(7), dp(3), dp(7), dp(3)) })
    }

    // ---------------------------------------------------------------- Library

    private fun drawLibrary() {
        val items = listOf("playlists" to "Playlists", "downloads" to "Downloads", "albums" to "Albums", "artists" to "Artists", "songs" to "Songs", "genres" to "Genres")
        content.addView(chips(items, prefs.libraryTab) { prefs.libraryTab = it; draw() }, matchW(4))
        sourceChips()?.let { content.addView(it, matchW(8)) }
        val m = lib.merged(only)
        val dl = Downloads.get(this)
        val showOnlyDownloaded = prefs.downloadedOnly && prefs.libraryTab != "downloads"
        val tracks = if (showOnlyDownloaded) m.tracks.filter { dl.isDownloaded(it.key) || it.sourceId == "local" } else m.tracks
        val badges = lib.accounts.count { it.enabled } > 1
        fun badge(src: String) = if (badges) sourceName(src).uppercase().take(10) else null
        if (prefs.libraryTab != "downloads") {
            content.addView(hbox().apply {
                setPadding(dp(2), dp(10), dp(2), dp(4))
                addView(text(sortLabel(), 0.85f, muted).apply { isClickable = true; setOnClickListener { pickSort() } }, weight())
                addView(text(if (prefs.downloadedOnly) "Downloaded only ✓" else "Downloaded only", 0.85f, PlentyTheme.textAccent(this@MainActivity), bold = true).apply {
                    isClickable = true; setPadding(dp(8), dp(8), dp(4), dp(8)); setOnClickListener { prefs.downloadedOnly = !prefs.downloadedOnly; draw() }
                })
            })
        }
        when (prefs.libraryTab) {
            "playlists" -> {
                val liked = tracks.filter { it.liked }
                content.addView(listRow("", null, "Liked songs", "Playlist · ${fmtCount(liked.size, "song")}") { ListActivity.openLiked(this) })
                content.addView(listRow("", null, "Songs found with Listen", "Your finds, in and out of your library") { open(ListenActivity::class.java) { putExtra("history", true) } })
                val pls = sorted(m.playlists, { it.name }, { 0L })
                if (pls.isEmpty()) content.addView(note("No playlists yet. Tap + to make one, or the import button to bring one in from Spotify, Apple Music or a file."))
                pls.forEach { p -> content.addView(listRow(p.sourceId, p.cover, p.name, "Playlist · ${fmtCount(p.trackCount, "song")}", badge = badge(p.sourceId)) { ListActivity.openPlaylist(this, p) }) }
            }
            "downloads" -> drawDownloads()
            "albums" -> {
                val keys = tracks.map { it.sourceId + "|" + it.albumId }.toSet()
                val albums = sorted(m.albums.filter { !showOnlyDownloaded || (it.sourceId + "|" + it.id) in keys }, { it.title }, { it.added })
                if (albums.isEmpty()) content.addView(note("No albums here."))
                albums.take(400).forEach { al -> content.addView(listRow(al.sourceId, al.cover, al.title, listOfNotNull(al.artist.ifEmpty { null }, al.year.takeIf { it > 0 }?.toString()).joinToString(" · "), badge = badge(al.sourceId)) { ListActivity.openAlbum(this, al.sourceId, al.id, al.title) }) }
                if (albums.size > 400) content.addView(note("Showing 400 of ${albums.size}. Search to find the rest."))
            }
            "artists" -> {
                val artists = sorted(m.artists, { it.name }, { it.added })
                artists.take(400).forEach { ar -> content.addView(listRow(ar.sourceId, ar.image, ar.name, "Artist" + if (ar.albumCount > 0) " · ${fmtCount(ar.albumCount, "album")}" else "", round = true) { ListActivity.openArtist(this, ar.sourceId, ar.id, ar.name) }) }
                if (artists.size > 400) content.addView(note("Showing 400 of ${artists.size}. Search to find the rest."))
            }
            "songs" -> {
                val songs = sorted(tracks, { it.title }, { it.added })
                if (songs.isNotEmpty()) content.addView(hbox().apply {
                    addView(button("Play all", R.drawable.mu_ic_play) { MusicPlayer.play(this@MainActivity, songs, 0, "Songs") })
                    addView(button("Shuffle", R.drawable.mu_ic_shuffle, main = false) { MusicPlayer.play(this@MainActivity, songs, 0, "Songs", shuffle = true) }, wrap().apply { marginStart = dp(8) })
                }, matchW(6))
                songs.take(300).forEachIndexed { i, t -> content.addView(trackRow(t, songs, i, "Songs")) }
                if (songs.size > 300) content.addView(note("Showing 300 of ${songs.size}. Play all or shuffle plays every one."))
            }
            "genres" -> {
                val genres = tracks.filter { it.genre.isNotBlank() }.groupBy { it.genre }.toList().sortedByDescending { it.second.size }
                if (genres.isEmpty()) content.addView(note("Your songs don't have genres yet."))
                genres.forEach { (g, list) -> content.addView(listRow("", null, g, fmtCount(list.size, "song")) { MusicPlayer.play(this, list.shuffled(), 0, "Genre · $g") }) }
            }
        }
    }

    private fun sortLabel() = when (prefs.librarySort) { "added" -> "Sort: recently added"; else -> "Sort: A to Z" }

    private fun pickSort() {
        PlentyDialogs.choose(this, "Sort by", null, listOf(
            PlentyChoice("A to Z") { prefs.librarySort = "name"; draw() },
            PlentyChoice("Recently added") { prefs.librarySort = "added"; draw() },
        ))
    }

    private fun <T> sorted(list: List<T>, name: (T) -> String, added: (T) -> Long) =
        if (prefs.librarySort == "added") list.sortedByDescending(added) else list.sortedBy { Match.sortKey(name(it)) }

    private fun drawDownloads() {
        val dl = Downloads.get(this)
        val used = android.text.format.Formatter.formatShortFileSize(this, dl.usedBytes())
        content.addView(hbox().apply {
            background = PlentyUi.rounded(this@MainActivity, card, 18)
            setPadding(dp(14), dp(12), dp(8), dp(12))
            val words = vbox()
            words.addView(text("Smart downloads", 1f, bold = true))
            words.addView(text(if (prefs.smartOn) "On · limit ${limitLabel(prefs.smartLimit)}" else "Off · keeps your favourite music on the phone for you", 0.84f, muted, lines = 2))
            addView(words, weight())
            addView(text("Set up", 0.9f, PlentyTheme.textAccent(this@MainActivity), bold = true).apply {
                setPadding(dp(10), dp(8), dp(10), dp(8)); isClickable = true
                setOnClickListener { open(SettingsActivity::class.java) { putExtra(SettingsActivity.PAGE, SettingsActivity.DOWNLOADS) } }
            })
        }, matchW(10))
        dl.now?.let { content.addView(note("Downloading $it… (${dl.pendingCount()} to go)")) }
        dl.lastProblem?.let { content.addView(note("Last problem: $it")) }
        val list = dl.all().mapNotNull { e -> lib.track(e.key)?.let { it to e } }
        content.addView(note("${fmtCount(list.size, "song")} on this phone · $used"))
        val tracks = list.map { it.first }
        if (tracks.isNotEmpty()) content.addView(button("Play downloads", R.drawable.mu_ic_play) { MusicPlayer.play(this, tracks, 0, "Downloads") }, wrap().apply { topMargin = dp(4) })
        tracks.forEachIndexed { i, t -> content.addView(trackRow(t, tracks, i, "Downloads")) }
    }

    fun limitLabel(l: String) = if (l.endsWith("g")) l.removeSuffix("g") + " GB" else "$l songs"

    private fun newPlaylist() {
        val servers = lib.accounts.filter { it.enabled && Library.get(this).source(it.id)?.caps?.contains(org.plentysoftware.music.sources.Cap.PLAYLISTS) == true }
        if (servers.isEmpty()) {
            PlentyDialogs.show(this, "Playlists live on your server", "Add Jellyfin, Emby or Navidrome first: playlists are saved there, so they're the same in every app you use.", "Add a source", { open(SourceActivity::class.java) }, "Not now")
            return
        }
        fun make(sourceId: String) = PlentyDialogs.ask(this, "New playlist", "Name") { name ->
            ensureBackgroundThread {
                try {
                    val p = lib.source(sourceId)!!.createPlaylist(name, emptyList())
                    lib.updatePlaylists(sourceId, lib.snapshotOf(sourceId).playlists + p)
                    runOnUiThread { toast("Made \"$name\". Add songs from any song's ⋯ button.") }
                } catch (e: Exception) {
                    runOnUiThread { toast(Library.friendly(e)) }
                }
            }
        }
        if (servers.size == 1) make(servers.first().id)
        else PlentyDialogs.choose(this, "Save the playlist on", null, servers.map { a -> PlentyChoice(a.name) { make(a.id) } })
    }

    // ---------------------------------------------------------------- Discover

    private var discoverTab = "for"

    private fun drawDiscover() {
        val items = listOf("for" to "For you", "new" to "New releases", "added" to "Recently added", "radio" to "Radio")
        content.addView(chips(items, discoverTab) { discoverTab = it; draw() }, matchW(4))
        val m = lib.merged(only)
        if (m.tracks.isEmpty()) {
            content.addView(note("Discover fills up once your library is in."))
            return
        }
        if (discoverTab == "for" || discoverTab == "new") drawNewReleases(m, discoverTab == "new")
        if (discoverTab == "for" || discoverTab == "added") {
            content.addView(section("Recently added albums"))
            content.addView(tileRow(m.albums.sortedByDescending { it.added }.take(20).map { al -> tile(al.sourceId, al.cover, al.title, al.artist, 120) { ListActivity.openAlbum(this, al.sourceId, al.id, al.title) } }), matchW())
            content.addView(section("Recently added artists"))
            content.addView(tileRow(m.artists.sortedByDescending { it.added }.take(20).map { ar -> tile(ar.sourceId, ar.image, ar.name, "", 88, round = true) { ListActivity.openArtist(this, ar.sourceId, ar.id, ar.name) } }), matchW())
            content.addView(section("Recently added songs"))
            val newSongs = m.tracks.sortedByDescending { it.added }.take(if (discoverTab == "added") 50 else 8)
            newSongs.forEachIndexed { i, t -> content.addView(trackRow(t, newSongs, i, "Recently added")) }
        }
        if (discoverTab == "for" || discoverTab == "radio") {
            content.addView(section("Radio from your favourite artists"))
            val top = PlayLog.get(this).top(System.currentTimeMillis() - 90L * 86_400_000, 40).mapNotNull { lib.track(it.first.key) }
                .ifEmpty { m.tracks.filter { it.liked }.ifEmpty { m.tracks.sortedByDescending { it.playCount }.take(40) } }
            val seeds = top.distinctBy { Match.mainArtist(it.artist) }.take(8)
            if (seeds.isEmpty()) content.addView(note("Play a few songs and radio stations appear here."))
            content.addView(tileRow(seeds.mapIndexed { i, t ->
                mixTile("${t.artist.split(',').first()} radio", "Songs like ${t.title}", i + 3) { songRadio(t) }
            }), matchW())
        }
    }

    private fun drawNewReleases(m: Library.Merged, full: Boolean) {
        content.addView(section("New releases from your artists"))
        val cached = Discover.cached(this)
        if (cached == null) {
            if (System.currentTimeMillis() - Discover.failedAt < 15 * 60_000L && !Discover.isRefreshing) {
                content.addView(note("MusicBrainz couldn't be reached just now, so new releases can't be checked. They're tried again in a few minutes."))
                return
            }
            content.addView(note("Checking MusicBrainz for new albums and singles…"))
            if (!Discover.isRefreshing) ensureBackgroundThread {
                Discover.refresh(this)
                runOnUiThread { if (!isDestroyed && tab == "discover") draw() }
            }
            return
        }
        if (cached.isEmpty()) {
            content.addView(note("No new releases in the last 3 months from the artists you play most. (Artists need MusicBrainz IDs, which Jellyfin and Navidrome add when they scan.)"))
            return
        }
        val config = org.plentysoftware.music.connect.MusicConnect
        cached.take(if (full) 60 else 6).forEach { r ->
            val owned = m.albums.firstOrNull { Match.norm(it.title) == Match.norm(r.title) && Match.mainArtist(it.artist) == Match.mainArtist(r.artist) }
            val row = hbox().apply { setPadding(dp(4), dp(8), dp(4), dp(8)); minimumHeight = dp(64) }
            row.addView(cover("", r.cover, r.title, 52, 12))
            val words = vbox().apply { setPadding(dp(12), 0, dp(6), 0) }
            words.addView(text(r.title, 1f, bold = true))
            words.addView(text("${r.artist} · ${r.type} · ${Discover.whenText(r.date)}", 0.84f, muted, lines = 2))
            row.addView(words, weight())
            if (owned != null) row.addView(button("Play", null, main = false) { ListActivity.openAlbum(this, owned.sourceId, owned.id, owned.title) })
            else if (config.joined(this)) row.addView(button("Request", null) { Requests.ask(this, r.title, r.artist, r.title, albumOnly = true) })
            content.addView(row)
        }
        if (!full && cached.size > 6) content.addView(text("See all ${cached.size}", 0.9f, PlentyTheme.textAccent(this), bold = true).apply {
            setPadding(dp(4), dp(10), dp(4), dp(10)); isClickable = true; setOnClickListener { discoverTab = "new"; draw() }
        })
    }

    companion object {
        const val OPEN_PLAYER = "open_player"
    }
}
