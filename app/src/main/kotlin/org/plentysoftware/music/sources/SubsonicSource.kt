package org.plentysoftware.music.sources

import org.plentysoftware.music.Account
import org.plentysoftware.music.Album
import org.plentysoftware.music.Artist
import org.plentysoftware.music.Http
import org.plentysoftware.music.LibrarySnapshot
import org.plentysoftware.music.LyricLine
import org.plentysoftware.music.Playlist
import org.plentysoftware.music.SearchResults
import org.plentysoftware.music.Track
import org.plentysoftware.music.a
import org.plentysoftware.music.bool
import org.plentysoftware.music.dbl
import org.plentysoftware.music.int
import org.plentysoftware.music.isoToMs
import org.plentysoftware.music.long
import org.plentysoftware.music.o
import org.plentysoftware.music.obj
import org.plentysoftware.music.str
import kotlinx.serialization.json.JsonObject
import java.security.MessageDigest
import java.security.SecureRandom

/**
 * Navidrome, Gonic, Airsonic, Ampache, Nextcloud Music and any other Subsonic or OpenSubsonic server.
 * Likes are the server's stars, playlists are its playlists, plays are scrobbled to it.
 */
class SubsonicSource(override val account: Account) : Source {
    private var base = account.url.trimEnd('/')
    @Volatile private var openSubsonic = false

    override val caps: Set<Cap> = setOf(Cap.LIKE, Cap.PLAYLISTS, Cap.EDIT_PLAYLISTS, Cap.PUBLIC_PLAYLISTS, Cap.INSTANT_MIX, Cap.LYRICS, Cap.PLAY_REPORTING, Cap.TRANSCODE, Cap.RECENTLY_ADDED, Cap.PLAY_COUNTS)

    private fun auth(): Map<String, Any?> {
        val salt = ByteArray(8).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }
        val token = MessageDigest.getInstance("MD5").digest((account.password + salt).toByteArray()).joinToString("") { "%02x".format(it) }
        return mapOf("u" to account.user, "t" to token, "s" to salt, "v" to "1.16.1", "c" to "PlentyMusic", "f" to "json")
    }

    private fun url(method: String, params: Map<String, Any?> = emptyMap(), b: String = base): String =
        "$b/rest/$method.view?" + Http.query(auth() + params)

    /** Calls the server; [repeat] lets a parameter appear more than once (songId=1&songId=2). */
    private fun call(method: String, params: Map<String, Any?> = emptyMap(), repeat: Pair<String, List<String>>? = null): JsonObject {
        val bases = listOfNotNull(base, account.awayUrl.trimEnd('/').takeIf { it.isNotBlank() && it != base })
        var last: Exception? = null
        for (b in bases) {
            try {
                var u = url(method, params, b)
                repeat?.let { (k, vs) -> vs.forEach { v -> u += "&${Http.enc(k)}=${Http.enc(v)}" } }
                val r = Http.get(u, timeoutMs = 30_000).json().obj().o("subsonic-response")
                base = b
                if (r.str("status") != "ok") {
                    val e = r.o("error")
                    throw Http.HttpException(if (e.int("code") == 40 || e.int("code") == 41) 401 else 400, e.str("message").ifEmpty { "The server said no" })
                }
                if (r.bool("openSubsonic")) openSubsonic = true
                return r!!
            } catch (e: Http.HttpException) {
                throw e
            } catch (e: Exception) {
                last = e
            }
        }
        throw last ?: java.io.IOException("Can't reach the server")
    }

    override fun check() {
        call("ping")
    }

    override fun snapshot(progress: (String) -> Unit): LibrarySnapshot {
        progress("Albums")
        val albums = mutableListOf<Album>()
        var offset = 0
        while (true) {
            val page = call("getAlbumList2", mapOf("type" to "alphabeticalByName", "size" to 500, "offset" to offset)).o("albumList2").a("album").mapNotNull { it.obj() }.map(::album)
            albums += page
            offset += page.size
            if (page.size < 500) break
        }
        progress("Artists")
        val artists = call("getArtists").o("artists").a("index").flatMap { it.obj().a("artist") }.mapNotNull { it.obj() }.map(::artist)
        progress("Playlists")
        val playlists = call("getPlaylists").o("playlists").a("playlist").mapNotNull { it.obj() }.map(::playlist)
        // Every song: search3 with an empty query lists them all on Navidrome and most OpenSubsonic servers; if a
        // server doesn't, the songs come album by album instead.
        val tracks = mutableListOf<Track>()
        try {
            var so = 0
            while (true) {
                val page = call("search3", mapOf("query" to "", "songCount" to 1000, "songOffset" to so, "albumCount" to 0, "artistCount" to 0)).o("searchResult3").a("song").mapNotNull { it.obj() }.map(::track)
                tracks += page
                so += page.size
                progress("Songs (${tracks.size})")
                if (page.size < 1000) break
            }
        } catch (_: Exception) {
            tracks.clear()
        }
        if (tracks.isEmpty() && albums.isNotEmpty()) {
            albums.forEachIndexed { i, al ->
                tracks += runCatching { albumTracks(al) }.getOrDefault(emptyList())
                if (i % 20 == 0) progress("Songs (${tracks.size})")
            }
        }
        return LibrarySnapshot(account.id, System.currentTimeMillis(), albums, artists, playlists, tracks)
    }

    override fun albumTracks(album: Album) = call("getAlbum", mapOf("id" to album.id)).o("album").a("song").mapNotNull { it.obj() }.map(::track)

    override fun artistAlbums(artist: Artist) = call("getArtist", mapOf("id" to artist.id)).o("artist").a("album").mapNotNull { it.obj() }.map(::album)

    override fun playlistTracks(playlist: Playlist) = call("getPlaylist", mapOf("id" to playlist.id)).o("playlist").a("entry").mapNotNull { it.obj() }.mapIndexed { i, o -> track(o).copy(entryId = i.toString()) }

    override fun search(query: String): SearchResults {
        val r = call("search3", mapOf("query" to query, "songCount" to 60, "albumCount" to 20, "artistCount" to 20)).o("searchResult3")
        return SearchResults(r.a("song").mapNotNull { it.obj() }.map(::track), r.a("album").mapNotNull { it.obj() }.map(::album), r.a("artist").mapNotNull { it.obj() }.map(::artist))
    }

    override fun stream(track: Track, maxKbps: Int?): StreamInfo {
        val p = mutableMapOf<String, Any?>("id" to track.id)
        val phonePlays = org.plentysoftware.music.Formats.phonePlays(track.container)
        when {
            maxKbps != null -> { p["maxBitRate"] = maxKbps; p["format"] = "mp3" }
            // WMA, APE, DSD...: the server converts them (Navidrome's highest-quality MP3; it has no lossless converter by default)
            !phonePlays -> { p["maxBitRate"] = 320; p["format"] = "mp3" }
            else -> p["format"] = "raw"
        }
        return StreamInfo(url("stream", p), transcoded = maxKbps != null || !phonePlays)
    }

    override fun coverUrl(cover: String?, size: Int): String? = cover?.takeIf { it.isNotEmpty() }?.let { url("getCoverArt", mapOf("id" to it, "size" to size)) }

    override fun recentlyAddedAlbums(limit: Int) = call("getAlbumList2", mapOf("type" to "newest", "size" to limit)).o("albumList2").a("album").mapNotNull { it.obj() }.map(::album)

    override fun setLiked(track: Track, liked: Boolean) {
        call(if (liked) "star" else "unstar", mapOf("id" to track.id))
    }

    override fun instantMix(track: Track, limit: Int) = call("getSimilarSongs2", mapOf("id" to track.artistId.ifEmpty { track.id }, "count" to limit)).o("similarSongs2").a("song").mapNotNull { it.obj() }.map(::track)
        .ifEmpty { runCatching { call("getSimilarSongs", mapOf("id" to track.id, "count" to limit)).o("similarSongs").a("song").mapNotNull { it.obj() }.map(::track) }.getOrDefault(emptyList()) }

    override fun lyrics(track: Track): List<LyricLine> {
        if (openSubsonic) {
            runCatching {
                val list = call("getLyricsBySongId", mapOf("id" to track.id)).o("lyricsList").a("structuredLyrics")
                val best = list.mapNotNull { it.obj() }.sortedByDescending { it.bool("synced") }.firstOrNull()
                if (best != null) return best.a("line").mapNotNull { it.obj() }.map { LyricLine(if (best.bool("synced")) it.long("start") else null, it.str("value")) }
            }
        }
        return runCatching {
            call("getLyrics", mapOf("artist" to track.artist, "title" to track.title)).o("lyrics").str("value").lines().map { LyricLine(null, it) }.filter { it.text.isNotBlank() }
        }.getOrDefault(emptyList())
    }

    override fun createPlaylist(name: String, tracks: List<Track>): Playlist {
        val r = call("createPlaylist", mapOf("name" to name), "songId" to tracks.map { it.id })
        return r.o("playlist")?.let(::playlist) ?: Playlist(account.id, "", name, tracks.size)
    }

    override fun addToPlaylist(playlist: Playlist, tracks: List<Track>) {
        call("updatePlaylist", mapOf("playlistId" to playlist.id), "songIdToAdd" to tracks.map { it.id })
    }

    override fun removeFromPlaylist(playlist: Playlist, entries: List<Track>) {
        // positions, highest first so earlier ones don't move
        call("updatePlaylist", mapOf("playlistId" to playlist.id), "songIndexToRemove" to entries.mapNotNull { it.entryId.toIntOrNull() }.sortedDescending().map { it.toString() })
    }

    override fun renamePlaylist(playlist: Playlist, name: String) {
        call("updatePlaylist", mapOf("playlistId" to playlist.id, "name" to name))
    }

    override fun deletePlaylist(playlist: Playlist) {
        call("deletePlaylist", mapOf("id" to playlist.id))
    }

    override fun setPublic(playlist: Playlist, public: Boolean) {
        call("updatePlaylist", mapOf("playlistId" to playlist.id, "public" to public))
    }

    override fun reportStart(track: Track) {
        runCatching { call("scrobble", mapOf("id" to track.id, "submission" to false)) }
    }

    override fun reportStop(track: Track, positionMs: Long, finished: Boolean) {
        // a play counts once half the song (or 4 minutes) has been heard, like Last.fm
        if (finished || positionMs >= minOf(track.durationMs / 2, 240_000L)) {
            runCatching { call("scrobble", mapOf("id" to track.id, "submission" to true, "time" to System.currentTimeMillis())) }
        }
    }

    private fun track(o: JsonObject) = Track(
        sourceId = account.id, id = o.str("id"), title = o.str("title"), artist = o.str("artist"), album = o.str("album"),
        albumId = o.str("albumId"), artistId = o.str("artistId"), albumArtist = o.str("displayAlbumArtist").ifEmpty { o.str("artist") },
        durationMs = o.long("duration") * 1000, trackNo = o.int("track"), disc = o.int("discNumber"), year = o.int("year"),
        cover = o.str("coverArt").ifEmpty { null }, isrc = o.a("isrc").firstOrNull()?.let { (it as? kotlinx.serialization.json.JsonPrimitive)?.content } ?: "",
        mbid = o.str("musicBrainzId"), gainDb = o.o("replayGain").dbl("trackGain")?.toFloat(), albumGainDb = o.o("replayGain").dbl("albumGain")?.toFloat(),
        liked = o.str("starred").isNotEmpty(), playCount = o.int("playCount"), added = isoToMs(o.str("created")),
        container = o.str("suffix"), bitrate = o.int("bitRate"), genre = o.str("genre"), explicit = o.str("explicitStatus") == "explicit",
    )

    private fun album(o: JsonObject) = Album(
        sourceId = account.id, id = o.str("id"), title = o.str("name").ifEmpty { o.str("album") }, artist = o.str("artist"), artistId = o.str("artistId"),
        year = o.int("year"), cover = o.str("coverArt").ifEmpty { null }, trackCount = o.int("songCount"), added = isoToMs(o.str("created")),
        mbid = o.str("musicBrainzId"), genre = o.str("genre"),
    )

    private fun artist(o: JsonObject) = Artist(account.id, o.str("id"), o.str("name"), o.str("coverArt").ifEmpty { null }, o.str("musicBrainzId"), o.int("albumCount"))

    private fun playlist(o: JsonObject) = Playlist(account.id, o.str("id"), o.str("name"), o.int("songCount"), o.str("coverArt").ifEmpty { null }, canEdit = true, owner = o.str("owner"), durationMs = o.long("duration") * 1000)
}
