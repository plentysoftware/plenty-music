package org.plentysoftware.music

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.music.sources.Cap
import org.plentysoftware.music.sources.Source
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/** One album, artist, playlist or Liked songs: the songs, with play, shuffle and download for all of them. */
@UnstableApi
class ListActivity : MusicBase() {
    private lateinit var top: PlentyTopBar
    private lateinit var content: LinearLayout
    private lateinit var mini: MiniPlayer
    private val lib by lazy { Library.get(this) }
    private var kind = ""
    private var sourceId = ""
    private var itemId = ""
    private var name = ""
    private var tracks: List<Track> = emptyList()
    private var albums: List<Album> = emptyList()
    private var playlist: Playlist? = null
    private var loading = true
    private var problem: String? = null
    private val changed: () -> Unit = { runOnUiThread { if (!isDestroyed) draw() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        kind = intent.getStringExtra("kind") ?: "album"
        sourceId = intent.getStringExtra("source") ?: ""
        itemId = intent.getStringExtra("id") ?: ""
        name = intent.getStringExtra("name") ?: ""
        playlist = intent.getStringExtra("playlist")?.let { runCatching { Http.json.decodeFromString(Playlist.serializer(), it) }.getOrNull() }
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        top.showBack { finish() }
        top.setTitle(name)
        drawPinAction()
        root.addView(top)
        content = vbox().apply { setPadding(dp(16), dp(8), dp(16), dp(24)) }
        root.addView(ScrollView(this).apply { addView(content); setBackgroundColor(page) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        mini = MiniPlayer(this)
        root.addView(mini)
        setContentView(root)
        MusicPlayer.onChange(changed)
        Downloads.get(this).onChange(changed)
        load()
    }

    private fun pin(): Pin = when (kind) {
        "liked" -> Pin("liked", name = "Liked songs")
        "artist" -> Pin("artist", sourceId, itemId, name, lib.snapshotOf(sourceId).artists.firstOrNull { it.id == itemId }?.image)
        "playlist" -> Pin("playlist", sourceId, itemId, name, playlist?.cover ?: lib.snapshotOf(sourceId).playlists.firstOrNull { it.id == itemId }?.cover)
        else -> Pin("album", sourceId, itemId, name, lib.snapshotOf(sourceId).albums.firstOrNull { it.id == itemId }?.cover ?: tracks.firstOrNull()?.cover)
    }

    /** Pin to Home: shows at the top of Home and Library (and in Android Auto). */
    private fun drawPinAction() {
        top.clearActions()
        val pinned = Pins.isPinned(this, pin())
        top.addAction(if (pinned) R.drawable.mu_ic_pin_off else R.drawable.mu_ic_pin, if (pinned) "Unpin from Home" else "Pin to Home") {
            val p = pin().let { if (it.cover == null && tracks.isNotEmpty()) it.copy(cover = tracks.first().cover) else it }
            if (!Pins.toggle(this, p)) toast("You can pin up to ${Pins.MAX}. Unpin one first (Settings › Home and Library).")
            else toast(if (pinned) "Unpinned" else "Pinned to Home")
            drawPinAction()
            top.colour()
        }
    }

    override fun onDestroy() {
        MusicPlayer.removeListener(changed)
        Downloads.get(this).removeListener(changed)
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
        draw()
    }

    private fun load() {
        loading = true
        // the phone's copy first (instant), then the source for anything it doesn't keep
        when (kind) {
            "liked" -> { tracks = lib.liked().sortedByDescending { it.added }; loading = false }
            "album" -> {
                tracks = lib.snapshotOf(sourceId).tracks.filter { it.albumId == itemId }.sortedWith(compareBy({ it.disc }, { it.trackNo }, { Match.sortKey(it.title) }))
                if (tracks.isNotEmpty()) loading = false
            }
            "artist" -> {
                albums = lib.snapshotOf(sourceId).albums.filter { it.artistId == itemId }.sortedByDescending { it.year }
                tracks = lib.snapshotOf(sourceId).tracks.filter { it.artistId == itemId || Match.mainArtist(it.artist) == Match.norm(name) }
            }
        }
        if (lib.offline) {
            // offline: only what's on the phone, and nothing is fetched
            tracks = tracks.filter { lib.playableOffline(it) }
            if (kind == "playlist") {
                tracks = emptyList()
                problem = "Playlists come from your server. Turn off offline mode to see this one."
            }
            loading = false
            draw()
            return
        }
        draw()
        if (kind == "liked") return
        ensureBackgroundThread {
            val src = lib.source(sourceId)
            try {
                when (kind) {
                    "album" -> if (tracks.isEmpty()) tracks = src!!.albumTracks(Album(sourceId, itemId, name))
                    "artist" -> { val a = src!!.artistAlbums(Artist(sourceId, itemId, name)); if (a.isNotEmpty()) albums = a }
                    "playlist" -> tracks = src!!.playlistTracks(playlist ?: Playlist(sourceId, itemId, name))
                }
                problem = null
            } catch (e: Exception) {
                problem = Library.friendly(e)
            }
            loading = false
            runOnUiThread { if (!isDestroyed) draw() }
        }
    }

    private fun draw() {
        content.removeAllViews()
        mini.draw()
        val first = tracks.firstOrNull()
        // header
        val head = vbox().apply { gravity = Gravity.CENTER_HORIZONTAL; setPadding(0, dp(8), 0, dp(12)) }
        when (kind) {
            "liked" -> head.addView(cover("", null, "♥", 180, 22))
            "artist" -> head.addView(cover(sourceId, lib.snapshotOf(sourceId).artists.firstOrNull { it.id == itemId }?.image, name, 160, 0, round = true))
            "playlist" -> head.addView(cover(sourceId, playlist?.cover ?: first?.cover, name, 200, 22))
            else -> head.addView(cover(sourceId, first?.cover ?: lib.snapshotOf(sourceId).albums.firstOrNull { it.id == itemId }?.cover, name, 220, 22))
        }
        head.addView(text(if (kind == "liked") "Liked songs" else name, 1.35f, bold = true, lines = 2).apply { gravity = Gravity.CENTER; setPadding(0, dp(14), 0, dp(4)) })
        val total = tracks.sumOf { it.durationMs }
        val sub = when (kind) {
            "album" -> listOfNotNull(first?.albumArtist?.ifEmpty { first.artist }, first?.year?.takeIf { it > 0 }?.toString(), fmtCount(tracks.size, "song"), Match.mmss(total).takeIf { total > 0 }).joinToString(" · ")
            "artist" -> listOf(fmtCount(albums.size, "album"), fmtCount(tracks.size, "song")).joinToString(" · ")
            else -> listOfNotNull(fmtCount(tracks.size, "song"), Match.mmss(total).takeIf { total > 0 }, sourceName(sourceId).ifEmpty { null }).joinToString(" · ")
        }
        head.addView(text(sub, 0.88f, muted, lines = 2).apply { gravity = Gravity.CENTER })
        content.addView(head, matchW())
        if (tracks.isNotEmpty()) {
            val actions = hbox().apply { gravity = Gravity.CENTER }
            actions.addView(button("Play", R.drawable.mu_ic_play) { MusicPlayer.play(this@ListActivity, tracks, 0, from()) })
            actions.addView(button("Shuffle", R.drawable.mu_ic_shuffle, main = false) { MusicPlayer.play(this@ListActivity, tracks, 0, from(), shuffle = true) }, wrap().apply { marginStart = dp(8) })
            val dl = Downloads.get(this)
            val allDown = tracks.all { dl.isDownloaded(it.key) || it.sourceId == "local" }
            actions.addView(iconButton(if (allDown) R.drawable.mu_ic_downloaded else R.drawable.mu_ic_download, if (allDown) "Remove the downloads" else "Download all", PlentyTheme.textAccent(this), soft) {
                if (allDown) PlentyDialogs.show(this, "Remove the downloads?", "These songs stay in your library; they just won't play without a connection.", "Remove", { dl.remove(tracks.map { it.key }) }, "Keep")
                else { dl.download(tracks); toast("Downloading ${fmtCount(tracks.size, "song")}") }
            }.apply { (layoutParams as LinearLayout.LayoutParams).marginStart = dp(8) })
            actions.addView(iconButton(R.drawable.mu_ic_more, "More", PlentyTheme.textAccent(this), soft) { listMenu() }.apply { (layoutParams as LinearLayout.LayoutParams).marginStart = dp(8) })
            content.addView(actions, matchW(4))
        }
        if (loading && tracks.isEmpty()) content.addView(note("Loading…").apply { gravity = Gravity.CENTER })
        problem?.let { content.addView(note(it).apply { gravity = Gravity.CENTER }) }
        if (kind == "artist" && albums.isNotEmpty()) {
            content.addView(section("Albums"))
            content.addView(tileRow(albums.map { al -> tile(al.sourceId, al.cover, al.title, al.year.takeIf { it > 0 }?.toString() ?: "", 120) { openAlbum(this, al.sourceId, al.id, al.title) } }), matchW())
            content.addView(section("Songs"))
        } else content.addView(android.view.View(this), LinearLayout.LayoutParams(1, dp(10)))
        val editable = kind == "playlist" && (lib.source(sourceId)?.caps?.contains(Cap.EDIT_PLAYLISTS) == true)
        tracks.forEachIndexed { i, t ->
            val extra = if (editable) listOf(PlentyChoice("Remove from this playlist", danger = true) { removeFromPlaylist(t) }) else emptyList()
            content.addView(trackRow(t, tracks, i, from(), showCover = kind != "album", number = if (kind == "album") (t.trackNo.takeIf { it > 0 } ?: (i + 1)) else null, extraMenu = extra))
        }
        if (kind == "liked" && tracks.isEmpty()) content.addView(empty(R.drawable.mu_ic_heart_outline, "No liked songs yet", "Tap the heart on Now playing, or Like from any song's ⋯ button. Likes are saved on your server, as favourites."))
    }

    private fun from() = when (kind) { "album" -> "Album · $name"; "artist" -> "Artist · $name"; "liked" -> "Liked songs"; else -> "Playlist · $name" }

    private fun listMenu() {
        val choices = mutableListOf(
            PlentyChoice("Play next") { MusicPlayer.playNext(this, tracks); toast("Playing next") },
            PlentyChoice("Add to queue") { MusicPlayer.addToQueue(this, tracks); toast("Added to the queue") },
        )
        val src = lib.source(sourceId)
        if (kind != "playlist" && src?.caps?.contains(Cap.EDIT_PLAYLISTS) == true) choices += PlentyChoice("Add all to a playlist") { addToPlaylist(tracks) }
        val p = playlist
        if (kind == "album") choices += PlentyChoice("Share with someone", "A link, as a QR code or through another app") {
            MusicShare.album(this, sourceId, itemId, name, tracks.firstOrNull()?.let { it.albumArtist.ifEmpty { it.artist } } ?: "")
        }
        if (kind == "playlist" && p != null) choices += PlentyChoice("Share with someone", "A link, as a QR code or through another app") { MusicShare.playlist(this, p) }
        if (kind == "playlist" && p != null && src != null) {
            if (Cap.SHARE_PLAYLISTS in src.caps) choices += PlentyChoice("Share with people on ${lib.account(sourceId)?.name ?: "the server"}", "Who can listen, who can change it") { ShareActivity.open(this, p) }
            else if (Cap.PUBLIC_PLAYLISTS in src.caps) choices += PlentyChoice("Make public or private", Source.whyNot(src.account.kind, Cap.SHARE_PLAYLISTS)) { publicChoice(p) }
            else choices += PlentyChoice("Share (not on ${Source.kindName(src.account.kind)})", Source.whyNot(src.account.kind, Cap.SHARE_PLAYLISTS)) {}
            choices += PlentyChoice("Export as M3U, CSV or JSPF") { PlaylistFiles.exportPicker(this, p.name, tracks) }
            if (Cap.EDIT_PLAYLISTS in src.caps) {
                choices += PlentyChoice("Rename") { PlentyDialogs.ask(this, "Rename playlist", "Name", p.name) { n -> runRemote({ src.renamePlaylist(p, n) }) { name = n; top.setTitle(n); lib.refresh(sourceId) } } }
                choices += PlentyChoice("Delete the playlist", "It's deleted on the server too", danger = true) {
                    PlentyDialogs.show(this, "Delete ${p.name}?", "It's deleted on ${lib.account(sourceId)?.name ?: "the server"} too, for every app.", "Delete", { runRemote({ src.deletePlaylist(p) }) { lib.refresh(sourceId); finish() } }, "Keep it")
                }
            }
        }
        PlentyDialogs.choose(this, name, null, choices)
    }

    private fun publicChoice(p: Playlist) {
        val src = lib.source(sourceId) ?: return
        PlentyDialogs.choose(this, "Who can see ${p.name}", Source.whyNot(src.account.kind, Cap.SHARE_PLAYLISTS), listOf(
            PlentyChoice("Everyone on the server") { runRemote({ src.setPublic(p, true) }) { toast("It's public now") } },
            PlentyChoice("Only me") { runRemote({ src.setPublic(p, false) }) { toast("It's private now") } },
        ))
    }

    private fun removeFromPlaylist(t: Track) {
        val p = playlist ?: return
        val src = lib.source(sourceId) ?: return
        runRemote({ src.removeFromPlaylist(p, listOf(t)) }) { load() }
    }

    private fun runRemote(work: () -> Unit, then: () -> Unit) {
        ensureBackgroundThread {
            try {
                work()
                runOnUiThread { then() }
            } catch (e: Exception) {
                runOnUiThread { toast(Library.friendly(e)) }
            }
        }
    }

    companion object {
        fun openAlbum(c: Context, source: String, id: String, name: String) = c.startActivity(Intent(c, ListActivity::class.java).putExtra("kind", "album").putExtra("source", source).putExtra("id", id).putExtra("name", name))
        fun openArtist(c: Context, source: String, id: String, name: String) = c.startActivity(Intent(c, ListActivity::class.java).putExtra("kind", "artist").putExtra("source", source).putExtra("id", id).putExtra("name", name))
        fun openLiked(c: Context) = c.startActivity(Intent(c, ListActivity::class.java).putExtra("kind", "liked").putExtra("name", "Liked songs"))
        fun openPlaylist(c: Context, p: Playlist) = c.startActivity(Intent(c, ListActivity::class.java).putExtra("kind", "playlist").putExtra("source", p.sourceId).putExtra("id", p.id).putExtra("name", p.name)
            .putExtra("playlist", Http.json.encodeToString(Playlist.serializer(), p)))
    }
}
