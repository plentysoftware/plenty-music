package org.plentysoftware.music

import java.text.Normalizer

/**
 * Deciding whether two songs are the same song: for merging sources, for Listen ("is it in my library?") and for
 * playlist import. Exact ids first (ISRC, MusicBrainz), then title, artist and length, with a score so a near miss
 * can be shown for checking instead of being guessed.
 */
object Match {
    private val brackets = Regex("[\\(\\[][^\\)\\]]*[\\)\\]]")
    private val feat = Regex("\\b(feat\\.?|ft\\.?|featuring|with)\\b.*$")
    private val extra = Regex("\\s+-\\s+(remaster(ed)?|\\d{4} remaster(ed)?|single version|radio edit|mono|stereo|live|edit|version).*$")
    private val nonWord = Regex("[^\\p{L}\\p{N} ]+")
    private val spaces = Regex("\\s+")

    /** Lower case, no accents, no punctuation, single spaces. */
    fun norm(s: String): String {
        val noAccents = Normalizer.normalize(s.lowercase(), Normalizer.Form.NFD).replace(Regex("\\p{M}+"), "")
        return noAccents.replace("&", " and ").replace(nonWord, " ").replace(spaces, " ").trim()
    }

    /** The title without "(Remastered 2011)", "- Radio Edit", "feat. X". */
    fun coreTitle(s: String) = norm(s.lowercase().replace(brackets, " ").replace(extra, "").replace(feat, ""))

    /** The main artist: "A feat. B", "A & B", "A, B" -> "a" */
    fun mainArtist(s: String) = norm(s.lowercase().replace(feat, "").split(',', ';', '/', '&', '×').first())

    fun key(artist: String, title: String) = mainArtist(artist) + "|" + coreTitle(title)

    /** Sorting that ignores "The" and case. */
    fun sortKey(s: String) = norm(s).removePrefix("the ").removePrefix("a ")

    enum class Level { EXACT, CLOSE, UNSURE, NONE }

    data class Result(val track: Track?, val level: Level, val score: Double, val why: String)

    /** Something to find (from a playlist file, Listen, or another app). */
    data class Wanted(val title: String, val artist: String, val album: String = "", val durationMs: Long = 0, val isrc: String = "", val mbid: String = "")

    /** Builds an index once, so matching a whole playlist against a big library stays quick. */
    class Index(tracks: List<Track>) {
        private val byIsrc = tracks.filter { it.isrc.isNotEmpty() }.groupBy { it.isrc.uppercase() }
        private val byMbid = tracks.filter { it.mbid.isNotEmpty() }.groupBy { it.mbid.lowercase() }
        private val byTitle = tracks.groupBy { coreTitle(it.title) }

        fun find(w: Wanted): Result {
            if (w.isrc.isNotEmpty()) byIsrc[w.isrc.uppercase()]?.firstOrNull()?.let { return Result(it, Level.EXACT, 1.0, "Same ISRC") }
            if (w.mbid.isNotEmpty()) byMbid[w.mbid.lowercase()]?.firstOrNull()?.let { return Result(it, Level.EXACT, 1.0, "Same MusicBrainz ID") }
            val title = coreTitle(w.title)
            val candidates = (byTitle[title] ?: emptyList()).ifEmpty {
                // titles that start the same ("Song" vs "Song (Live)") or are a word apart
                byTitle.entries.filter { (t, _) -> t.isNotEmpty() && (t.startsWith(title) || title.startsWith(t)) && kotlin.math.abs(t.length - title.length) <= 12 }.flatMap { it.value }.take(50)
            }
            var best: Result = Result(null, Level.NONE, 0.0, "Not found")
            for (c in candidates) {
                val s = score(w, c)
                if (s > best.score) best = Result(c, levelFor(s), s, explain(w, c))
            }
            return best
        }
    }

    fun score(w: Wanted, t: Track): Double {
        val titleSame = coreTitle(w.title) == coreTitle(t.title)
        val titleExact = norm(w.title) == norm(t.title)
        val artistW = mainArtist(w.artist)
        val artistT = mainArtist(t.artist.ifEmpty { t.albumArtist })
        val artistSame = artistW.isNotEmpty() && (artistW == artistT || norm(t.artist).contains(artistW) || artistT.contains(artistW))
        var s = 0.0
        s += when { titleExact -> 0.45; titleSame -> 0.38; else -> 0.2 }
        s += if (artistSame) 0.35 else if (artistW.isEmpty()) 0.1 else 0.0
        if (w.album.isNotEmpty() && norm(w.album) == norm(t.album)) s += 0.1
        if (w.durationMs > 0 && t.durationMs > 0) {
            val diff = kotlin.math.abs(w.durationMs - t.durationMs)
            s += when { diff <= 3_000 -> 0.1; diff <= 10_000 -> 0.05; diff > 30_000 -> -0.15; else -> 0.0 }
        } else s += 0.05
        return s.coerceIn(0.0, 1.0)
    }

    fun levelFor(score: Double) = when {
        score >= 0.88 -> Level.EXACT
        score >= 0.7 -> Level.CLOSE
        score >= 0.5 -> Level.UNSURE
        else -> Level.NONE
    }

    private fun explain(w: Wanted, t: Track): String {
        val parts = mutableListOf<String>()
        if (norm(w.title) != norm(t.title)) parts += t.title
        if (mainArtist(w.artist) != mainArtist(t.artist)) parts += "by ${t.artist}"
        if (w.durationMs > 0 && t.durationMs > 0 && kotlin.math.abs(w.durationMs - t.durationMs) > 3_000) parts += "${mmss(t.durationMs)} vs ${mmss(w.durationMs)}"
        return if (parts.isEmpty()) "Same title, artist and length" else parts.joinToString(" · ")
    }

    fun mmss(ms: Long): String {
        val s = ms / 1000
        return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, (s / 60) % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
    }
}
