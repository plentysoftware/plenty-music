package org.plentysoftware.music.sources

import android.content.Context
import android.util.Base64
import com.hierynomus.msdtyp.AccessMask
import com.hierynomus.mssmb2.SMB2CreateDisposition
import com.hierynomus.mssmb2.SMB2ShareAccess
import com.hierynomus.smbj.SMBClient
import com.hierynomus.smbj.auth.AuthenticationContext
import com.hierynomus.smbj.share.DiskShare
import org.plentysoftware.music.Account
import org.plentysoftware.music.Album
import org.plentysoftware.music.Artist
import org.plentysoftware.music.Http
import org.plentysoftware.music.LibrarySnapshot
import org.plentysoftware.music.Playlist
import org.plentysoftware.music.SearchResults
import org.plentysoftware.music.Track
import org.w3c.dom.Element
import java.net.URI
import java.net.URLDecoder

/**
 * A music folder on the network: WebDAV (Nextcloud, a NAS, Apache, rclone serve) or an SMB share (TrueNAS, Windows,
 * Samba). The folders are read the usual way, Artist / Album / 01 Song.flac; the song's own tags take over once it
 * has played or been downloaded.
 */
class FolderSource(private val context: Context, override val account: Account) : Source {
    override val caps: Set<Cap> = emptySet()
    private val smb = account.kind == "smb"

    data class Entry(val path: String, val size: Long, val modified: Long)

    override fun check() {
        list("", recursive = false)
    }

    override fun snapshot(progress: (String) -> Unit): LibrarySnapshot {
        progress("Reading folders")
        val all = list("", recursive = true) { progress("Reading folders ($it)") }.filter { isAudio(it.path) }
        // the phone can't open some kinds of file on its own (WMA, APE...): count them so Settings can say so
        val files = all.filter { org.plentysoftware.music.Formats.phonePlays(it.path) }
        org.plentysoftware.music.MusicPrefs(context).setSkipped(account.id, all.filterNot { org.plentysoftware.music.Formats.phonePlays(it.path) }.map { org.plentysoftware.music.Formats.ext(it.path) })
        val tracks = files.map { f ->
            val parts = f.path.trim('/').split('/')
            val file = parts.last()
            val album = parts.getOrNull(parts.size - 2) ?: ""
            val artist = parts.getOrNull(parts.size - 3) ?: ""
            val (no, title) = splitName(file.substringBeforeLast('.'))
            val coverPath = parts.dropLast(1).joinToString("/")
            Track(
                sourceId = account.id, id = f.path, title = title, artist = artist, album = album,
                albumId = parts.dropLast(1).joinToString("/"), artistId = parts.dropLast(2).joinToString("/"), albumArtist = artist,
                trackNo = no, added = f.modified, location = f.path, container = file.substringAfterLast('.', "").lowercase(),
                cover = if (smb) null else "$coverPath/cover.jpg",
            )
        }
        val albums = tracks.groupBy { it.albumId }.map { (id, l) -> Album(account.id, id, l.first().album.ifEmpty { "Unknown album" }, l.first().artist, l.first().artistId, 0, l.first().cover, l.size, l.maxOf { it.added }) }
        val artists = tracks.groupBy { it.artistId }.map { (id, l) -> Artist(account.id, id, l.first().artist.ifEmpty { "Unknown artist" }, null, albumCount = l.map { it.albumId }.distinct().size) }
        return LibrarySnapshot(account.id, System.currentTimeMillis(), albums.sortedBy { it.title.lowercase() }, artists.sortedBy { it.name.lowercase() }, emptyList(), tracks)
    }

    private val snap get() = org.plentysoftware.music.Library.get(context).snapshotOf(account.id)
    override fun albumTracks(album: Album) = snap.tracks.filter { it.albumId == album.id }.sortedWith(compareBy({ it.trackNo }, { it.title }))
    override fun artistAlbums(artist: Artist) = snap.albums.filter { it.artistId == artist.id }
    override fun playlistTracks(playlist: Playlist) = emptyList<Track>()
    override fun search(query: String) = SearchResults()

    override fun stream(track: Track, maxKbps: Int?): StreamInfo = if (smb) {
        StreamInfo("smb://${account.id}/${track.location.trimStart('/')}")
    } else {
        StreamInfo(davUrl(track.location), authHeaders())
    }

    override fun coverUrl(cover: String?, size: Int): String? = if (smb || cover == null) null else davUrl(cover)

    fun authHeaders(): Map<String, String> = if (account.user.isEmpty()) emptyMap() else
        mapOf("Authorization" to "Basic " + Base64.encodeToString("${account.user}:${account.password}".toByteArray(), Base64.NO_WRAP))

    private fun davRoot() = account.url.trimEnd('/') + "/" + account.path.trim('/').let { p ->
        if (p.isEmpty()) "" else p.split('/').filter { it.isNotEmpty() }.joinToString("/") { Http.enc(it) } + "/"
    }

    fun davUrl(path: String) = davRoot() + path.trim('/').split('/').joinToString("/") { Http.enc(it) }

    fun list(path: String, recursive: Boolean, progress: (Int) -> Unit = {}): List<Entry> = if (smb) smbList(path, recursive, progress) else davList(path, recursive, progress)

    private fun davList(start: String, recursive: Boolean, progress: (Int) -> Unit): List<Entry> {
        val out = mutableListOf<Entry>()
        val todo = ArrayDeque(listOf(start.trim('/')))
        val rootPath = URI(davRoot()).rawPath
        var guard = 0
        while (todo.isNotEmpty() && guard++ < 20_000) {
            val dir = todo.removeFirst()
            val url = if (dir.isEmpty()) davRoot() else davUrl(dir) + "/"
            val body = """<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/><d:getlastmodified/></d:prop></d:propfind>"""
            val r = Http.request("PROPFIND", url, authHeaders() + mapOf("Depth" to "1"), body.toByteArray(), "application/xml", 30_000)
            val doc = org.plentysoftware.music.PlaylistFiles.xmlDocument(r.text, namespaces = true)
            val responses = doc.getElementsByTagNameNS("DAV:", "response")
            for (i in 0 until responses.length) {
                val el = responses.item(i) as Element
                // the href can be a path or a whole address, and is %-encoded ("+" is a real plus here, not a space)
                val rawHref = (el.getElementsByTagNameNS("DAV:", "href").item(0)?.textContent ?: continue).trim()
                val hrefPath = pct(runCatching { URI(rawHref).rawPath }.getOrNull() ?: rawHref)
                val rel = hrefPath.removePrefix(pct(rootPath)).trim('/')
                if (rel == dir || rel.isEmpty()) continue
                val isDir = el.getElementsByTagNameNS("DAV:", "collection").length > 0
                if (isDir) {
                    if (recursive) todo.addLast(rel)
                } else {
                    val size = el.getElementsByTagNameNS("DAV:", "getcontentlength").item(0)?.textContent?.toLongOrNull() ?: 0
                    val mod = el.getElementsByTagNameNS("DAV:", "getlastmodified").item(0)?.textContent?.let { parseHttpDate(it) } ?: 0
                    out += Entry(rel, size, mod)
                }
            }
            progress(out.size)
        }
        return out
    }

    private fun pct(s: String): String = runCatching { URLDecoder.decode(s.replace("+", "%2B"), "UTF-8") }.getOrDefault(s)

    private fun parseHttpDate(s: String): Long = try {
        java.time.ZonedDateTime.parse(s, java.time.format.DateTimeFormatter.RFC_1123_DATE_TIME).toInstant().toEpochMilli()
    } catch (_: Exception) {
        0
    }

    /** The share and the folder inside it: "music" or "media/music". */
    private fun shareAndFolder(): Pair<String, String> {
        val p = account.path.trim('/', '\\').replace('\\', '/')
        return p.substringBefore('/') to p.substringAfter('/', "")
    }

    fun <T> withShare(block: (DiskShare, String) -> T): T {
        val host = account.url.removePrefix("smb://").trimEnd('/')
        SMBClient().use { client ->
            client.connect(host).use { conn ->
                val session = conn.authenticate(AuthenticationContext(account.user, account.password.toCharArray(), null))
                val (shareName, folder) = shareAndFolder()
                (session.connectShare(shareName) as DiskShare).use { share -> return block(share, folder) }
            }
        }
    }

    private fun smbList(start: String, recursive: Boolean, progress: (Int) -> Unit): List<Entry> = withShare { share, folder ->
        val out = mutableListOf<Entry>()
        val todo = ArrayDeque(listOf(start.trim('/')))
        var guard = 0
        while (todo.isNotEmpty() && guard++ < 20_000) {
            val dir = todo.removeFirst()
            val full = listOf(folder, dir).filter { it.isNotEmpty() }.joinToString("\\").replace('/', '\\')
            for (f in share.list(full)) {
                val name = f.fileName
                if (name == "." || name == "..") continue
                val rel = listOf(dir, name).filter { it.isNotEmpty() }.joinToString("/")
                val isDir = (f.fileAttributes and 0x10L) != 0L
                if (isDir) {
                    if (recursive) todo.addLast(rel)
                } else out += Entry(rel, f.endOfFile, f.lastWriteTime.toEpochMillis())
            }
            progress(out.size)
        }
        out
    }

    /** Opens a song on the SMB share for reading (used by the player and by downloads). */
    fun openSmb(path: String): Pair<java.io.InputStream, Long> {
        val host = account.url.removePrefix("smb://").trimEnd('/')
        val client = SMBClient()
        val conn = client.connect(host)
        val session = conn.authenticate(AuthenticationContext(account.user, account.password.toCharArray(), null))
        val (shareName, folder) = shareAndFolder()
        val share = session.connectShare(shareName) as DiskShare
        val full = listOf(folder, path.trim('/')).filter { it.isNotEmpty() }.joinToString("\\").replace('/', '\\')
        val file = share.openFile(full, setOf(AccessMask.GENERIC_READ), null, setOf(SMB2ShareAccess.FILE_SHARE_READ), SMB2CreateDisposition.FILE_OPEN, null)
        val size = file.fileInformation.standardInformation.endOfFile
        val input = object : java.io.FilterInputStream(file.inputStream) {
            override fun close() {
                runCatching { super.close() }
                runCatching { file.close() }
                runCatching { share.close() }
                runCatching { session.close() }
                runCatching { conn.close() }
                runCatching { client.close() }
            }
        }
        return input to size
    }

    companion object {
        fun isAudio(path: String) = org.plentysoftware.music.Formats.ext(path) in org.plentysoftware.music.Formats.ALL

        /** "01 - Song", "1. Song", "01 Song" -> (1, "Song") */
        fun splitName(name: String): Pair<Int, String> {
            val m = Regex("^(\\d{1,3})(?:[ ._-]+)(.+)$").find(name.trim())
            return if (m != null) m.groupValues[1].toInt() to m.groupValues[2].trim() else 0 to name.trim()
        }
    }
}
