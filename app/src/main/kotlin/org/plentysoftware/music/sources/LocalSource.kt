package org.plentysoftware.music.sources

import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.provider.MediaStore
import org.plentysoftware.music.Account
import org.plentysoftware.music.Album
import org.plentysoftware.music.Artist
import org.plentysoftware.music.LibrarySnapshot
import org.plentysoftware.music.Playlist
import org.plentysoftware.music.SearchResults
import org.plentysoftware.music.Track

/**
 * Music on this phone, read from Android's media library. Songs Plenty Music downloaded itself aren't listed here
 * (they belong to their server's songs, and play from the phone automatically).
 */
class LocalSource(private val context: Context, override val account: Account) : Source {
    override val caps: Set<Cap> = emptySet()

    override fun check() {}

    override fun snapshot(progress: (String) -> Unit): LibrarySnapshot {
        progress("Songs on this phone")
        val tracks = mutableListOf<Track>()
        val skipped = mutableListOf<String>()
        val uri = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
        val cols = mutableListOf(
            MediaStore.Audio.Media._ID, MediaStore.Audio.Media.TITLE, MediaStore.Audio.Media.ARTIST, MediaStore.Audio.Media.ALBUM,
            MediaStore.Audio.Media.ALBUM_ID, MediaStore.Audio.Media.ARTIST_ID, MediaStore.Audio.Media.DURATION, MediaStore.Audio.Media.TRACK,
            MediaStore.Audio.Media.YEAR, MediaStore.Audio.Media.DATE_ADDED, MediaStore.Audio.Media.MIME_TYPE, MediaStore.Audio.Media.DATA,
        )
        try {
            context.contentResolver.query(uri, cols.toTypedArray(), "${MediaStore.Audio.Media.IS_MUSIC} != 0", null, null)?.use { c ->
                while (c.moveToNext()) {
                    val id = c.getLong(0)
                    val rel = c.getString(11) ?: ""
                    if (rel.contains("Android/data/org.plentysoftware.music") || rel.contains("/Android/media/org.plentysoftware.music")) continue
                    if (!org.plentysoftware.music.Formats.phonePlays(rel)) { skipped += org.plentysoftware.music.Formats.ext(rel); continue }
                    val albumId = c.getLong(4)
                    var trackField = c.getInt(7)
                    // a file with no tags: Android uses its file name ("08 Song"), so split off the track number
                    var title = c.getString(1) ?: ""
                    val fileName = rel.substringAfterLast('/').substringBeforeLast('.')
                    if (title.isEmpty() || title == fileName) {
                        val (no, t) = FolderSource.splitName(fileName)
                        title = t
                        if (trackField == 0) trackField = no
                    }
                    tracks += Track(
                        sourceId = account.id, id = id.toString(), title = title, artist = clean(c.getString(2)),
                        album = c.getString(3) ?: "", albumId = albumId.toString(), artistId = c.getLong(5).toString(),
                        albumArtist = clean(c.getString(2)), durationMs = c.getLong(6), trackNo = trackField % 1000, disc = trackField / 1000,
                        year = c.getInt(8), cover = ContentUris.withAppendedId(Uri.parse("content://media/external/audio/albumart"), albumId).toString(),
                        added = c.getLong(9) * 1000, location = ContentUris.withAppendedId(uri, id).toString(),
                        container = (c.getString(10) ?: "").substringAfter('/'),
                    )
                }
            }
        } catch (_: SecurityException) {
            // no permission yet: nothing to show until it's given
        }
        org.plentysoftware.music.MusicPrefs(context).setSkipped(account.id, skipped)
        val albums = tracks.groupBy { it.albumId }.map { (id, list) ->
            val first = list.first()
            Album(account.id, id, first.album.ifEmpty { "Unknown album" }, first.albumArtist, first.artistId, first.year, first.cover, list.size, list.maxOf { it.added })
        }.sortedBy { it.title.lowercase() }
        val artists = tracks.groupBy { it.artistId }.map { (id, list) ->
            Artist(account.id, id, list.first().artist.ifEmpty { "Unknown artist" }, list.first().cover, albumCount = list.map { it.albumId }.distinct().size, added = list.maxOf { it.added })
        }.sortedBy { it.name.lowercase() }
        return LibrarySnapshot(account.id, System.currentTimeMillis(), albums, artists, emptyList(), tracks)
    }

    private fun clean(s: String?) = if (s == null || s == "<unknown>") "" else s

    // The phone's copy of the library already has everything; these read from it.
    private val snap get() = org.plentysoftware.music.Library.get(context).snapshotOf(account.id)

    override fun albumTracks(album: Album) = snap.tracks.filter { it.albumId == album.id }.sortedWith(compareBy({ it.disc }, { it.trackNo }, { it.title }))
    override fun artistAlbums(artist: Artist) = snap.albums.filter { it.artistId == artist.id }.sortedByDescending { it.year }
    override fun playlistTracks(playlist: Playlist) = emptyList<Track>()
    override fun search(query: String) = SearchResults()
    override fun stream(track: Track, maxKbps: Int?) = StreamInfo(track.location)
    override fun recentlyAddedAlbums(limit: Int) = snap.albums.sortedByDescending { it.added }.take(limit)
}
