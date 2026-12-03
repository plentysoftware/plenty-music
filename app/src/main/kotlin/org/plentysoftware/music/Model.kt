package org.plentysoftware.music

import kotlinx.serialization.Serializable

/** One music source the person has added: a server, a network folder, or this phone. */
@Serializable
data class Account(
    val id: String,
    /** jellyfin, emby, subsonic, webdav, smb or local */
    val kind: String,
    val name: String,
    val url: String = "",
    val user: String = "",
    /** Jellyfin/Emby access token. Never shown. */
    val token: String = "",
    val userId: String = "",
    /** Subsonic, WebDAV and SMB need the password itself (Subsonic hashes it with a fresh salt each time). */
    val password: String = "",
    /** A second address, used when the first can't be reached (at home / away from home). */
    val awayUrl: String = "",
    /** SMB share and folder, WebDAV folder. */
    val path: String = "",
    val enabled: Boolean = true,
    val serverName: String = "",
)

/** Everything a song needs to be shown, played, downloaded and matched. Ids are the source's own. */
@Serializable
data class Track(
    val sourceId: String,
    val id: String,
    val title: String,
    val artist: String = "",
    val album: String = "",
    val albumId: String = "",
    val artistId: String = "",
    val albumArtist: String = "",
    val durationMs: Long = 0,
    val trackNo: Int = 0,
    val disc: Int = 0,
    val year: Int = 0,
    val cover: String? = null,
    val isrc: String = "",
    val mbid: String = "",
    /** Volume levelling from the server, in dB (Jellyfin's NormalizationGain, ReplayGain tags). */
    val gainDb: Float? = null,
    val albumGainDb: Float? = null,
    val liked: Boolean = false,
    val playCount: Int = 0,
    val added: Long = 0,
    /** For songs on the phone or in a folder: where the file is. */
    val location: String = "",
    val container: String = "",
    val bitrate: Int = 0,
    val genre: String = "",
    /** Playlists: the id of this entry in the playlist (Jellyfin needs it to remove one copy of a song). */
    val entryId: String = "",
    val explicit: Boolean = false,
) {
    val key get() = "$sourceId|$id"
}

@Serializable
data class Album(
    val sourceId: String,
    val id: String,
    val title: String,
    val artist: String = "",
    val artistId: String = "",
    val year: Int = 0,
    val cover: String? = null,
    val trackCount: Int = 0,
    val added: Long = 0,
    val mbid: String = "",
    val genre: String = "",
) {
    val key get() = "$sourceId|$id"
}

@Serializable
data class Artist(
    val sourceId: String,
    val id: String,
    val name: String,
    val image: String? = null,
    val mbid: String = "",
    val albumCount: Int = 0,
    val added: Long = 0,
) {
    val key get() = "$sourceId|$id"
}

@Serializable
data class Playlist(
    val sourceId: String,
    val id: String,
    val name: String,
    val trackCount: Int = 0,
    val cover: String? = null,
    val canEdit: Boolean = true,
    val owner: String = "",
    val durationMs: Long = 0,
) {
    val key get() = "$sourceId|$id"
}

/** A whole library from one source, kept on the phone so it opens instantly and works offline. */
@Serializable
data class LibrarySnapshot(
    val sourceId: String,
    val at: Long = 0,
    val albums: List<Album> = emptyList(),
    val artists: List<Artist> = emptyList(),
    val playlists: List<Playlist> = emptyList(),
    val tracks: List<Track> = emptyList(),
)

/** Somebody on the server who a playlist can be shared with. */
data class ServerUser(val id: String, val name: String)

/** Who a playlist is shared with, and whether they can change it. */
data class PlaylistShare(val userId: String, val canEdit: Boolean)

data class SearchResults(
    val tracks: List<Track> = emptyList(),
    val albums: List<Album> = emptyList(),
    val artists: List<Artist> = emptyList(),
    val playlists: List<Playlist> = emptyList(),
)

data class LyricLine(val startMs: Long?, val text: String)
