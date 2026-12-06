package org.plentysoftware.music

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import org.plentysoftware.music.sources.FolderSource
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.TimeUnit

/**
 * Songs kept on the phone to play without a connection. Songs you download yourself stay until you remove them;
 * smart downloads come and go to match your rules, never going over your limit.
 */
class Downloads private constructor(private val context: Context) {
    @Serializable
    data class Entry(val key: String, val file: String, val size: Long, val manual: Boolean, val at: Long)

    private val dir = File(context.getExternalFilesDir(null) ?: context.filesDir, "music").apply { mkdirs() }
    private val indexFile = File(context.filesDir, "downloads.json")
    private val entries = ConcurrentHashMap<String, Entry>()
    /** Waiting to download: key -> manual? */
    private val pending = java.util.Collections.synchronizedMap(LinkedHashMap<String, Boolean>())
    private val listeners = CopyOnWriteArrayList<() -> Unit>()
    @Volatile var now: String? = null
        private set
    @Volatile var lastProblem: String? = null

    init {
        try {
            Http.json.decodeFromString(ListSerializer(Entry.serializer()), indexFile.readText()).forEach { if (File(it.file).exists()) entries[it.key] = it }
        } catch (_: Exception) {
        }
        try {
            File(context.filesDir, "downloads_pending.txt").readLines().forEach { l -> if (l.isNotBlank()) pending[l.substringAfter(' ')] = l.startsWith("m ") }
        } catch (_: Exception) {
        }
    }

    fun onChange(l: () -> Unit) { listeners += l }
    fun removeListener(l: () -> Unit) { listeners -= l }
    private fun changed() = listeners.forEach { runCatching { it() } }

    private fun save() {
        val tmp = File(indexFile.path + ".tmp")
        tmp.writeText(Http.json.encodeToString(ListSerializer(Entry.serializer()), entries.values.toList()))
        tmp.renameTo(indexFile)
        File(context.filesDir, "downloads_pending.txt").writeText(synchronized(pending) { pending.entries.joinToString("\n") { (if (it.value) "m " else "s ") + it.key } })
    }

    fun file(t: Track): File? = entries[t.key]?.let { File(it.file) }?.takeIf { it.exists() }
    fun isDownloaded(key: String) = entries.containsKey(key)
    fun isPending(key: String) = pending.containsKey(key)
    fun all(): List<Entry> = entries.values.sortedByDescending { it.at }
    fun usedBytes() = entries.values.sumOf { it.size }
    fun pendingCount() = pending.size

    /** Downloads songs because the person asked (they stay until removed). */
    fun download(tracks: List<Track>) {
        tracks.filter { it.sourceId != "local" }.forEach {
            if (!entries.containsKey(it.key)) pending[it.key] = true
            else entries[it.key] = entries[it.key]!!.copy(manual = true)
        }
        save()
        changed()
        kick(MusicPrefs(context).downloadsWifiOnly)
    }

    fun remove(keys: Collection<String>) {
        keys.forEach { k ->
            pending.remove(k)
            entries.remove(k)?.let { File(it.file).delete() }
        }
        save()
        changed()
    }

    fun removeAll() = remove(entries.keys.toList() + pending.keys.toList())

    fun forgetSource(sourceId: String) = remove((entries.keys + pending.keys).filter { it.startsWith("$sourceId|") })

    private fun kick(wifiOnly: Boolean, charging: Boolean = false) {
        val c = Constraints.Builder()
            .setRequiredNetworkType(if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
            .setRequiresCharging(charging)
            .build()
        WorkManager.getInstance(context).enqueueUniqueWork(WORK, ExistingWorkPolicy.KEEP, OneTimeWorkRequestBuilder<DownloadWorker>().setConstraints(c).build())
    }

    /** Works out what smart downloads should hold now, removes what no longer fits, and fetches what's missing. */
    fun runSmart() {
        val prefs = MusicPrefs(context)
        if (!prefs.smartOn) {
            remove(entries.values.filter { !it.manual }.map { it.key })
            return
        }
        val lib = Library.get(context)
        val all = lib.merged().tracks.filter { it.sourceId != "local" }
        val byKey = all.associateBy { it.key }
        val wanted = mutableListOf<Track>()
        if (prefs.smartPlaylists.isNotEmpty()) {
            lib.merged().playlists.filter { it.key in prefs.smartPlaylists }.forEach { pl ->
                runCatching { lib.source(pl.sourceId)?.playlistTracks(pl) }.getOrNull()?.let { wanted += it }
            }
        }
        if (prefs.smartLiked) wanted += all.filter { it.liked }.sortedByDescending { it.added }
        if (prefs.smartMost) {
            val local = PlayLog.get(context).top(System.currentTimeMillis() - 30L * 86_400_000, 300).mapNotNull { byKey[it.first.key] }
            wanted += local + all.filter { it.playCount > 0 }.sortedByDescending { it.playCount }.take(200)
        }
        if (prefs.smartNew) wanted += all.filter { it.added > System.currentTimeMillis() - 14L * 86_400_000 }.sortedByDescending { it.added }
        val manualBytes = entries.values.filter { it.manual }.sumOf { it.size }
        val chosen = SmartPlan.choose(wanted.map { it.key to estimateBytes(it) }, prefs.smartLimit, manualBytes, entries.mapValues { it.value.size })
        val chosenSet = chosen.toSet()
        // smart copies that are no longer wanted
        remove(entries.values.filter { !it.manual && it.key !in chosenSet }.map { it.key })
        synchronized(pending) { pending.entries.removeAll { !it.value && it.key !in chosenSet } }
        chosen.filter { !entries.containsKey(it) && !pending.containsKey(it) }.forEach { pending[it] = false }
        save()
        changed()
        if (pending.isNotEmpty()) kick(prefs.smartWifiOnly, prefs.smartChargingOnly)
    }

    private fun estimateBytes(t: Track): Long {
        entries[t.key]?.let { return it.size }
        val q = MusicPrefs(context).downloadQuality.toIntOrNull()
        val kbps = q ?: if (t.bitrate > 0) t.bitrate else 900
        val secs = if (t.durationMs > 0) t.durationMs / 1000 else 240
        return kbps * 1000L / 8 * secs
    }

    /** Called by the worker: downloads everything waiting, one song at a time. */
    internal fun work(stopped: () -> Boolean) {
        lastProblem = null
        while (!stopped()) {
            val (key, manual) = synchronized(pending) { pending.entries.firstOrNull()?.toPair() } ?: break
            val t = Library.get(context).track(key)
            if (t == null) { pending.remove(key); continue }
            now = t.title
            changed()
            try {
                val f = fetch(t)
                entries[key] = Entry(key, f.absolutePath, f.length(), manual, System.currentTimeMillis())
                pending.remove(key)
            } catch (e: Exception) {
                lastProblem = "${t.title}: ${if (e is NoSpace) e.message else Library.friendly(e)}"
                // no connection or no room: the rest wait for next time (nothing is forgotten); anything else skips this song
                if (e is NoSpace || e is java.net.UnknownHostException || e is java.net.ConnectException || e is java.net.SocketTimeoutException || e is java.net.NoRouteToHostException) {
                    save()
                    break
                }
                pending.remove(key)
            }
            save()
            changed()
        }
        now = null
        changed()
    }

    private fun fetch(t: Track): File {
        val src = Library.get(context).source(t) ?: throw java.io.IOException("Its source was removed")
        val q = MusicPrefs(context).downloadQuality.toIntOrNull()
        val safe = t.key.replace(Regex("[^A-Za-z0-9._-]"), "_").takeLast(120)
        val target = File(dir, safe)
        val tmp = File(dir, "$safe.part")
        // room for the song, and some left over for the phone itself
        if (dir.usableSpace < estimateBytes(t) * 3 / 2 + 200L * 1024 * 1024) throw NoSpace()
        try {
            copyTo(t, src, q, tmp)
        } catch (e: Exception) {
            tmp.delete()
            throw if (e is java.io.IOException && dir.usableSpace < 50L * 1024 * 1024) NoSpace() else e
        }
        if (tmp.length() < 1024) { tmp.delete(); throw java.io.IOException("The file came back empty") }
        tmp.renameTo(target)
        return target
    }

    class NoSpace : java.io.IOException("This phone is nearly full, so downloads have stopped")

    private fun copyTo(t: Track, src: org.plentysoftware.music.sources.Source, q: Int?, tmp: File) {
        if (t.location.isNotEmpty() && src is FolderSource && src.account.kind == "smb") {
            val (input, _) = src.openSmb(t.location)
            input.use { i -> tmp.outputStream().use { o -> i.copyTo(o, 64 * 1024) } }
        } else {
            val info = src.stream(t, q)
            val conn = openChecked(info.url, info.headers)
            try {
                if (conn.responseCode >= 400) throw Http.HttpException(conn.responseCode, "The server wouldn't send it (${conn.responseCode})")
                conn.inputStream.use { i -> tmp.outputStream().use { o -> i.copyTo(o, 64 * 1024) } }
            } finally {
                conn.disconnect()
            }
        }
    }

    /** Opens a song's address: plain http only at home, and every redirect is checked the same way (its key is in it). */
    private fun openChecked(url: String, headers: Map<String, String>): HttpURLConnection {
        var at = url
        repeat(6) {
            if (!Net.allowed(at)) throw java.io.IOException(Net.HTTP_AWAY)
            val conn = URL(at).openConnection() as HttpURLConnection
            conn.connectTimeout = 15_000
            conn.readTimeout = 60_000
            conn.instanceFollowRedirects = false
            headers.forEach { (k, v) -> conn.setRequestProperty(k, v) }
            val code = conn.responseCode
            if (code !in 300..399 || code == 304) return conn
            val to = conn.getHeaderField("Location")
            conn.disconnect()
            if (to == null) throw java.io.IOException("The server wouldn't send it ($code)")
            at = URL(URL(at), to).toString()
        }
        throw java.io.IOException("The server kept sending Plenty Music somewhere else")
    }

    fun scheduleSmart() {
        val wm = WorkManager.getInstance(context)
        if (!MusicPrefs(context).smartOn) {
            wm.cancelUniqueWork(SMART)
            return
        }
        val c = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()
        wm.enqueueUniquePeriodicWork(SMART, ExistingPeriodicWorkPolicy.UPDATE, PeriodicWorkRequestBuilder<SmartWorker>(6, TimeUnit.HOURS).setConstraints(c).build())
    }

    companion object {
        private const val WORK = "plenty-music-downloads"
        private const val SMART = "plenty-music-smart"
        @Volatile private var instance: Downloads? = null
        fun get(context: Context) = instance ?: synchronized(this) { instance ?: Downloads(context.applicationContext).also { instance = it } }
    }
}

class DownloadWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
    override fun doWork(): Result {
        Downloads.get(applicationContext).work { isStopped }
        return Result.success()
    }
}

class SmartWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
    override fun doWork(): Result {
        Downloads.get(applicationContext).runSmart()
        return Result.success()
    }
}

/** Picking smart downloads: in priority order, no repeats, never over the limit. Kept apart so it can be tested. */
object SmartPlan {
    /** "25"/"50"/"100"/"250" songs, or "1g"/"2g"/"5g"/"10g". */
    fun choose(wanted: List<Pair<String, Long>>, limit: String, manualBytes: Long, known: Map<String, Long> = emptyMap()): List<String> {
        val songLimit = limit.toIntOrNull()
        val byteLimit = if (limit.endsWith("g")) (limit.removeSuffix("g").toLongOrNull() ?: 2) * 1_000_000_000L - manualBytes else Long.MAX_VALUE
        val out = LinkedHashSet<String>()
        var bytes = 0L
        for ((key, est) in wanted) {
            if (key in out) continue
            if (songLimit != null && out.size >= songLimit) break
            val size = known[key] ?: est
            if (bytes + size > byteLimit) continue
            out += key
            bytes += size
        }
        return out.toList()
    }
}
