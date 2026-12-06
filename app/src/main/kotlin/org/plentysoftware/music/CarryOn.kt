package org.plentysoftware.music

import android.content.Context
import android.os.Build
import androidx.media3.common.util.UnstableApi
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import org.plentysoftware.connect.Connect
import org.plentysoftware.music.connect.MusicConnect
import org.plentysoftware.music.connect.ServerFeatures
import org.plentysoftware.music.player.MusicPlayer
import java.util.UUID
import java.util.concurrent.Executors

/**
 * Carry on elsewhere: what's playing is kept on Plenty Connect (the song list, the song and how far in), so another
 * phone or tablet of yours can pick up at the same spot. Only for people on a Plenty Connect server, and only
 * between their own devices. Songs are matched by their server (the same Jellyfin on both) or by name.
 *
 * Needs Plenty Connect's /api/v1/music/nowplaying (0.20.0, "nowplaying" in its hello's features); with an older
 * server nothing is sent and nothing is shown.
 */
@UnstableApi
object CarryOn {
    @Serializable
    data class Item(val server: String, val id: String, val title: String, val artist: String = "", val album: String = "", val durationMs: Long = 0)

    @Serializable
    data class Session(
        val deviceId: String = "",
        val device: String = "",
        val items: List<Item> = emptyList(),
        val index: Int = 0,
        val positionMs: Long = 0,
        val at: Long = 0,
        val from: String = "",
    )

    /** Another device's session, with its songs found in this phone's library. */
    data class Elsewhere(val device: String, val keys: List<String>, val index: Int, val positionMs: Long, val from: String, val at: Long)

    private val io = Executors.newSingleThreadScheduledExecutor()
    @Volatile private var lastSent = 0L
    /** What went last (queue, song, paused or playing): a pause that changes nothing isn't sent again. */
    @Volatile private var lastSig = ""
    /** The newest report held back by the 15-second limit; it goes when the 15 seconds are up. */
    @Volatile private var held: (() -> Unit)? = null
    @Volatile private var heldScheduled = false
    @Volatile private var latest: Elsewhere? = null
    @Volatile private var fetchedAt = 0L
    @Volatile private var dismissedAt = 0L

    /** The server takes at most this many songs, and only ids like this (Plenty Connect 0.20.0). */
    const val MAX_ITEMS = 400
    private val DEVICE_ID = Regex("^[A-Za-z0-9_-]{8,64}$")
    private const val EVERY_MS = 15_000L

    private fun prefs(c: Context) = c.applicationContext.getSharedPreferences(MusicPrefs.FILE, Context.MODE_PRIVATE)

    /** On by default; Settings › Home and Library can turn it off (then nothing is sent or shown). */
    fun enabled(c: Context) = prefs(c).getBoolean("carry_on", true)
    fun setEnabled(c: Context, on: Boolean) { prefs(c).edit().putBoolean("carry_on", on).apply(); if (!on) latest = null }

    /** A random id made once on this install (this phone's own: it never goes to another phone). */
    fun deviceId(c: Context): String {
        val p = MusicPrefs(c)
        p.state("carry_device")?.takeIf { isDeviceId(it) }?.let { return it }
        return UUID.randomUUID().toString().also { p.setState("carry_device", it) }
    }

    fun isDeviceId(s: String) = DEVICE_ID.matches(s)

    fun deviceName(): String = listOf(Build.MANUFACTURER.replaceFirstChar { it.uppercase() }, Build.MODEL).distinct()
        .joinToString(" ").replace(Regex("^(Google|Samsung) \\1", RegexOption.IGNORE_CASE), "$1").trim()

    /** Where a song comes from, the same on every phone of the person (the server's address and their user on it). */
    fun serverKey(a: Account?): String = when {
        a == null || a.kind == "local" -> "phone"
        else -> a.kind + ":" + a.url.trim().trimEnd('/').lowercase() + "#" + a.userId.ifEmpty { a.user }.lowercase()
    }

    /** The songs around [index] the server keeps: up to 100 before and the rest after, never more than [MAX_ITEMS]. */
    fun window(size: Int, index: Int): IntRange {
        if (size <= 0) return IntRange.EMPTY
        val i = index.coerceIn(0, size - 1)
        val from = (i - 100).coerceAtLeast(0)
        val to = (from + MAX_ITEMS).coerceAtMost(size)
        return from until to
    }

    /**
     * Called by the player when the song, the queue or play/pause changes, while playing: sent at most every 15
     * seconds (a change inside the 15 seconds goes when they're up).
     */
    fun report(c: Context, keys: List<String>, index: Int, positionMs: Long, from: String) {
        if (!enabled(c) || keys.isEmpty() || Library.get(c).offline) return
        val app = c.applicationContext
        val send = { send(app, keys, index, positionMs, from, playing = true) }
        val wait = lastSent + EVERY_MS - System.currentTimeMillis()
        if (wait > 0) {
            held = send
            if (!heldScheduled) {
                heldScheduled = true
                io.schedule(Runnable { heldScheduled = false; held?.also { held = null }?.invoke() }, wait, java.util.concurrent.TimeUnit.MILLISECONDS)
            }
            return
        }
        held = null
        send()
    }

    /** Paused or stopped: sent once (straight away), unless nothing changed since the last one. */
    fun flush(c: Context, keys: List<String>, index: Int, positionMs: Long, from: String) {
        if (!enabled(c) || keys.isEmpty() || Library.get(c).offline) return
        held = null
        send(c.applicationContext, keys, index, positionMs, from, playing = false)
    }

    private fun send(app: Context, keys: List<String>, index: Int, positionMs: Long, from: String, playing: Boolean) {
        // the same song, paused at the same spot: nothing new to say
        val sig = "${keys.size}|${keys.getOrNull(index)}|$index|${if (playing) "p" else positionMs / 1000}"
        if (!playing && sig == lastSig) return
        lastSig = sig
        lastSent = System.currentTimeMillis()
        io.execute {
            if (!MusicConnect.joined(app) || !ServerFeatures.has(app, ServerFeatures.NOW_PLAYING)) return@execute
            val lib = Library.get(app)
            val range = window(keys.size, index)
            val picked = range.mapNotNull { i -> lib.track(keys[i])?.let { t -> i to Item(serverKey(lib.account(t.sourceId)), t.id, t.title, t.artist, t.album, t.durationMs) } }
            if (picked.isEmpty()) return@execute
            val at = picked.indexOfFirst { it.first >= index }.let { if (it < 0) picked.size - 1 else it }
            val s = Session(deviceId(app), deviceName(), picked.map { it.second }.take(MAX_ITEMS), at, positionMs.coerceAtLeast(0), System.currentTimeMillis(), from.take(100))
            try {
                Connect.client(app).call("PUT", "/api/v1/music/nowplaying", Http.json.encodeToJsonElement(Session.serializer(), s))
            } catch (e: org.plentysoftware.connect.ConnectClient.ConnectException) {
                if (e.status == 404 || e.status == 405) ServerFeatures.missing(app)
            } catch (_: Exception) {
                // offline: the next change sends it
            }
        }
    }

    /** Asks the server what's playing on the person's other devices (at most every 2 minutes); [done] on the main thread. */
    fun refresh(c: Context, done: () -> Unit) {
        if (!enabled(c) || Library.get(c).offline) return
        if (System.currentTimeMillis() - fetchedAt < 120_000) return
        fetchedAt = System.currentTimeMillis()
        val app = c.applicationContext
        io.execute {
            if (!MusicConnect.joined(app) || !ServerFeatures.has(app, ServerFeatures.NOW_PLAYING)) return@execute
            val sessions = try {
                val r = Connect.client(app).call("GET", "/api/v1/music/nowplaying").obj()?.get("sessions") ?: return@execute
                Http.json.decodeFromJsonElement(ListSerializer(Session.serializer()), r)
            } catch (e: org.plentysoftware.connect.ConnectClient.ConnectException) {
                if (e.status == 404 || e.status == 405) ServerFeatures.missing(app)
                return@execute
            } catch (_: Exception) {
                return@execute
            }
            val me = deviceId(app)
            val other = sessions.filter { it.deviceId != me && System.currentTimeMillis() - it.at < 7L * 86_400_000 }.maxByOrNull { it.at }
            latest = other?.let { resolve(app, it) }
            android.os.Handler(android.os.Looper.getMainLooper()).post(done)
        }
    }

    /** The newest session from another device, if it's newer than the last thing played here. */
    fun elsewhere(c: Context): Elsewhere? {
        if (!enabled(c)) return null
        val e = latest ?: return null
        if (e.at <= dismissedAt) return null
        val lastHere = PlayLog.get(c).all().lastOrNull()?.at ?: 0L
        return if (e.at > lastHere) e else null
    }

    fun dismiss() { dismissedAt = latest?.at ?: System.currentTimeMillis() }

    /** Finds the other device's songs here: same server first, then by title and artist. */
    fun resolve(c: Context, s: Session): Elsewhere? {
        val lib = Library.get(c)
        val byServer = lib.accounts.filter { it.enabled }.associateBy { serverKey(it) }
        val index by lazy { Match.Index(lib.merged().tracks) }
        val keys = s.items.map { item ->
            byServer[item.server]?.let { a -> lib.track("${a.id}|${item.id}")?.key }
                ?: index.find(Match.Wanted(item.title, item.artist, item.album, item.durationMs, "")).let { r ->
                    if (r.track != null && r.level != Match.Level.NONE && r.level != Match.Level.UNSURE) r.track.key else null
                }
        }
        val playing = keys.getOrNull(s.index) ?: return null
        val kept = keys.filterNotNull()
        return Elsewhere(s.device.ifEmpty { "another device" }, kept, kept.indexOf(playing).coerceAtLeast(0), s.positionMs, s.from, s.at)
    }

    fun playHere(c: Context, e: Elsewhere) {
        val lib = Library.get(c)
        val tracks = e.keys.mapNotNull { lib.track(it) }
        if (tracks.isEmpty()) return
        val start = e.index.coerceIn(0, tracks.size - 1)
        MusicPlayer.play(c, tracks, start, e.from.ifEmpty { "Carried on from ${e.device}" })
        MusicPlayer.exo.seekTo(start, e.positionMs.coerceAtLeast(0))
        dismiss()
    }
}
