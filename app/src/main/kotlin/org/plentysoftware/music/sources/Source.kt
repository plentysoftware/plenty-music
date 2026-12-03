package org.plentysoftware.music.sources

import android.content.Context
import org.plentysoftware.music.Account
import org.plentysoftware.music.Album
import org.plentysoftware.music.Artist
import org.plentysoftware.music.LibrarySnapshot
import org.plentysoftware.music.LyricLine
import org.plentysoftware.music.Playlist
import org.plentysoftware.music.PlaylistShare
import org.plentysoftware.music.SearchResults
import org.plentysoftware.music.ServerUser
import org.plentysoftware.music.Track

/** What a source can do. The app only offers what the source can really do, and says why when it can't. */
enum class Cap {
    LIKE, PLAYLISTS, EDIT_PLAYLISTS, SHARE_PLAYLISTS, PUBLIC_PLAYLISTS, INSTANT_MIX, LYRICS, PLAY_REPORTING, TRANSCODE, RECENTLY_ADDED, PLAY_COUNTS,
}

/** How a song should be streamed. */
data class StreamInfo(val url: String, val headers: Map<String, String> = emptyMap(), val transcoded: Boolean = false)

/**
 * One place music comes from. Everything is read from (and written to) the source itself, so a playlist made
 * here is the same playlist in the Jellyfin app, a like here is a favourite there, and so on.
 *
 * All calls block: run them off the main thread.
 */
interface Source {
    val account: Account
    val caps: Set<Cap>

    /** Checks the address and sign-in still work. Throws with a readable message if not. */
    fun check()

    /** The whole library, for the phone's copy (albums, artists, playlists and every song). */
    fun snapshot(progress: (String) -> Unit = {}): LibrarySnapshot

    fun albumTracks(album: Album): List<Track>
    fun artistAlbums(artist: Artist): List<Album>
    fun playlistTracks(playlist: Playlist): List<Track>
    fun search(query: String): SearchResults
    fun stream(track: Track, maxKbps: Int?): StreamInfo
    /** The full-size picture for a cover id (or null when the source has none). */
    fun coverUrl(cover: String?, size: Int): String? = cover

    fun recentlyAddedAlbums(limit: Int = 30): List<Album> = emptyList()
    fun setLiked(track: Track, liked: Boolean) {}
    fun instantMix(track: Track, limit: Int = 60): List<Track> = emptyList()
    fun lyrics(track: Track): List<LyricLine> = emptyList()

    fun createPlaylist(name: String, tracks: List<Track>): Playlist = throw UnsupportedOperationException()
    fun addToPlaylist(playlist: Playlist, tracks: List<Track>) { throw UnsupportedOperationException() }
    fun removeFromPlaylist(playlist: Playlist, entries: List<Track>) { throw UnsupportedOperationException() }
    fun renamePlaylist(playlist: Playlist, name: String) { throw UnsupportedOperationException() }
    fun deletePlaylist(playlist: Playlist) { throw UnsupportedOperationException() }

    fun users(): List<ServerUser> = emptyList()
    fun shares(playlist: Playlist): List<PlaylistShare> = emptyList()
    fun setShare(playlist: Playlist, userId: String, share: PlaylistShare?) { throw UnsupportedOperationException() }
    fun setPublic(playlist: Playlist, public: Boolean) { throw UnsupportedOperationException() }

    fun reportStart(track: Track) {}
    fun reportProgress(track: Track, positionMs: Long, paused: Boolean) {}
    fun reportStop(track: Track, positionMs: Long, finished: Boolean) {}

    companion object {
        /** Every kind of source there is. */
        val KINDS = setOf("jellyfin", "emby", "subsonic", "webdav", "smb", "local")

        fun open(context: Context, account: Account): Source = when (account.kind) {
            "jellyfin", "emby" -> JellyfinSource(context, account)
            "subsonic" -> SubsonicSource(account)
            "webdav", "smb" -> FolderSource(context, account)
            else -> LocalSource(context, account)
        }

        fun kindName(kind: String) = when (kind) {
            "jellyfin" -> "Jellyfin"
            "emby" -> "Emby"
            "subsonic" -> "Navidrome / Subsonic"
            "webdav" -> "WebDAV folder"
            "smb" -> "Network folder (SMB)"
            else -> "On this phone"
        }

        /** Why something isn't there, for the ⓘ next to it. */
        fun whyNot(kind: String, cap: Cap): String {
            val server = kindName(kind)
            return when (cap) {
                Cap.SHARE_PLAYLISTS -> if (kind == "subsonic") "$server can only make a playlist public (everyone on the server sees it) or private. It can't share with chosen people."
                else "$server doesn't let a playlist be shared with chosen people. Jellyfin does."
                Cap.LYRICS -> "$server doesn't send lyrics."
                Cap.INSTANT_MIX -> "$server can't make a mix from a song."
                Cap.LIKE -> "Liked songs are saved on the server, and $server has nowhere to keep them."
                Cap.PLAYLISTS, Cap.EDIT_PLAYLISTS -> "Playlists are saved on the server, and $server has nowhere to keep them. Make playlists in a server source instead."
                else -> "$server can't do that."
            }
        }
    }
}
