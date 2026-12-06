package org.plentysoftware.music

import android.app.Activity
import android.content.Intent
import androidx.core.content.FileProvider
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.choose
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/**
 * Reading and writing playlist files, so nobody is locked in: Spotify exports (Exportify or TuneMyMusic CSV, Spotify's
 * own data download), Apple Music (library XML, or a playlist exported as text), M3U, XSPF, JSPF (ListenBrainz) and
 * plain CSV. Kept free of Android so it can be tested.
 */
object PlaylistFiles {
    data class Parsed(val name: String, val songs: List<Match.Wanted>)

    fun parse(bytes: ByteArray, fileName: String?): List<Parsed> {
        val text = decode(bytes)
        val name = fileName?.substringAfterLast('/')?.substringBeforeLast('.')?.ifBlank { null } ?: "Imported playlist"
        val trimmed = text.trimStart('﻿', ' ', '\n', '\r', '\t')
        return when {
            trimmed.startsWith("{") || trimmed.startsWith("[") -> json(trimmed, name)
            trimmed.startsWith("<?xml") || trimmed.startsWith("<") -> xml(trimmed, name)
            trimmed.startsWith("#EXTM3U") || fileName?.lowercase()?.let { it.endsWith(".m3u") || it.endsWith(".m3u8") } == true -> listOf(m3u(trimmed, name))
            trimmed.lineSequence().firstOrNull()?.contains('\t') == true -> listOf(appleText(trimmed, name))
            else -> listOf(csv(trimmed, name))
        }.filter { it.songs.isNotEmpty() }
    }

    private fun decode(b: ByteArray): String = when {
        b.size >= 2 && b[0] == 0xFF.toByte() && b[1] == 0xFE.toByte() -> String(b, Charsets.UTF_16LE).drop(1)
        b.size >= 2 && b[0] == 0xFE.toByte() && b[1] == 0xFF.toByte() -> String(b, Charsets.UTF_16BE).drop(1)
        else -> String(b, Charsets.UTF_8)
    }

    // --- CSV (Exportify, TuneMyMusic, Soundiiz, anything with title and artist columns) ---

    fun csvRows(text: String, sep: Char = ','): List<List<String>> {
        val rows = mutableListOf<List<String>>()
        var row = mutableListOf<String>()
        val cell = StringBuilder()
        var quoted = false
        var i = 0
        while (i < text.length) {
            val c = text[i]
            when {
                quoted && c == '"' && i + 1 < text.length && text[i + 1] == '"' -> { cell.append('"'); i++ }
                c == '"' -> quoted = !quoted
                !quoted && c == sep -> { row += cell.toString(); cell.clear() }
                !quoted && (c == '\n' || c == '\r') -> {
                    if (c == '\r' && i + 1 < text.length && text[i + 1] == '\n') i++
                    row += cell.toString(); cell.clear()
                    if (row.any { it.isNotBlank() }) rows += row
                    row = mutableListOf()
                }
                else -> cell.append(c)
            }
            i++
        }
        if (cell.isNotEmpty() || row.isNotEmpty()) { row += cell.toString(); if (row.any { it.isNotBlank() }) rows += row }
        return rows
    }

    private fun col(header: List<String>, vararg names: String): Int {
        val h = header.map { it.trim().lowercase() }
        for (n in names) { val i = h.indexOf(n); if (i >= 0) return i }
        for (n in names) { val i = h.indexOfFirst { it.contains(n) }; if (i >= 0) return i }
        return -1
    }

    fun csv(text: String, name: String): Parsed {
        val sep = if (text.lineSequence().first().count { it == ';' } > text.lineSequence().first().count { it == ',' }) ';' else ','
        val rows = csvRows(text, sep)
        if (rows.isEmpty()) return Parsed(name, emptyList())
        val head = rows.first()
        val t = col(head, "track name", "title", "track", "song", "name")
        val a = col(head, "artist name(s)", "artist name", "artists", "artist", "creator")
        val al = col(head, "album name", "album")
        val d = col(head, "duration (ms)", "duration_ms", "duration", "length")
        val isrc = col(head, "isrc")
        val pl = col(head, "playlist name", "playlist")
        val hasHeader = t >= 0
        val ti = if (hasHeader) t else 0
        val ai = if (hasHeader) a else 1
        val songs = (if (hasHeader) rows.drop(1) else rows).mapNotNull { r ->
            val title = r.getOrNull(ti)?.trim().orEmpty()
            if (title.isEmpty()) null else Match.Wanted(
                title, r.getOrNull(ai)?.trim().orEmpty().replace(";", ", "), r.getOrNull(al)?.trim().orEmpty(),
                r.getOrNull(d)?.trim()?.let { dur -> dur.toLongOrNull() ?: parseClock(dur) } ?: 0L, r.getOrNull(isrc)?.trim().orEmpty(),
            )
        }
        val listName = if (pl >= 0) rows.drop(1).firstOrNull()?.getOrNull(pl)?.trim()?.ifEmpty { null } ?: name else name
        return Parsed(listName, songs)
    }

    private fun parseClock(s: String): Long {
        val p = s.split(':').mapNotNull { it.trim().toLongOrNull() }
        return when (p.size) { 2 -> (p[0] * 60 + p[1]) * 1000; 3 -> (p[0] * 3600 + p[1] * 60 + p[2]) * 1000; else -> 0 }
    }

    // --- Apple Music's "Export playlist" text file (tab separated, UTF-16) ---

    fun appleText(text: String, name: String): Parsed {
        val rows = csvRows(text, '\t')
        val head = rows.firstOrNull() ?: return Parsed(name, emptyList())
        val t = col(head, "name"); val a = col(head, "artist"); val al = col(head, "album"); val d = col(head, "time")
        return Parsed(name, rows.drop(1).mapNotNull { r ->
            val title = r.getOrNull(t)?.trim().orEmpty()
            if (title.isEmpty()) null else Match.Wanted(title, r.getOrNull(a).orEmpty(), r.getOrNull(al).orEmpty(), (r.getOrNull(d)?.trim()?.toLongOrNull() ?: 0) * 1000)
        })
    }

    // --- M3U ---

    fun m3u(text: String, name: String): Parsed {
        var pending: Pair<Long, String>? = null
        var listName = name
        val songs = mutableListOf<Match.Wanted>()
        for (raw in text.lines()) {
            val line = raw.trim()
            when {
                line.startsWith("#PLAYLIST:") -> listName = line.removePrefix("#PLAYLIST:").trim()
                line.startsWith("#EXTINF:") -> {
                    val body = line.removePrefix("#EXTINF:")
                    val secs = body.substringBefore(',').substringBefore(' ').toLongOrNull() ?: 0
                    pending = secs to body.substringAfter(',', "")
                }
                line.isEmpty() || line.startsWith("#") -> {}
                else -> {
                    val info = pending?.second.orEmpty()
                    val (artist, title) = if (" - " in info) info.substringBefore(" - ") to info.substringAfter(" - ") else {
                        // no #EXTINF: use the file's name and folders (Artist/Album/01 Title.flac)
                        val parts = line.replace('\\', '/').split('/')
                        val file = parts.last().substringBeforeLast('.')
                        (parts.getOrNull(parts.size - 3) ?: "") to org.plentysoftware.music.sources.FolderSource.splitName(file).second
                    }
                    songs += Match.Wanted(title.trim(), artist.trim(), durationMs = (pending?.first ?: 0) * 1000)
                    pending = null
                }
            }
        }
        return Parsed(listName, songs)
    }

    // --- XML: XSPF, Apple Music library ---

    /**
     * XML from a file or a server, read safely: a doctype is fine (Apple's library export has one), but entities are
     * refused, so a crafted file can't make the reader expand itself to gigabytes or reach for files on the phone.
     */
    fun xmlDocument(text: String, namespaces: Boolean = false): org.w3c.dom.Document {
        if (Regex("<!ENTITY", RegexOption.IGNORE_CASE).containsMatchIn(text)) throw IllegalArgumentException("That file uses XML entities, which aren't allowed")
        return DocumentBuilderFactory.newInstance().apply {
            isNamespaceAware = namespaces
            runCatching { setFeature(javax.xml.XMLConstants.FEATURE_SECURE_PROCESSING, true) }
            runCatching { setFeature("http://xml.org/sax/features/external-general-entities", false) }
            runCatching { setFeature("http://xml.org/sax/features/external-parameter-entities", false) }
            runCatching { setFeature("http://apache.org/xml/features/nonvalidating/load-external-dtd", false) }
            isExpandEntityReferences = false
        }.newDocumentBuilder().parse(text.byteInputStream())
    }

    private fun xml(text: String, name: String): List<Parsed> {
        val doc = xmlDocument(text)
        val root = doc.documentElement
        if (root.tagName == "playlist") {
            val title = root.getElementsByTagName("title").item(0)?.takeIf { it.parentNode == root }?.textContent ?: name
            val tracks = root.getElementsByTagName("track")
            return listOf(Parsed(title, (0 until tracks.length).map { i ->
                val e = tracks.item(i) as Element
                fun tag(t: String) = e.getElementsByTagName(t).item(0)?.textContent?.trim().orEmpty()
                Match.Wanted(tag("title"), tag("creator"), tag("album"), tag("duration").toLongOrNull() ?: 0)
            }.filter { it.title.isNotEmpty() }))
        }
        if (root.tagName == "plist") return applePlist(root)
        return emptyList()
    }

    /** Apple Music / iTunes "Export library": a plist with every track, and the playlists listing track ids. */
    private fun applePlist(root: Element): List<Parsed> {
        val top = root.getElementsByTagName("dict").item(0) as? Element ?: return emptyList()
        fun children(e: Element) = (0 until e.childNodes.length).map { e.childNodes.item(it) }.filterIsInstance<Element>()
        fun dictToMap(d: Element): Map<String, Element> {
            val out = LinkedHashMap<String, Element>()
            val kids = children(d)
            var i = 0
            while (i + 1 < kids.size) { if (kids[i].tagName == "key") out[kids[i].textContent] = kids[i + 1]; i += 2 }
            return out
        }
        val topMap = dictToMap(top)
        val tracks = topMap["Tracks"]?.let { dictToMap(it) }?.mapValues { (_, v) -> dictToMap(v) } ?: return emptyList()
        val lists = topMap["Playlists"]?.let { children(it) }.orEmpty()
        return lists.mapNotNull { pl ->
            val m = dictToMap(pl)
            val plName = m["Name"]?.textContent ?: return@mapNotNull null
            if (m.containsKey("Master") || m.containsKey("Distinguished Kind") || m.containsKey("Folder")) return@mapNotNull null
            val items = m["Playlist Items"]?.let { children(it) }.orEmpty().mapNotNull { item ->
                val id = dictToMap(item)["Track ID"]?.textContent ?: return@mapNotNull null
                val t = tracks[id] ?: return@mapNotNull null
                Match.Wanted(t["Name"]?.textContent.orEmpty(), t["Artist"]?.textContent.orEmpty(), t["Album"]?.textContent.orEmpty(), t["Total Time"]?.textContent?.toLongOrNull() ?: 0)
            }
            Parsed(plName, items)
        }
    }

    // --- JSON: JSPF (ListenBrainz), Spotify's own data download ---

    private fun json(text: String, name: String): List<Parsed> {
        val root = Http.json.parseToJsonElement(text)
        val o = root.obj()
        if (o != null && o.containsKey("playlist")) {
            val p = o.o("playlist")
            return listOf(Parsed(p.str("title").ifEmpty { name }, p.a("track").mapNotNull { it.obj() }.map { t ->
                val mbid = t.a("identifier").mapNotNull { (it as? JsonPrimitive)?.content }.firstOrNull { "musicbrainz.org/recording/" in it }?.substringAfterLast('/')
                    ?: (t["identifier"] as? JsonPrimitive)?.content?.takeIf { "musicbrainz.org/recording/" in it }?.substringAfterLast('/') ?: ""
                Match.Wanted(t.str("title"), t.str("creator"), t.str("album"), t.long("duration"), mbid = mbid)
            }))
        }
        if (o != null && o.containsKey("playlists")) {
            return o.a("playlists").mapNotNull { it.obj() }.map { p ->
                Parsed(p.str("name").ifEmpty { name }, p.a("items").mapNotNull { it.obj()?.o("track") }.map { t ->
                    Match.Wanted(t.str("trackName"), t.str("artistName"), t.str("albumName"))
                })
            }
        }
        // a bare list of {title, artist}
        val arr = root.arr()
        if (arr.isNotEmpty()) return listOf(Parsed(name, arr.mapNotNull { it.obj() }.map { t ->
            Match.Wanted(t.str("title").ifEmpty { t.str("name") }.ifEmpty { t.str("trackName") }, t.str("artist").ifEmpty { t.str("artistName") }, t.str("album"))
        }))
        return emptyList()
    }

    // --- writing ---

    fun toM3u(name: String, tracks: List<Track>) = buildString {
        append("#EXTM3U\n#PLAYLIST:").append(name).append('\n')
        tracks.forEach { t ->
            append("#EXTINF:").append(t.durationMs / 1000).append(',').append(t.artist).append(" - ").append(t.title).append('\n')
            append(listOf(t.albumArtist.ifEmpty { t.artist }, t.album, (if (t.trackNo > 0) "%02d ".format(t.trackNo) else "") + t.title).joinToString("/") { it.replace('/', '-') }).append('\n')
        }
    }

    fun toCsv(tracks: List<Track>) = buildString {
        append("Title,Artist,Album,Duration (ms),ISRC\n")
        fun q(s: String) = "\"" + s.replace("\"", "\"\"") + "\""
        tracks.forEach { t -> append(listOf(q(t.title), q(t.artist), q(t.album), t.durationMs.toString(), q(t.isrc)).joinToString(",")).append('\n') }
    }

    fun toJspf(name: String, tracks: List<Track>): String {
        val o: JsonObject = buildJsonObject {
            put("playlist", buildJsonObject {
                put("title", name)
                put("creator", "Plenty Music")
                put("track", buildJsonArray {
                    tracks.forEach { t ->
                        add(buildJsonObject {
                            put("title", t.title); put("creator", t.artist); put("album", t.album); put("duration", t.durationMs)
                            if (t.mbid.isNotEmpty()) put("identifier", buildJsonArray { add(JsonPrimitive("https://musicbrainz.org/recording/${t.mbid}")) })
                        })
                    }
                })
            })
        }
        return Http.json.encodeToString(JsonObject.serializer(), o)
    }

    fun exportPicker(a: Activity, name: String, tracks: List<Track>) {
        fun share(ext: String, type: String, body: String) {
            val safe = name.replace(Regex("[^A-Za-z0-9 _-]"), "").trim().ifEmpty { "playlist" }
            val f = File(File(a.cacheDir, "shared").apply { mkdirs() }, "$safe.$ext")
            f.writeText(body)
            val uri = FileProvider.getUriForFile(a, a.packageName + ".provider", f)
            a.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType(type).putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), "Save or send $name"))
        }
        PlentyDialogs.choose(a, "Export $name", "Any music app can read one of these.", listOf(
            PlentyChoice("M3U", "Most music players and servers") { share("m3u8", "audio/x-mpegurl", toM3u(name, tracks)) },
            PlentyChoice("CSV", "Spreadsheets, and services like TuneMyMusic") { share("csv", "text/csv", toCsv(tracks)) },
            PlentyChoice("JSPF", "ListenBrainz and other open tools") { share("jspf", "application/json", toJspf(name, tracks)) },
        ))
    }
}
