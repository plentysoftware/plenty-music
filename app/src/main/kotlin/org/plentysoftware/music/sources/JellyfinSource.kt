package org.plentysoftware.music.sources

import android.content.Context
import android.provider.Settings
import org.plentysoftware.music.Account
import org.plentysoftware.music.Album
import org.plentysoftware.music.Artist
import org.plentysoftware.music.BuildConfig
import org.plentysoftware.music.Http
import org.plentysoftware.music.LibrarySnapshot
import org.plentysoftware.music.LyricLine
import org.plentysoftware.music.Playlist
import org.plentysoftware.music.PlaylistShare
import org.plentysoftware.music.SearchResults
import org.plentysoftware.music.ServerUser
import org.plentysoftware.music.Track
import org.plentysoftware.music.a
import org.plentysoftware.music.arr
import org.plentysoftware.music.bool
import org.plentysoftware.music.dbl
import org.plentysoftware.music.int
import org.plentysoftware.music.isoToMs
import org.plentysoftware.music.long
import org.plentysoftware.music.o
import org.plentysoftware.music.obj
import org.plentysoftware.music.str
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.JsonPrimitive

/**
 * Jellyfin and Emby. They share most of their API (Jellyfin started as a fork of Emby); where they differ
 * ([emby]) the Emby way is used. Everything is read from and written to the server: likes are its favourites,
 * playlists are its playlists, plays are reported to it.
 */
class JellyfinSource(private val context: Context, override val account: Account) : Source {
    private val emby = account.kind == "emby"
    private var base = account.url.trimEnd('/')

    override val caps: Set<Cap> = buildSet {
        addAll(listOf(Cap.LIKE, Cap.PLAYLISTS, Cap.EDIT_PLAYLISTS, Cap.INSTANT_MIX, Cap.PLAY_REPORTING, Cap.TRANSCODE, Cap.RECENTLY_ADDED, Cap.PLAY_COUNTS))
        if (!emby) { add(Cap.SHARE_PLAYLISTS); add(Cap.LYRICS) }
    }

    private val deviceId: String by lazy {
        "plenty-music-" + (Settings.Secure.getString(context.contentResolver, Settings.Secure.ANDROID_ID) ?: "phone")
    }

    private fun authValue(token: String?) = buildString {
        append("MediaBrowser Client=\"Plenty Music\", Device=\"")
        append(android.os.Build.MODEL.replace("\"", ""))
        append("\", DeviceId=\"").append(deviceId).append("\", Version=\"").append(BuildConfig.VERSION_NAME).append('"')
        if (!token.isNullOrEmpty()) append(", Token=\"").append(token).append('"')
    }

    /** Headers every request (and every song stream) carries. */
    fun headers(token: String? = account.token): Map<String, String> = buildMap {
        put(if (emby) "X-Emby-Authorization" else "Authorization", authValue(token))
        if (!token.isNullOrEmpty()) put(if (emby) "X-Emby-Token" else "X-MediaBrowser-Token", token)
    }

    private fun call(method: String, path: String, body: JsonElement? = null, params: Map<String, Any?> = emptyMap()): JsonElement {
        val q = Http.query(params)
        val bases = listOfNotNull(base, account.awayUrl.trimEnd('/').takeIf { it.isNotBlank() && it != base })
        var last: Exception? = null
        for (b in bases) {
            try {
                val url = b + path + (if (q.isNotEmpty()) (if ('?' in path) "&" else "?") + q else "")
                val bytes = body?.let { Http.json.encodeToString(JsonElement.serializer(), it).toByteArray() }
                val r = Http.request(method, url, headers(), bytes, timeoutMs = 30_000)
                base = b
                return r.json()
            } catch (e: Http.HttpException) {
                throw e
            } catch (e: Exception) {
                last = e
            }
        }
        throw last ?: java.io.IOException("Can't reach the server")
    }

    private fun get(path: String, params: Map<String, Any?> = emptyMap()) = call("GET", path, null, params)

    // Jellyfin 10.9 moved the user into the query; Emby still has it in the path.
    private fun itemsPath() = if (emby) "/Users/${account.userId}/Items" else "/Items"
    private fun userParam(): Map<String, Any?> = if (emby) emptyMap() else mapOf("userId" to account.userId)

    override fun check() {
        get("/System/Info/Public")
        get(if (emby) "/Users/${account.userId}" else "/Users/Me")
    }

    private val trackFields = "Genres,DateCreated,ProviderIds,MediaSources,ParentId,AlbumArtist"

    private fun pagedItems(params: Map<String, Any?>, progress: (Int) -> Unit = {}): List<JsonObject> {
        val all = mutableListOf<JsonObject>()
        var start = 0
        val page = 2000
        while (true) {
            val r = get(itemsPath(), userParam() + params + mapOf("StartIndex" to start, "Limit" to page, "Recursive" to true)).obj()
            val items = r.a("Items").mapNotNull { it.obj() }
            all += items
            progress(all.size)
            val total = r.int("TotalRecordCount")
            start += items.size
            if (items.isEmpty() || start >= total) break
        }
        return all
    }

    override fun snapshot(progress: (String) -> Unit): LibrarySnapshot {
        progress("Albums")
        val albums = pagedItems(mapOf("IncludeItemTypes" to "MusicAlbum", "SortBy" to "SortName", "Fields" to "DateCreated,ProviderIds,ChildCount,Genres")).map(::album)
        progress("Artists")
        val artists = get(if (emby) "/Artists/AlbumArtists" else "/Artists/AlbumArtists", userParam() + mapOf("Fields" to "ProviderIds,DateCreated", "UserId" to account.userId, "Recursive" to true))
            .obj().a("Items").mapNotNull { it.obj() }.map(::artist)
        progress("Playlists")
        val playlists = pagedItems(mapOf("IncludeItemTypes" to "Playlist", "Fields" to "ChildCount,CumulativeRunTimeTicks,MediaType"))
            .filter { it.str("MediaType").let { m -> m.isEmpty() || m == "Audio" } }.map(::playlist)
        val tracks = pagedItems(mapOf("IncludeItemTypes" to "Audio", "SortBy" to "AlbumArtist,Album,ParentIndexNumber,IndexNumber", "Fields" to trackFields, "EnableUserData" to true)) {
            progress("Songs ($it)")
        }.map(::track)
        return LibrarySnapshot(account.id, System.currentTimeMillis(), albums, artists, playlists, tracks)
    }

    override fun albumTracks(album: Album): List<Track> =
        get(itemsPath(), userParam() + mapOf("ParentId" to album.id, "IncludeItemTypes" to "Audio", "Recursive" to true, "SortBy" to "ParentIndexNumber,IndexNumber,SortName", "Fields" to trackFields))
            .obj().a("Items").mapNotNull { it.obj() }.map(::track)

    override fun artistAlbums(artist: Artist): List<Album> =
        get(itemsPath(), userParam() + mapOf("AlbumArtistIds" to artist.id, "IncludeItemTypes" to "MusicAlbum", "Recursive" to true, "SortBy" to "ProductionYear,SortName", "SortOrder" to "Descending", "Fields" to "DateCreated,ProviderIds,ChildCount"))
            .obj().a("Items").mapNotNull { it.obj() }.map(::album)

    override fun playlistTracks(playlist: Playlist): List<Track> {
        val r = if (emby) get("/Playlists/${playlist.id}/Items", mapOf("UserId" to account.userId, "Fields" to trackFields))
        else get("/Playlists/${playlist.id}/Items", mapOf("userId" to account.userId, "Fields" to trackFields))
        return r.obj().a("Items").mapNotNull { it.obj() }.map(::track)
    }

    override fun search(query: String): SearchResults {
        val r = get(itemsPath(), userParam() + mapOf("SearchTerm" to query, "IncludeItemTypes" to "Audio,MusicAlbum,MusicArtist,Playlist", "Recursive" to true, "Limit" to 80, "Fields" to trackFields))
        val items = r.obj().a("Items").mapNotNull { it.obj() }
        return SearchResults(
            tracks = items.filter { it.str("Type") == "Audio" }.map(::track),
            albums = items.filter { it.str("Type") == "MusicAlbum" }.map(::album),
            artists = items.filter { it.str("Type") == "MusicArtist" }.map(::artist),
            playlists = items.filter { it.str("Type") == "Playlist" }.map(::playlist),
        )
    }

    override fun stream(track: Track, maxKbps: Int?): StreamInfo {
        val token = account.token
        val phonePlays = org.plentysoftware.music.Formats.phonePlays(track.container)
        return if (maxKbps == null && phonePlays) {
            StreamInfo("$base/Audio/${track.id}/stream?static=true&api_key=${Http.enc(token)}", headers())
        } else {
            // Either a lower quality was asked for (converted to MP3), or the phone can't open this kind of file
            // (WMA, APE, DSD...): then the server converts it to FLAC, so nothing is lost.
            val lossless = maxKbps == null
            val q = Http.query(mapOf(
                "UserId" to account.userId, "DeviceId" to deviceId, "MaxStreamingBitrate" to (maxKbps ?: 100_000) * 1000,
                "Container" to "opus,mp3,aac,m4a,m4b,flac,webma,webm,wav,ogg,oga,mka,ac3,eac3", "TranscodingContainer" to if (lossless) "flac" else "mp3",
                "TranscodingProtocol" to "http", "AudioCodec" to if (lossless) "flac" else "mp3", "api_key" to token,
            ))
            StreamInfo("$base/Audio/${track.id}/universal?$q", headers(), transcoded = true)
        }
    }

    override fun coverUrl(cover: String?, size: Int): String? {
        if (cover.isNullOrEmpty()) return null
        return "$base/Items/$cover/Images/Primary?fillHeight=$size&fillWidth=$size&quality=90"
    }

    override fun recentlyAddedAlbums(limit: Int): List<Album> =
        get(itemsPath(), userParam() + mapOf("IncludeItemTypes" to "MusicAlbum", "Recursive" to true, "SortBy" to "DateCreated", "SortOrder" to "Descending", "Limit" to limit, "Fields" to "DateCreated,ProviderIds,ChildCount"))
            .obj().a("Items").mapNotNull { it.obj() }.map(::album)

    override fun setLiked(track: Track, liked: Boolean) {
        val path = if (emby) "/Users/${account.userId}/FavoriteItems/${track.id}" else "/UserFavoriteItems/${track.id}"
        call(if (liked) "POST" else "DELETE", path, null, if (emby) emptyMap() else mapOf("userId" to account.userId))
    }

    override fun instantMix(track: Track, limit: Int): List<Track> =
        get("/Items/${track.id}/InstantMix", mapOf("UserId" to account.userId, "Limit" to limit, "Fields" to trackFields)).obj().a("Items").mapNotNull { it.obj() }.map(::track)

    override fun lyrics(track: Track): List<LyricLine> {
        if (emby) return emptyList()
        return try {
            get("/Audio/${track.id}/Lyrics").obj().a("Lyrics").mapNotNull { it.obj() }.map {
                val start = it["Start"]?.let { s -> (s as? JsonPrimitive)?.content?.toLongOrNull() }
                LyricLine(start?.div(10_000), it.str("Text"))
            }
        } catch (_: Http.HttpException) {
            emptyList()
        }
    }

    override fun createPlaylist(name: String, tracks: List<Track>): Playlist {
        val r = if (emby) {
            call("POST", "/Playlists", null, mapOf("Name" to name, "Ids" to tracks.joinToString(",") { it.id }, "UserId" to account.userId, "MediaType" to "Audio"))
        } else {
            call("POST", "/Playlists", buildJsonObject {
                put("Name", name); put("UserId", account.userId); put("MediaType", "Audio"); put("IsPublic", false)
                put("Ids", buildJsonArray { tracks.forEach { add(JsonPrimitive(it.id)) } })
            })
        }
        return Playlist(account.id, r.obj().str("Id"), name, tracks.size)
    }

    override fun addToPlaylist(playlist: Playlist, tracks: List<Track>) {
        tracks.chunked(100).forEach { chunk ->
            call("POST", "/Playlists/${playlist.id}/Items", null, mapOf((if (emby) "Ids" else "ids") to chunk.joinToString(",") { it.id }, (if (emby) "UserId" else "userId") to account.userId))
        }
    }

    override fun removeFromPlaylist(playlist: Playlist, entries: List<Track>) {
        val ids = entries.map { it.entryId.ifEmpty { it.id } }
        ids.chunked(100).forEach { chunk -> call("DELETE", "/Playlists/${playlist.id}/Items", null, mapOf((if (emby) "EntryIds" else "entryIds") to chunk.joinToString(","))) }
    }

    override fun renamePlaylist(playlist: Playlist, name: String) {
        if (emby) throw UnsupportedOperationException()
        call("POST", "/Playlists/${playlist.id}", buildJsonObject { put("Name", name) })
    }

    override fun deletePlaylist(playlist: Playlist) {
        call("DELETE", "/Items/${playlist.id}")
    }

    override fun users(): List<ServerUser> {
        val list = try {
            get("/Users").arr()
        } catch (_: Http.HttpException) {
            get("/Users/Public").arr()
        }
        return list.mapNotNull { it.obj() }.map { ServerUser(it.str("Id"), it.str("Name")) }.filter { it.id != account.userId }
    }

    override fun shares(playlist: Playlist): List<PlaylistShare> = try {
        get("/Playlists/${playlist.id}/Users").arr().mapNotNull { it.obj() }.map { PlaylistShare(it.str("UserId"), it.bool("CanEdit")) }
    } catch (_: Http.HttpException) {
        emptyList()
    }

    override fun setShare(playlist: Playlist, userId: String, share: PlaylistShare?) {
        if (share == null) call("DELETE", "/Playlists/${playlist.id}/Users/$userId")
        else call("POST", "/Playlists/${playlist.id}/Users/$userId", buildJsonObject { put("CanEdit", share.canEdit) })
    }

    // Plays show up in Jellyfin's dashboard and count towards its play counts, like in any Jellyfin app.
    private fun progressBody(track: Track, positionMs: Long, paused: Boolean = false) = buildJsonObject {
        put("ItemId", track.id); put("PositionTicks", positionMs * 10_000); put("IsPaused", paused)
        put("PlayMethod", "DirectPlay"); put("CanSeek", true)
    }

    override fun reportStart(track: Track) {
        runCatching { call("POST", "/Sessions/Playing", progressBody(track, 0)) }
    }

    override fun reportProgress(track: Track, positionMs: Long, paused: Boolean) {
        runCatching { call("POST", "/Sessions/Playing/Progress", progressBody(track, positionMs, paused)) }
    }

    override fun reportStop(track: Track, positionMs: Long, finished: Boolean) {
        runCatching { call("POST", "/Sessions/Playing/Stopped", progressBody(track, positionMs)) }
    }

    // --- reading Jellyfin's items ---

    private fun ticksToMs(o: JsonObject?, key: String) = o.long(key) / 10_000

    private fun cover(o: JsonObject): String? {
        val tags = o.o("ImageTags")
        return when {
            tags?.containsKey("Primary") == true -> o.str("Id")
            o.str("AlbumPrimaryImageTag").isNotEmpty() -> o.str("AlbumId")
            o.str("ParentPrimaryImageItemId").isNotEmpty() -> o.str("ParentPrimaryImageItemId")
            else -> null
        }
    }

    fun track(o: JsonObject): Track {
        val artists = o.a("Artists").mapNotNull { (it as? JsonPrimitive)?.content }
        val provider = o.o("ProviderIds")
        val media = o.a("MediaSources").firstOrNull()?.obj()
        return Track(
            sourceId = account.id, id = o.str("Id"), title = o.str("Name"),
            artist = artists.joinToString(", ").ifEmpty { o.str("AlbumArtist") },
            album = o.str("Album"), albumId = o.str("AlbumId"),
            artistId = o.a("AlbumArtists").firstOrNull()?.obj().str("Id").ifEmpty { o.a("ArtistItems").firstOrNull()?.obj().str("Id") },
            albumArtist = o.str("AlbumArtist"),
            durationMs = ticksToMs(o, "RunTimeTicks"), trackNo = o.int("IndexNumber"), disc = o.int("ParentIndexNumber"),
            year = o.int("ProductionYear"), cover = cover(o),
            isrc = provider.str("ISRC"), mbid = provider.str("MusicBrainzTrack").ifEmpty { provider.str("MusicBrainzRecording") },
            gainDb = o.dbl("NormalizationGain")?.toFloat(),
            liked = o.o("UserData").bool("IsFavorite"), playCount = o.o("UserData").int("PlayCount"),
            added = isoToMs(o.str("DateCreated")), container = media.str("Container").ifEmpty { o.str("Container") },
            bitrate = (media.long("Bitrate") / 1000).toInt(), genre = o.a("Genres").firstOrNull()?.let { (it as? JsonPrimitive)?.content } ?: "",
            entryId = o.str("PlaylistItemId"),
        )
    }

    private fun album(o: JsonObject) = Album(
        sourceId = account.id, id = o.str("Id"), title = o.str("Name"), artist = o.str("AlbumArtist").ifEmpty { o.a("Artists").firstOrNull()?.let { (it as? JsonPrimitive)?.content } ?: "" },
        artistId = o.a("AlbumArtists").firstOrNull()?.obj().str("Id"), year = o.int("ProductionYear"), cover = cover(o),
        trackCount = o.int("ChildCount"), added = isoToMs(o.str("DateCreated")),
        mbid = o.o("ProviderIds").str("MusicBrainzReleaseGroup").ifEmpty { o.o("ProviderIds").str("MusicBrainzAlbum") },
        genre = o.a("Genres").firstOrNull()?.let { (it as? JsonPrimitive)?.content } ?: "",
    )

    private fun artist(o: JsonObject) = Artist(
        sourceId = account.id, id = o.str("Id"), name = o.str("Name"), image = cover(o),
        mbid = o.o("ProviderIds").str("MusicBrainzArtist"), added = isoToMs(o.str("DateCreated")),
    )

    private fun playlist(o: JsonObject) = Playlist(
        sourceId = account.id, id = o.str("Id"), name = o.str("Name"), trackCount = o.int("ChildCount"), cover = cover(o),
        durationMs = ticksToMs(o, "CumulativeRunTimeTicks"),
    )

    companion object {
        /** Signs in with a user name and password; returns the account with its token and user id filled in. */
        fun signIn(context: Context, kind: String, url: String, user: String, password: String, name: String): Account {
            val draft = Account(id = java.util.UUID.randomUUID().toString(), kind = kind, name = name, url = url.trimEnd('/'), user = user)
            val s = JellyfinSource(context, draft)
            val info = Http.get("${draft.url}/System/Info/Public", timeoutMs = 10_000).json().obj()
            val r = Http.request("POST", "${draft.url}/Users/AuthenticateByName", s.headers(null),
                Http.json.encodeToString(JsonElement.serializer(), buildJsonObject { put("Username", user); put("Pw", password) }).toByteArray()).json().obj()
            return draft.copy(token = r.str("AccessToken"), userId = r.o("User").str("Id"), serverName = info.str("ServerName"))
        }

        /** Jellyfin Quick Connect: shows a code to approve in another signed-in Jellyfin app, then signs in. */
        fun quickConnectStart(context: Context, url: String): Pair<String, String> {
            val s = JellyfinSource(context, Account("", "jellyfin", "", url.trimEnd('/')))
            val r = Http.request("POST", "${url.trimEnd('/')}/QuickConnect/Initiate", s.headers(null)).json().obj()
            return r.str("Secret") to r.str("Code")
        }

        fun quickConnectFinish(context: Context, url: String, secret: String, name: String): Account? {
            val base = url.trimEnd('/')
            val s = JellyfinSource(context, Account("", "jellyfin", "", base))
            val state = Http.get("$base/QuickConnect/Connect?secret=${Http.enc(secret)}", s.headers(null)).json().obj()
            if (!state.bool("Authenticated")) return null
            val r = Http.request("POST", "$base/Users/AuthenticateWithQuickConnect", s.headers(null),
                Http.json.encodeToString(JsonElement.serializer(), buildJsonObject { put("Secret", secret) }).toByteArray()).json().obj()
            val info = runCatching { Http.get("$base/System/Info/Public").json().obj() }.getOrNull()
            return Account(java.util.UUID.randomUUID().toString(), "jellyfin", name, base, r.o("User").str("Name"), r.str("AccessToken"), r.o("User").str("Id"), serverName = info.str("ServerName"))
        }
    }
}
