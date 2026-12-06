package org.plentysoftware.music

import android.app.Activity
import android.content.Context
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

/** Something pinned to the top of Home and Library: an album, an artist, a playlist or Liked songs. */
@Serializable
data class Pin(
    /** album, artist, playlist or liked */
    val kind: String,
    val sourceId: String = "",
    val id: String = "",
    val name: String,
    val cover: String? = null,
) {
    val key get() = "$kind|$sourceId|$id"
}

/** Pins live in Plenty Music's settings, so they're in "Move your data", backups and Plenty Connect's copy. */
object Pins {
    const val MAX = 12
    private const val PREF = "pins"

    private fun prefs(c: Context) = c.applicationContext.getSharedPreferences(MusicPrefs.FILE, Context.MODE_PRIVATE)

    fun all(c: Context): List<Pin> = runCatching {
        Http.json.decodeFromString(ListSerializer(Pin.serializer()), prefs(c).getString(PREF, null) ?: "[]")
    }.getOrDefault(emptyList())

    private fun save(c: Context, list: List<Pin>) {
        prefs(c).edit().putString(PREF, Http.json.encodeToString(ListSerializer(Pin.serializer()), list.take(MAX))).apply()
        // to your other phone too, if it's paired
        org.plentysoftware.sync.PlentySync.soon(c)
    }

    /** Pins from your other phone (Sync with your other phone): they take the place of these. */
    fun replace(c: Context, list: List<Pin>) =
        prefs(c).edit().putString(PREF, Http.json.encodeToString(ListSerializer(Pin.serializer()), list.filter { it.name.length <= 300 && it.kind in KINDS }.take(MAX))).apply()

    private val KINDS = setOf("album", "artist", "playlist", "liked")

    fun isPinned(c: Context, p: Pin) = all(c).any { it.key == p.key }

    /** Pins or unpins; false when there's no room left. */
    fun toggle(c: Context, p: Pin): Boolean {
        val list = all(c)
        if (list.any { it.key == p.key }) { save(c, list.filterNot { it.key == p.key }); return true }
        if (list.size >= MAX) return false
        save(c, listOf(p) + list)
        return true
    }

    fun remove(c: Context, p: Pin) = save(c, all(c).filterNot { it.key == p.key })

    fun move(c: Context, p: Pin, up: Boolean) {
        val list = all(c).toMutableList()
        val i = list.indexOfFirst { it.key == p.key }
        val j = if (up) i - 1 else i + 1
        if (i < 0 || j !in list.indices) return
        list[i] = list[j].also { list[j] = list[i] }
        save(c, list)
    }

    /** A pin whose source was removed shows nothing. */
    fun usable(c: Context, p: Pin) = p.kind == "liked" || Library.get(c).account(p.sourceId)?.enabled == true

    @androidx.media3.common.util.UnstableApi
    fun open(a: Activity, p: Pin) {
        val lib = Library.get(a)
        when (p.kind) {
            "liked" -> ListActivity.openLiked(a)
            "album" -> ListActivity.openAlbum(a, p.sourceId, p.id, p.name)
            "artist" -> ListActivity.openArtist(a, p.sourceId, p.id, p.name)
            "playlist" -> ListActivity.openPlaylist(a, lib.merged().playlists.firstOrNull { it.sourceId == p.sourceId && it.id == p.id }
                ?: lib.snapshotOf(p.sourceId).playlists.firstOrNull { it.id == p.id } ?: Playlist(p.sourceId, p.id, p.name, cover = p.cover))
        }
    }
}

/** What Home shows, in which order; and which tab opens first. Changed in Settings › Home and Library. */
object HomeLayout {
    data class Section(val id: String, val name: String, val about: String)

    val SECTIONS = listOf(
        Section("pinned", "Pinned", "Albums, artists and playlists you pinned"),
        Section("jump", "Jump back in", "Liked songs and albums you played lately"),
        Section("mixes", "Mixes for you", "Shuffled mixes made from your own library"),
        Section("added", "Recently added", "New albums in your library"),
        Section("played", "Recently played", "The songs you played last"),
        Section("carry", "Carry on", "Pick up where you left off on another phone or tablet"),
    )

    val TABS = listOf("home" to "Home", "search" to "Search", "library" to "Library", "discover" to "Discover")

    private fun prefs(c: Context) = c.applicationContext.getSharedPreferences(MusicPrefs.FILE, Context.MODE_PRIVATE)

    /** Every section, in the person's order, with whether it shows. New sections join at the end, switched on. */
    fun sections(c: Context): List<Pair<Section, Boolean>> {
        val saved = (prefs(c).getString("home_sections", null) ?: "").split(',').mapNotNull { e ->
            val (id, on) = e.split(':').let { (it.getOrNull(0) ?: "") to (it.getOrNull(1) != "0") }
            SECTIONS.firstOrNull { it.id == id }?.let { it to on }
        }
        return saved + SECTIONS.filter { s -> saved.none { it.first.id == s.id } }.map { it to true }
    }

    private fun save(c: Context, list: List<Pair<Section, Boolean>>) =
        prefs(c).edit().putString("home_sections", list.joinToString(",") { "${it.first.id}:${if (it.second) 1 else 0}" }).apply()

    fun shown(c: Context) = sections(c).filter { it.second }.map { it.first.id }

    fun set(c: Context, id: String, on: Boolean) = save(c, sections(c).map { if (it.first.id == id) it.first to on else it })

    fun move(c: Context, id: String, up: Boolean) {
        val list = sections(c).toMutableList()
        val i = list.indexOfFirst { it.first.id == id }
        val j = if (up) i - 1 else i + 1
        if (i < 0 || j !in list.indices) return
        list[i] = list[j].also { list[j] = list[i] }
        save(c, list)
    }

    fun reset(c: Context) = prefs(c).edit().remove("home_sections").remove("start_tab").remove("library_top").apply()

    var Context.startTab: String
        get() = prefs(this).getString("start_tab", "home") ?: "home"
        set(v) { prefs(this).edit().putString("start_tab", v).apply() }

    /** Pinned and Recently played rows at the top of Library. */
    var Context.libraryTop: Boolean
        get() = prefs(this).getBoolean("library_top", true)
        set(v) { prefs(this).edit().putBoolean("library_top", v).apply() }
}
