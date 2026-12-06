package org.plentysoftware.music

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.connect.MusicConnect
import org.plentysoftware.music.sources.Cap
import org.plentysoftware.theme.PlentyTheme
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

/**
 * Bringing in a playlist from Spotify, Apple Music or a file. Nothing is guessed silently: exact matches go straight
 * in, near matches wait for a yes, and songs that aren't in the library can be requested.
 */
@UnstableApi
class ImportActivity : MusicBase() {
    private lateinit var top: PlentyTopBar
    private lateinit var content: LinearLayout
    private var parsed: List<PlaylistFiles.Parsed> = emptyList()
    private var chosen: PlaylistFiles.Parsed? = null
    private var target: String? = null
    private var results: List<Pair<Match.Wanted, Match.Result>> = emptyList()
    /** Index -> the song picked for it (null = leave it out). */
    private val picks = HashMap<Int, Track?>()
    private var tab = "check"
    private var working: String? = null
    private var name = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        top.showBack { finish() }
        top.setTitle("Import a playlist")
        root.addView(top)
        content = vbox().apply { setPadding(dp(16), dp(10), dp(16), dp(24)) }
        root.addView(ScrollView(this).apply { addView(content); setBackgroundColor(page) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        handle(intent)
        draw()
    }

    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        if (!isDestroyed) draw()
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
    }

    private fun handle(i: Intent?) {
        val uri: Uri? = when (i?.action) {
            Intent.ACTION_VIEW -> i.data
            Intent.ACTION_SEND -> @Suppress("DEPRECATION") (i.getParcelableExtra(Intent.EXTRA_STREAM) as? Uri)
            else -> null
        }
        if (uri != null) {
            // only files handed over by another app (content://), never a path straight into this app's own files,
            // and never a link to this app's own providers (that would read its private files for someone else)
            if (uri.scheme == "content" && org.plentysoftware.security.PlentyInbound.allowed(this, uri)) read(uri) else toast("That file couldn't be read")
        } else if (i?.action == Intent.ACTION_SEND) i.getStringExtra(Intent.EXTRA_TEXT)?.let { text ->
            if (text.length > MAX_BYTES) toast("That's too much to import at once") else parseInBackground(text.toByteArray(), "Shared playlist.txt")
        }
    }

    private fun read(uri: Uri) {
        working = "Reading the file…"
        draw()
        ensureBackgroundThread {
            try {
                val name = runCatching { contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null } }.getOrNull()
                val bytes = contentResolver.openInputStream(uri)?.use { input ->
                    val out = java.io.ByteArrayOutputStream()
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        out.write(buf, 0, n)
                        if (out.size() > MAX_BYTES) throw TooBig()
                    }
                    out.toByteArray()
                } ?: ByteArray(0)
                val p = try { PlaylistFiles.parse(bytes, name) } catch (_: Exception) { emptyList() }
                runOnUiThread { if (!isDestroyed) loaded(p) }
            } catch (e: TooBig) {
                runOnUiThread { working = null; toast("That file is too big to import (the most is 64 MB)"); if (!isDestroyed) draw() }
            } catch (e: Exception) {
                runOnUiThread { working = null; toast("That file couldn't be read"); if (!isDestroyed) draw() }
            }
        }
    }

    private class TooBig : Exception()

    private fun parseInBackground(bytes: ByteArray, fileName: String?) {
        working = "Reading the file…"
        draw()
        ensureBackgroundThread {
            val p = try { PlaylistFiles.parse(bytes, fileName) } catch (_: Exception) { emptyList() }
            runOnUiThread { if (!isDestroyed) loaded(p) }
        }
    }

    private fun loaded(p: List<PlaylistFiles.Parsed>) {
        parsed = p
        working = null
        when {
            parsed.isEmpty() -> toast("No songs found in that file. Try a CSV, M3U, XSPF or JSPF file.")
            parsed.size == 1 -> pick(parsed.first())
            else -> PlentyDialogs.choose(this, "Which playlist?", "${parsed.size} playlists are in that file.", parsed.map { p -> PlentyChoice(p.name, fmtCount(p.songs.size, "song")) { pick(p) } })
        }
        draw()
    }

    private fun servers() = Library.get(this).accounts.filter { it.enabled && Library.get(this).source(it.id)?.caps?.contains(Cap.EDIT_PLAYLISTS) == true }

    private fun pick(p: PlaylistFiles.Parsed) {
        chosen = p
        name = p.name
        val s = servers()
        when {
            s.isEmpty() -> { target = null; draw() }
            s.size == 1 -> matchTo(s.first().id)
            else -> PlentyDialogs.choose(this, "Save the playlist on", "Songs are matched against that server's library.", s.map { a -> PlentyChoice(a.name) { matchTo(a.id) } })
        }
    }

    private fun matchTo(sourceId: String) {
        val p = chosen ?: return
        target = sourceId
        working = "Matching ${fmtCount(p.songs.size, "song")}…"
        draw()
        ensureBackgroundThread {
            val index = Match.Index(Library.get(this).snapshotOf(sourceId).tracks)
            val r = p.songs.map { it to index.find(it) }
            picks.clear()
            r.forEachIndexed { i, (_, res) -> picks[i] = if (res.level == Match.Level.EXACT || res.level == Match.Level.CLOSE) res.track else null }
            results = r
            working = null
            tab = if (r.any { it.second.level == Match.Level.CLOSE || it.second.level == Match.Level.UNSURE }) "check" else "matched"
            runOnUiThread { if (!isDestroyed) draw() }
        }
    }

    private fun draw() {
        content.removeAllViews()
        working?.let { content.addView(note(it).apply { gravity = Gravity.CENTER }); return }
        val p = chosen
        if (p == null) {
            content.addView(empty(R.drawable.mu_ic_import, "Bring in a playlist",
                "From Spotify: export it with Exportify or TuneMyMusic (CSV), or use Spotify's own data download. From Apple Music: File › Library › Export Playlist (text) or Export Library (XML). M3U, XSPF and JSPF files work too.",
                "Choose a file") { pickFile.launch(arrayOf("*/*")) })
            return
        }
        if (target == null) {
            content.addView(empty(R.drawable.mu_ic_server, "Playlists live on your server", "Add Jellyfin, Emby or Navidrome first: the playlist is saved there, so every app you use sees it.", "Add a source") { open(SourceActivity::class.java) })
            return
        }
        val matched = results.indices.filter { results[it].second.level == Match.Level.EXACT }
        val check = results.indices.filter { results[it].second.level == Match.Level.CLOSE || results[it].second.level == Match.Level.UNSURE }
        val missing = results.indices.filter { results[it].second.level == Match.Level.NONE }
        content.addView(text(name, 1.4f, bold = true, lines = 2))
        content.addView(text("${fmtCount(p.songs.size, "song")} · saving on ${Library.get(this).account(target!!)?.name}", 0.88f, muted).apply { setPadding(0, dp(2), 0, dp(10)) })
        content.addView(chips(listOf("matched" to "Matched (${matched.size})", "check" to "Check (${check.size})", "missing" to "Missing (${missing.size})"), tab) { tab = it; draw() })
        val list = when (tab) { "matched" -> matched; "check" -> check; else -> missing }
        if (list.isEmpty()) content.addView(note(when (tab) { "check" -> "Nothing to check: every song either matched exactly or isn't in your library."; "missing" -> "Every song is in your library."; else -> "No exact matches." }))
        if (tab == "missing" && missing.isNotEmpty() && MusicConnect.joined(this)) {
            content.addView(button("Request all ${missing.size}", R.drawable.mu_ic_request) {
                ensureBackgroundThread {
                    var ok = 0
                    missing.forEach { i -> val w = results[i].first; if (MusicConnect.request(this, "song", w.title, w.artist, w.album).ok) ok++ }
                    runOnUiThread { toast("Requested $ok of ${missing.size}") }
                }
            }, wrap().apply { topMargin = dp(10) })
        }
        list.take(300).forEach { i -> content.addView(row(i), matchW(8)) }
        val count = picks.values.count { it != null }
        content.addView(note(if (missing.isNotEmpty()) "${fmtCount(missing.size, "song")} aren't in your library: they're left out, or request them." else "Ready.").apply { gravity = Gravity.CENTER; setPadding(0, dp(18), 0, dp(6)) })
        content.addView(button("Create the playlist with ${fmtCount(count, "song")}", R.drawable.mu_ic_playlist) { create() }, matchW())
        content.addView(text("Change the name", 0.9f, PlentyTheme.textAccent(this), bold = true).apply {
            gravity = Gravity.CENTER; setPadding(0, dp(12), 0, 0); isClickable = true
            setOnClickListener { askName() }
        }, matchW())
    }

    private fun askName() { PlentyDialogs.ask(this, "Playlist name", "Name", name) { n -> name = n; draw() } }

    private fun row(i: Int): android.view.View {
        val (w, r) = results[i]
        val pick = picks[i]
        val box = vbox().apply { background = PlentyUi.rounded(this@ImportActivity, card, 16); setPadding(dp(12), dp(10), dp(12), dp(10)) }
        box.addView(text("In the playlist", 0.75f, muted))
        box.addView(text("${w.title} · ${w.artist}", 0.95f, bold = true, lines = 2))
        val line = hbox().apply { setPadding(0, dp(8), 0, 0) }
        val (label, colour) = when (r.level) {
            Match.Level.EXACT -> "EXACT" to 0xFF16A34A.toInt()
            Match.Level.CLOSE -> "CLOSE" to 0xFFD97706.toInt()
            Match.Level.UNSURE -> "UNSURE" to 0xFFDC2626.toInt()
            else -> "MISSING" to muted
        }
        line.addView(text(label, 0.7f, 0xFFFFFFFF.toInt(), bold = true).apply { background = PlentyUi.rounded(this@ImportActivity, colour, 8); setPadding(dp(7), dp(3), dp(7), dp(3)) })
        val what = when {
            pick != null -> "${pick.title} · ${pick.artist}" + if (r.level != Match.Level.EXACT) " (${r.why})" else ""
            r.track != null -> "Maybe: ${r.track.title} · ${r.track.artist} (${r.why})"
            else -> "Not in your library"
        }
        line.addView(text(what, 0.82f, lines = 3).apply { setPadding(dp(10), 0, dp(8), 0) }, weight())
        when {
            r.level == Match.Level.NONE -> if (MusicConnect.joined(this)) line.addView(text("Request", 0.85f, PlentyTheme.textAccent(this), bold = true).apply {
                isClickable = true; setPadding(dp(8), dp(8), dp(4), dp(8)); setOnClickListener { Requests.ask(this@ImportActivity, w.title, w.artist, w.album) }
            })
            pick == null && r.track != null -> line.addView(text("Use it", 0.85f, PlentyTheme.textAccent(this), bold = true).apply {
                isClickable = true; setPadding(dp(8), dp(8), dp(4), dp(8)); setOnClickListener { picks[i] = r.track; draw() }
            })
            else -> line.addView(text(if (pick != null) "Leave out" else "Pick…", 0.85f, PlentyTheme.textAccent(this), bold = true).apply {
                isClickable = true; setPadding(dp(8), dp(8), dp(4), dp(8)); setOnClickListener { if (pick != null) { picks[i] = null; draw() } else choose(i) }
            })
        }
        if (r.level == Match.Level.UNSURE || r.level == Match.Level.CLOSE) line.addView(text("Pick…", 0.85f, muted, bold = true).apply {
            isClickable = true; setPadding(dp(8), dp(8), dp(4), dp(8)); setOnClickListener { choose(i) }
        })
        box.addView(line)
        return box
    }

    /** Pick the right song by hand, from search results in the target library. */
    private fun choose(i: Int) {
        val w = results[i].first
        val src = target ?: return
        val candidates = Library.get(this).snapshotOf(src).tracks.filter { Match.coreTitle(it.title).contains(Match.coreTitle(w.title).take(12)) }.take(30)
        if (candidates.isEmpty()) { toast("Nothing with that name in this library"); return }
        PlentyDialogs.choose(this, "Which is it?", "${w.title} · ${w.artist}", candidates.map { t ->
            PlentyChoice("${t.title} · ${t.artist}", listOf(t.album, Match.mmss(t.durationMs)).filter { it.isNotEmpty() }.joinToString(" · ")) { picks[i] = t; draw() }
        } + PlentyChoice("Leave it out", danger = true) { picks[i] = null; draw() })
    }

    private fun create() {
        val src = target?.let { Library.get(this).source(it) } ?: return
        val tracks = results.indices.mapNotNull { picks[it] }
        if (tracks.isEmpty()) { toast("No songs to add"); return }
        working = "Creating \"$name\"…"
        draw()
        ensureBackgroundThread {
            try {
                val first = tracks.take(100)
                val p = src.createPlaylist(name, first)
                if (tracks.size > 100) src.addToPlaylist(p, tracks.drop(100))
                Library.get(this).refresh(src.account.id)
                runOnUiThread {
                    toast("Made \"$name\" with ${fmtCount(tracks.size, "song")}")
                    ListActivity.openPlaylist(this, p.copy(trackCount = tracks.size))
                    finish()
                }
            } catch (e: Exception) {
                working = null
                runOnUiThread { toast(Library.friendly(e)); draw() }
            }
        }
    }

    private val pickFile = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) read(uri) }

    companion object {
        /** A whole Apple Music library export can be big; anything past this isn't a playlist. */
        const val MAX_BYTES = 64 * 1024 * 1024
    }
}
