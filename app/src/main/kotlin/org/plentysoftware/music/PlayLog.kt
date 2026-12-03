package org.plentysoftware.music

import android.content.Context
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import java.io.File
import java.util.Calendar

/**
 * Every song played in Plenty Music, kept only on this phone (one line per play). It's what "Your listening story"
 * and "Most played" smart downloads are worked out from. Songs on the phone count too, not just a server's.
 */
class PlayLog private constructor(context: Context) {
    private val file = File(context.filesDir, "plays.jsonl")
    private val lock = Any()

    @Serializable
    data class Play(val key: String, val title: String, val artist: String, val album: String, val at: Long, val ms: Long, val cover: String? = null, val sourceId: String = "")

    /** Read from the file once, then kept in step with it (the screens ask for plays every time they draw). */
    private var cache: List<Play>? = null

    fun add(t: Track, listenedMs: Long) {
        if (listenedMs < 10_000) return // skips don't count
        val play = Play(t.key, t.title, t.artist, t.album, System.currentTimeMillis(), listenedMs, t.cover, t.sourceId)
        val line = Http.json.encodeToString(Play.serializer(), play)
        synchronized(lock) {
            file.appendText(line + "\n")
            cache = cache?.plus(play)
        }
    }

    fun all(): List<Play> {
        synchronized(lock) {
            cache?.let { return it }
            val list = if (!file.exists()) emptyList() else file.readLines().mapNotNull { runCatching { Http.json.decodeFromString(Play.serializer(), it) }.getOrNull() }
            cache = list
            return list
        }
    }

    /** Brings plays in from a Plenty Music file (Import): only when this phone has none, so nothing is counted twice. */
    fun importIfEmpty(plays: List<Play>): Int {
        synchronized(lock) {
            if (all().isNotEmpty() || plays.isEmpty()) return 0
            val tmp = File(file.path + ".tmp")
            tmp.writeText(plays.joinToString("\n") { Http.json.encodeToString(Play.serializer(), it) } + "\n")
            tmp.renameTo(file)
            cache = plays
            return plays.size
        }
    }

    fun since(ms: Long) = all().filter { it.at >= ms }

    /** Most played songs (by key) since [ms]. */
    fun top(sinceMs: Long, limit: Int): List<Pair<Play, Int>> =
        since(sinceMs).groupBy { it.key }.map { (_, l) -> l.last() to l.size }.sortedByDescending { it.second }.take(limit)

    fun clear() = synchronized(lock) { file.delete(); cache = emptyList() }

    fun export(): String = Http.json.encodeToString(ListSerializer(Play.serializer()), all())

    data class Story(
        val hours: Double, val plays: Int, val songs: Int, val topArtist: String, val topArtistPlays: Int,
        val busiestHour: Int, val hourly: IntArray, val top: List<Pair<Play, Int>>,
    )

    /** "Your listening story" for a period. */
    fun story(sinceMs: Long): Story {
        val plays = since(sinceMs)
        val hourly = IntArray(24)
        val cal = Calendar.getInstance()
        plays.forEach { cal.timeInMillis = it.at; hourly[cal.get(Calendar.HOUR_OF_DAY)]++ }
        val artist = plays.filter { it.artist.isNotBlank() }.groupBy { Match.mainArtist(it.artist) }.maxByOrNull { it.value.size }
        return Story(
            hours = plays.sumOf { it.ms } / 3_600_000.0, plays = plays.size, songs = plays.map { it.key }.distinct().size,
            topArtist = artist?.value?.first()?.artist?.split(',', '&')?.first()?.trim() ?: "", topArtistPlays = artist?.value?.size ?: 0,
            busiestHour = hourly.indices.maxByOrNull { hourly[it] } ?: 0, hourly = hourly, top = plays.groupBy { it.key }.map { (_, l) -> l.last() to l.size }.sortedByDescending { it.second }.take(10),
        )
    }

    companion object {
        @Volatile private var instance: PlayLog? = null
        fun get(context: Context) = instance ?: synchronized(this) { instance ?: PlayLog(context.applicationContext).also { instance = it } }
    }
}
