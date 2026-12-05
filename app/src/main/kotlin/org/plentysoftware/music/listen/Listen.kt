package org.plentysoftware.music.listen

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.util.Base64
import org.plentysoftware.music.Http
import org.plentysoftware.music.Library
import org.plentysoftware.music.Match
import org.plentysoftware.music.MusicPrefs
import org.plentysoftware.music.Track
import org.plentysoftware.music.a
import org.plentysoftware.music.int
import org.plentysoftware.music.o
import org.plentysoftware.music.obj
import org.plentysoftware.music.str
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.UUID
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec
import kotlin.random.Random

/** What a song turned out to be. */
@Serializable
data class Found(
    val title: String,
    val artist: String,
    val album: String = "",
    val year: String = "",
    val isrc: String = "",
    val cover: String? = null,
    /** Links the recogniser itself gave (Apple Music, Spotify), used when the link lookup has nothing. */
    val links: Map<String, String> = emptyMap(),
    val at: Long = System.currentTimeMillis(),
    val by: String = "",
    val latitude: Double? = null,
    val longitude: Double? = null,
    /** The matching song in the library (its key), if there is one. */
    val libraryKey: String? = null,
    val durationMs: Long = 0,
)

/** Listening for a song: records a few seconds at a time and asks the chosen recogniser until it knows. */
object Listen {
    const val RATE = 16000
    const val NO_INTERNET = "No internet connection"

    sealed class Outcome {
        data class Hit(val found: Found) : Outcome()
        object NoMatch : Outcome()
        data class Problem(val message: String) : Outcome()
    }

    /**
     * Records from the microphone and tries at 4, 8 and 12 seconds. [cancelled] stops it; [level] gets the
     * loudness (0-1) to draw the circle.
     */
    @SuppressLint("MissingPermission")
    fun listen(context: Context, cancelled: () -> Boolean, level: (Float) -> Unit): Outcome {
        val min = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
        if (min <= 0) return Outcome.Problem("This phone's microphone can't record for Listen")
        val rec = try {
            AudioRecord(MediaRecorder.AudioSource.MIC, RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, maxOf(min, RATE * 2))
        } catch (e: Exception) {
            return Outcome.Problem("The microphone couldn't be opened")
        }
        if (rec.state != AudioRecord.STATE_INITIALIZED) { rec.release(); return Outcome.Problem("The microphone couldn't be opened") }
        val all = ShortArray(RATE * 12)
        var have = 0
        val chunk = ShortArray(RATE / 10)
        val tries = listOf(4, 8, 12)
        var nextTry = 0
        var last: Outcome = Outcome.NoMatch
        try {
            rec.startRecording()
            while (have < all.size && !cancelled()) {
                val n = rec.read(chunk, 0, chunk.size)
                if (n < 0) return Outcome.Problem("The microphone stopped recording")
                if (n == 0) continue
                val take = minOf(n, all.size - have)
                System.arraycopy(chunk, 0, all, have, take)
                have += take
                var peak = 0
                for (i in 0 until take) peak = maxOf(peak, kotlin.math.abs(chunk[i].toInt()))
                level(peak / 32768f)
                if (nextTry < tries.size && have >= tries[nextTry] * RATE) {
                    nextTry++
                    last = recognise(context, all.copyOf(have))
                    val offline = last is Outcome.Problem && (last as Outcome.Problem).message == NO_INTERNET
                    if (offline && nextTry < tries.size) continue
                    if (offline && MusicPrefs(context).listenOfflineQueue) {
                        ListenHistory.get(context).saveOffline(all.copyOf(have))
                        return Outcome.Problem("No internet right now. The sound was saved, and it'll be identified once you're back online.")
                    }
                    if (last is Outcome.Hit || (last is Outcome.Problem && nextTry > 1)) return last
                }
            }
        } finally {
            runCatching { rec.stop() }
            rec.release()
        }
        if (cancelled()) return Outcome.NoMatch
        return last
    }

    fun recognise(context: Context, pcm: ShortArray): Outcome {
        val prefs = MusicPrefs(context)
        return try {
            val found = when (prefs.recognizer) {
                "audd" -> audd(prefs.auddToken, pcm)
                "acrcloud" -> acr(prefs.acrHost, prefs.acrKey, prefs.acrSecret, pcm)
                else -> shazam(pcm)
            }
            if (found == null) Outcome.NoMatch else Outcome.Hit(withLibrary(context, found))
        } catch (e: java.net.UnknownHostException) {
            Outcome.Problem(NO_INTERNET)
        } catch (e: Exception) {
            Outcome.Problem(Library.friendly(e))
        }
    }

    /** Looks for the song in the library (downloaded, on the phone or on a server). */
    fun withLibrary(context: Context, f: Found): Found {
        val index = Match.Index(Library.get(context).merged().tracks)
        val r = index.find(Match.Wanted(f.title, f.artist, f.album, f.durationMs, f.isrc))
        return if (r.track != null && r.level != Match.Level.NONE && r.level != Match.Level.UNSURE) f.copy(libraryKey = r.track.key) else f
    }

    // --- Shazam ---

    private val timezones = listOf("Australia/Brisbane", "Europe/London", "America/New_York", "Europe/Paris", "Asia/Tokyo", "Australia/Sydney")

    private fun shazam(pcm: ShortArray): Found? {
        val sig = ShazamSignature.fromPcm16Mono16k(pcm)
        val ts = System.currentTimeMillis()
        val body = buildJsonObject {
            put("geolocation", buildJsonObject { put("altitude", 300); put("latitude", 45); put("longitude", 2) })
            put("signature", buildJsonObject { put("samplems", pcm.size * 1000L / RATE); put("timestamp", ts); put("uri", sig) })
            put("timestamp", ts)
            put("timezone", timezones.random())
        }
        val url = "https://amp.shazam.com/discovery/v5/en/US/android/-/tag/${UUID.randomUUID().toString().uppercase()}/${UUID.randomUUID()}" +
            "?sync=true&webv3=true&sampling=true&connected=&shazamapiversion=v3&sharehub=true&video=v3"
        val r = Http.postJson(url, body, mapOf("User-Agent" to "Dalvik/2.1.0 (Linux; U; Android ${Random.nextInt(9, 14)}; Phone)", "Content-Language" to "en_US")).json().obj()
        val track = r.o("track") ?: return null
        if (r.a("matches").isEmpty()) return null
        val meta = track.a("sections").firstOrNull()?.obj().a("metadata").mapNotNull { it.obj() }
        val links = mutableMapOf<String, String>()
        track.o("hub").a("options").mapNotNull { it.obj() }.forEach { opt ->
            opt.a("actions").mapNotNull { it.obj() }.firstOrNull { it.str("uri").startsWith("http") }?.let { links["appleMusic"] = it.str("uri") }
        }
        track.o("hub").a("providers").mapNotNull { it.obj() }.forEach { p ->
            val uri = p.a("actions").firstOrNull()?.obj().str("uri")
            when (p.str("type").lowercase()) {
                "spotify" -> if (uri.isNotEmpty()) links["spotify"] = uri
                "youtubemusic" -> if (uri.isNotEmpty()) links["youtubeMusic"] = uri
            }
        }
        return Found(
            title = track.str("title"), artist = track.str("subtitle"),
            album = meta.firstOrNull { it.str("title") == "Album" }.str("text"), year = meta.firstOrNull { it.str("title") == "Released" }.str("text"),
            isrc = track.str("isrc"), cover = track.o("images").str("coverarthq").ifEmpty { track.o("images").str("coverart") }.ifEmpty { null },
            links = links, by = "Shazam",
        )
    }

    // --- AudD (needs the person's own API token) ---

    private fun audd(token: String, pcm: ShortArray): Found? {
        val wav = wav(pcm)
        val boundary = "plenty" + System.currentTimeMillis()
        val body = multipart(boundary, mapOf("api_token" to token, "return" to "apple_music,spotify"), "file", "listen.wav", "audio/wav", wav)
        val r = Http.request("POST", "https://api.audd.io/", body = body, contentType = "multipart/form-data; boundary=$boundary").json().obj()
        if (r.str("status") != "success") throw java.io.IOException(r.o("error").str("error_message").ifEmpty { "AudD said no" })
        val res = r.o("result") ?: return null
        val links = mutableMapOf<String, String>()
        res.o("apple_music").str("url").takeIf { it.isNotEmpty() }?.let { links["appleMusic"] = it }
        res.o("spotify").o("external_urls").str("spotify").takeIf { it.isNotEmpty() }?.let { links["spotify"] = it }
        return Found(res.str("title"), res.str("artist"), res.str("album"), res.str("release_date").take(4), res.o("apple_music").str("isrc"),
            res.o("spotify").o("album").a("images").firstOrNull()?.obj().str("url").ifEmpty { null }, links, by = "AudD")
    }

    // --- ACRCloud (needs the person's own project; also does humming if their project has it) ---

    private fun acr(host: String, key: String, secret: String, pcm: ShortArray): Found? {
        if (host.isBlank() || key.isBlank() || secret.isBlank()) throw java.io.IOException("Add your ACRCloud host, key and secret in Listen settings")
        val wav = wav(pcm)
        val ts = (System.currentTimeMillis() / 1000).toString()
        val toSign = "POST\n/v1/identify\n$key\naudio\n1\n$ts"
        val mac = Mac.getInstance("HmacSHA1").apply { init(SecretKeySpec(secret.toByteArray(), "HmacSHA1")) }
        val signature = Base64.encodeToString(mac.doFinal(toSign.toByteArray()), Base64.NO_WRAP)
        val boundary = "plenty" + System.currentTimeMillis()
        val body = multipart(boundary, mapOf("access_key" to key, "sample_bytes" to wav.size.toString(), "timestamp" to ts, "signature" to signature, "data_type" to "audio", "signature_version" to "1"), "sample", "listen.wav", "audio/wav", wav)
        val h = host.removePrefix("https://").removePrefix("http://").trimEnd('/')
        val r = Http.request("POST", "https://$h/v1/identify", body = body, contentType = "multipart/form-data; boundary=$boundary").json().obj()
        val code = r.o("status").int("code")
        if (code == 1001) return null
        if (code != 0) throw java.io.IOException(r.o("status").str("msg").ifEmpty { "ACRCloud said no" })
        val m = r.o("metadata").a("music").firstOrNull()?.obj() ?: r.o("metadata").a("humming").firstOrNull()?.obj() ?: return null
        val links = mutableMapOf<String, String>()
        m.o("external_metadata").o("spotify").o("track").str("id").takeIf { it.isNotEmpty() }?.let { links["spotify"] = "https://open.spotify.com/track/$it" }
        return Found(m.str("title"), m.a("artists").mapNotNull { it.obj() }.joinToString(", ") { it.str("name") }, m.o("album").str("name"),
            m.str("release_date").take(4), m.o("external_ids").str("isrc"), null, links, by = "ACRCloud", durationMs = m.int("duration_ms").toLong())
    }

    fun wav(pcm: ShortArray): ByteArray {
        val data = ByteBuffer.allocate(pcm.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        pcm.forEach { data.putShort(it) }
        val h = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN)
        h.put("RIFF".toByteArray()).putInt(36 + pcm.size * 2).put("WAVE".toByteArray()).put("fmt ".toByteArray())
            .putInt(16).putShort(1).putShort(1).putInt(RATE).putInt(RATE * 2).putShort(2).putShort(16)
            .put("data".toByteArray()).putInt(pcm.size * 2)
        return h.array() + data.array()
    }

    private fun multipart(boundary: String, fields: Map<String, String>, fileField: String, fileName: String, type: String, bytes: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        fields.forEach { (k, v) -> out.write("--$boundary\r\nContent-Disposition: form-data; name=\"$k\"\r\n\r\n$v\r\n".toByteArray()) }
        out.write("--$boundary\r\nContent-Disposition: form-data; name=\"$fileField\"; filename=\"$fileName\"\r\nContent-Type: $type\r\n\r\n".toByteArray())
        out.write(bytes)
        out.write("\r\n--$boundary--\r\n".toByteArray())
        return out.toByteArray()
    }
}

/** Songs found with Listen, newest first; kept on this phone (and on Plenty Connect if the person joined). */
class ListenHistory private constructor(context: Context) {
    private val file = File(context.filesDir, "listen_history.json")
    private val pendingFile = File(context.filesDir, "listen_offline")
    /** Finds Plenty Connect already has ("at|title"), so each one is sent once. */
    private val sentFile = File(context.filesDir, "listen_sent.txt")
    /** Finds taken off the list here, so a copy from the server doesn't bring them back (and the server is told). */
    private val goneFile = File(context.filesDir, "listen_removed.txt")
    private val lock = Any()

    fun all(): List<Found> = synchronized(lock) {
        try {
            Http.json.decodeFromString(ListSerializer(Found.serializer()), file.readText())
        } catch (_: Exception) {
            emptyList()
        }
    }

    private fun write(list: List<Found>) {
        val tmp = File(file.path + ".tmp")
        tmp.writeText(Http.json.encodeToString(ListSerializer(Found.serializer()), list.sortedByDescending { it.at }.take(500)))
        tmp.renameTo(file)
    }

    fun add(f: Found) = synchronized(lock) {
        write(listOf(f) + all().filterNot { same(it, f) })
    }

    fun remove(f: Found) = synchronized(lock) {
        write(all().filterNot { it.at == f.at && it.title == f.title })
        lines(goneFile, lines(goneFile) + key(f))
    }

    fun clear() = synchronized(lock) {
        lines(goneFile, lines(goneFile) + all().map { key(it) })
        file.delete()
    }

    // --- with Plenty Connect ---

    /** The finds the server doesn't have yet, oldest first. */
    fun unsent(): List<Found> = synchronized(lock) { val sent = lines(sentFile); all().filter { key(it) !in sent }.reversed() }

    fun markSent(f: Found) = synchronized(lock) { lines(sentFile, (lines(sentFile) + key(f)).toList().takeLast(1000).toSet()) }

    /** Taken off here, waiting to be taken off the server too. */
    fun removedHere(): Set<String> = synchronized(lock) { lines(goneFile) }

    fun forgetRemoved(keys: Collection<String>) = synchronized(lock) { lines(goneFile, lines(goneFile) - keys.toSet()) }

    /**
     * The person's finds from the server (another phone of theirs, or before a reinstall): adds the ones this phone
     * hasn't got, never the ones taken off here. Returns how many were added.
     */
    fun merge(finds: List<Found>, fromServer: Boolean = true): Int = synchronized(lock) {
        val gone = lines(goneFile)
        val have = all()
        val add = finds.filter { f -> f.title.isNotBlank() && key(f) !in gone && have.none { same(it, f) } }
        if (add.isNotEmpty()) write(have + add)
        if (fromServer) lines(sentFile, (lines(sentFile) + finds.map { key(it) }).toList().takeLast(1000).toSet())
        add.size
    }

    /** Leaving Plenty Connect: what was sent no longer counts, so joining a server again sends everything. */
    fun forgetServer() = synchronized(lock) { sentFile.delete(); goneFile.delete() }

    private fun same(a: Found, b: Found) = a.title == b.title && a.artist == b.artist && kotlin.math.abs(a.at - b.at) < 600_000

    private fun lines(f: File): Set<String> = try { f.readLines().filter { it.isNotBlank() }.toSet() } catch (_: Exception) { emptySet() }

    private fun lines(f: File, v: Set<String>) {
        val tmp = File(f.path + ".tmp")
        tmp.writeText(v.joinToString("\n"))
        tmp.renameTo(f)
    }

    /** Clips recorded with no internet, to identify once there is a connection. */
    fun saveOffline(pcm: ShortArray) {
        pendingFile.mkdirs()
        File(pendingFile, "${System.currentTimeMillis()}.wav").writeBytes(Listen.wav(pcm))
    }

    fun offlineClips(): List<File> = pendingFile.listFiles()?.sortedBy { it.name }?.toList() ?: emptyList()

    /** Tries the clips saved offline; returns how many were found. */
    fun retryOffline(context: Context): Int {
        var n = 0
        for (f in offlineClips()) {
            val bytes = f.readBytes()
            if (bytes.size <= 44) { f.delete(); continue }
            val pcm = ShortArray((bytes.size - 44) / 2)
            ByteBuffer.wrap(bytes, 44, bytes.size - 44).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(pcm)
            when (val o = Listen.recognise(context, pcm)) {
                is Listen.Outcome.Hit -> { add(o.found.copy(at = f.name.removeSuffix(".wav").toLongOrNull() ?: o.found.at)); f.delete(); n++ }
                is Listen.Outcome.NoMatch -> f.delete()
                is Listen.Outcome.Problem -> break
            }
        }
        return n
    }

    companion object {
        /** How a find is known between this phone and the server: when it was found, and the song. */
        fun key(f: Found) = "${f.at}|${f.title.replace('\n', ' ')}"

        @Volatile private var instance: ListenHistory? = null
        fun get(context: Context) = instance ?: synchronized(this) { instance ?: ListenHistory(context.applicationContext).also { instance = it } }
    }
}

/**
 * Where else a found song can be opened: Apple Music, Spotify, YouTube Music, Qobuz and others, only the ones turned
 * on in Listen settings. Asked of Plenty Connect when joined (one key and a cache for the household), else Odesli
 * directly with the person's own key, else a plain search on each service.
 */
object Links {
    data class Service(val id: String, val name: String, val search: (String) -> String)

    val SERVICES = listOf(
        Service("appleMusic", "Apple Music") { "https://music.apple.com/search?term=${Http.enc(it)}" },
        Service("spotify", "Spotify") { "https://open.spotify.com/search/${Http.enc(it)}" },
        Service("youtubeMusic", "YouTube Music") { "https://music.youtube.com/search?q=${Http.enc(it)}" },
        Service("qobuz", "Qobuz") { "https://www.qobuz.com/search?q=${Http.enc(it)}" },
        Service("tidal", "Tidal") { "https://listen.tidal.com/search?q=${Http.enc(it)}" },
        Service("deezer", "Deezer") { "https://www.deezer.com/search/${Http.enc(it)}" },
        Service("amazonMusic", "Amazon Music") { "https://music.amazon.com/search/${Http.enc(it)}" },
        Service("soundcloud", "SoundCloud") { "https://soundcloud.com/search?q=${Http.enc(it)}" },
        Service("bandcamp", "Bandcamp") { "https://bandcamp.com/search?q=${Http.enc(it)}" },
    )

    /** Service id -> link, for the services the person turned on. Never fails: the worst case is search links. */
    fun forFound(context: Context, f: Found): Map<String, String> {
        val on = MusicPrefs(context).linkServices
        val q = "${f.title} ${f.artist}"
        val exact = HashMap<String, String>()
        exact.putAll(f.links)
        runCatching { exact.putAll(lookup(context, f)) }
        return SERVICES.filter { it.id in on }.associate { s -> s.id to (exact[s.id] ?: s.search(q)) }
    }

    private fun lookup(context: Context, f: Found): Map<String, String> {
        // the household's server does the lookup when this phone has joined one
        org.plentysoftware.music.connect.MusicConnect.links(context, f)?.let { return it }
        val key = MusicPrefs(context).odesliKey
        val seed = f.links["appleMusic"] ?: f.links["spotify"] ?: return emptyMap()
        val url = "https://api.song.link/v1-alpha.1/links?url=${Http.enc(seed)}&userCountry=AU" + (if (key.isNotEmpty()) "&key=${Http.enc(key)}" else "")
        val r = Http.get(url, timeoutMs = 10_000).json().obj().o("linksByPlatform") ?: return emptyMap()
        return r.keys.associateWith { r.o(it).str("url") }.filterValues { it.isNotEmpty() }
    }
}

/** Turns a [JsonObject] of found songs from the server back into [Found]. */
internal fun foundFrom(o: JsonObject) = Found(o.str("title"), o.str("artist"), o.str("album"), o.str("year"), o.str("isrc"), o.str("cover").ifEmpty { null }, emptyMap(), o.str("at").toLongOrNull() ?: 0L, o.str("by"))
