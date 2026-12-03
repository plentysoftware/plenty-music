package org.plentysoftware.music

import android.app.Activity
import android.content.Context
import org.plentysoftware.music.connect.MusicConnect
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.choose
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.io.File
import java.time.LocalDate

/**
 * New releases from the artists you play most, from MusicBrainz (free and open; no account, no key). Checked at most
 * twice a day, one artist a second as MusicBrainz asks.
 */
object Discover {
    @Serializable
    data class Release(val title: String, val artist: String, val type: String, val date: String, val mbid: String, val cover: String? = null)

    private fun file(c: Context) = File(c.filesDir, "new_releases.json")

    fun cached(c: Context): List<Release>? {
        val f = file(c)
        if (!f.exists() || System.currentTimeMillis() - f.lastModified() > 12 * 3600_000L) return null
        return runCatching { Http.json.decodeFromString(ListSerializer(Release.serializer()), f.readText()) }.getOrNull()
    }

    private val running = java.util.concurrent.atomic.AtomicBoolean(false)
    /** When MusicBrainz last couldn't be reached: not asked again for 15 minutes. */
    @Volatile var failedAt = 0L
        private set

    val isRefreshing get() = running.get()

    /** Refreshes unless a refresh is already going, or the last one couldn't reach MusicBrainz a moment ago. */
    fun refresh(c: Context) {
        if (System.currentTimeMillis() - failedAt < 15 * 60_000L) return
        if (!running.compareAndSet(false, true)) return
        try { refreshNow(c) } finally { running.set(false) }
    }

    private fun refreshNow(c: Context) {
        val lib = Library.get(c)
        val m = lib.merged()
        val plays = PlayLog.get(c).since(System.currentTimeMillis() - 180L * 86_400_000).groupBy { Match.mainArtist(it.artist) }.mapValues { it.value.size }
        val artists = m.artists.filter { it.mbid.isNotEmpty() }
            .sortedByDescending { (plays[Match.norm(it.name)] ?: 0) * 10 + it.albumCount + m.tracks.count { t -> t.liked && Match.mainArtist(t.artist) == Match.norm(it.name) } * 5 }
            .distinctBy { it.mbid }.take(25)
        val since = LocalDate.now().minusDays(90).toString()
        val out = mutableListOf<Release>()
        var reached = artists.isEmpty()
        for (a in artists) {
            try {
                val r = Http.get("https://musicbrainz.org/ws/2/release-group?artist=${a.mbid}&type=album|ep|single&fmt=json&limit=50", timeoutMs = 15_000).json().obj()
                reached = true
                r.a("release-groups").mapNotNull { it.obj() }.forEach { g ->
                    val date = g.str("first-release-date")
                    if (date.length >= 7 && date >= since && g.a("secondary-types").isEmpty()) {
                        out += Release(g.str("title"), a.name, g.str("primary-type").ifEmpty { "Album" }, date, g.str("id"),
                            "https://coverartarchive.org/release-group/${g.str("id")}/front-250")
                    }
                }
            } catch (_: Exception) {
            }
            Thread.sleep(1100)
        }
        if (!reached) { failedAt = System.currentTimeMillis(); return }
        failedAt = 0
        val sorted = out.distinctBy { it.mbid }.sortedByDescending { it.date }
        file(c).writeText(Http.json.encodeToString(ListSerializer(Release.serializer()), sorted))
    }

    fun whenText(date: String): String = try {
        val d = LocalDate.parse(if (date.length == 7) "$date-01" else date)
        val today = LocalDate.now()
        when {
            d.isAfter(today) -> "out ${d.dayOfMonth} ${d.month.name.lowercase().replaceFirstChar { it.uppercase() }.take(3)}"
            d == today -> "out today"
            d.isAfter(today.minusDays(7)) -> "this week"
            else -> "${d.dayOfMonth} ${d.month.name.lowercase().replaceFirstChar { it.uppercase() }.take(3)}"
        }
    } catch (_: Exception) {
        date
    }
}

/** Asking the household's Lidarr (through Plenty Connect) for music that isn't in the library yet. */
object Requests {
    /**
     * Offers what can be asked for: this song (its single, else its album), the album, and everything by the artist
     * when the server allows it.
     */
    fun ask(a: Activity, title: String, artist: String, album: String, albumOnly: Boolean = false, isrc: String = "") {
        a.toast("Checking what your server allows…")
        ensureBackgroundThread {
            val c = MusicConnect.config(a)
            a.runOnUiThread {
                if (c == null) {
                    PlentyDialogs.show(a, "Requests need Plenty Connect", "Requests go through your household's Plenty Connect server, which asks Lidarr for you. Join one from Settings › Plenty Connect.", "OK", {})
                    return@runOnUiThread
                }
                if (!c.requests) {
                    PlentyDialogs.show(a, "Requests aren't set up", c.why ?: "Your Plenty Connect server doesn't have Lidarr connected yet. An admin can add it on the server's Music tab.", "OK", {})
                    return@runOnUiThread
                }
                val choices = mutableListOf<PlentyChoice>()
                if (!albumOnly) choices += PlentyChoice("This song", "Gets its single if there is one, otherwise the album it's on (Lidarr gets whole releases, not single songs)") { send(a, "song", title, artist, album, isrc) }
                if (album.isNotBlank()) choices += PlentyChoice(if (albumOnly) "Request $title" else "The album: $album") { send(a, "album", title, artist, album, isrc) }
                choices += if (c.wholeArtist) PlentyChoice("Everything by $artist", "Every studio album, plus new ones as they come out") { send(a, "artist", title, artist, album, isrc) }
                else PlentyChoice("Everything by $artist (not allowed)", "Your server's Lidarr isn't set up to get whole artists, or an admin turned it off.") {}
                PlentyDialogs.choose(a, "Request", "$title · $artist" + if (c.approval) "\nAn admin approves requests first." else "", choices)
            }
        }
    }

    private fun send(a: Activity, kind: String, title: String, artist: String, album: String, isrc: String) {
        ensureBackgroundThread {
            val r = MusicConnect.request(a, kind, title, artist, album, isrc)
            a.runOnUiThread { a.toast(r.message) }
        }
    }
}
