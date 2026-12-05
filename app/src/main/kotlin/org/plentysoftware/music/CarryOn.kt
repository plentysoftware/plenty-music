package org.plentysoftware.music

import android.content.Context
import android.os.Build
import androidx.media3.common.util.UnstableApi
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import org.plentysoftware.connect.Connect
import org.plentysoftware.music.connect.MusicConnect
import org.plentysoftware.music.player.MusicPlayer
import java.util.UUID
import java.util.concurrent.Executors

/**
 * Carry on elsewhere: what's playing is kept on Plenty Connect (the song list, the song and how far in), so another
 * phone or tablet of yours can pick up at the same spot. Only for people on a Plenty Connect server, and only
 * between their own devices. Songs are matched by their server (the same Jellyfin on both) or by name.
 *
 * Needs Plenty Connect's /api/v1/music/nowplaying; an older server answers 404 and nothing is shown.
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

    private val io = Executors.newSingleThreadExecutor()
    @Volatile private var lastSent = 0L
    @Volatile private var pending = false
    @Volatile private var latest: Elsewhere? = null
    @Volatile private var fetchedAt = 0L
    @Volatile private var dismissedAt = 0L

    private fun prefs(c: Context) = c.applicationContext.getSharedPreferences("music", Context.MODE_PRIVATE)

    /** On by default; Settings › Home and Library can turn it off (then nothing is sent or shown). */
    fun enabled(c: Context) = prefs(c).getBoolean("carry_on", true)
    fun setEnabled(c: Context, on: Boolean) { prefs(c).edit().putBoolean("carry_on", on).apply(); if (!on) latest = null }

    fun deviceId(c: Context): String = prefs(c).getString("carry_device", null) ?: UUID.randomUUID().toString().also { prefs(c).edit().putString("carry_device", it).apply() }

    fun deviceName(): String = listOf(Build.MANUFACTURER.replaceFirstChar { it.uppercase() }, Build.MODEL).distinct()
        .joinToString(" ").replace(Regex("^(Google|Samsung) \\1", RegexOption.IGNORE_CASE), "$1").trim()

    /** Where a song comes from, the same on every phone of the person (the server's address and their user on it). */
    fun serverKey(a: Account?): String = when {
        a == null || a.kind == "local" -> "phone"
        else -> a.kind + ":" + a.url.trim().trimEnd('/').lowercase() + "#" + a.userId.ifEmpty { a.user }.lowercase()
    }

    /** Called by the player when the song, the queue or play/pause changes. At most every 15 seconds. */
    fun report(c: Context, keys: List<String>, index: Int, positionMs: Long, from: String) {
        if (!enabled(c) || keys.isEmpty() || Library.get(c).offline) return
        val now = System.currentTimeMillis()
        if (now - lastSent < 15_000) { pending = true; return }
        lastSent = now
        pending = false
        val app = c.applicationContext
        io.execute {
            if (!MusicConnect.joined(app)) return@execute
            val lib = Library.get(app)
            // around the playing song: up to 100 before and 300 after
            val from0 = (index - 100).coerceAtLeast(0)
            val window = keys.subList(from0, (index + 300).coerceAtMost(keys.size))
            val items = window.mapNotNull { k -> lib.track(k)?.let { t -> Item(serverKey(lib.account(t.sourceId)), t.id, t.title, t.artist, t.album, t.durationMs) } }
            if (items.isEmpty()) return@execute
            val s = Session(deviceId(app), deviceName(), items, (index - from0).coerceIn(0, items.size - 1), positionMs, System.currentTimeMillis(), from)
            runCatching { Connect.client(app).call("PUT", "/api/v1/music/nowplaying", Http.json.encodeToJsonElement(Session.serializer(), s)) }
        }
    }

    /** Anything held back by the 15-second limit goes when the music pauses. */
    fun flush(c: Context, keys: List<String>, index: Int, positionMs: Long, from: String) {
        lastSent = 0
        report(c, keys, index, positionMs, from)
    }

    /** Asks the server what's playing on the person's other devices (at most every 2 minutes); [done] on the main thread. */
    fun refresh(c: Context, done: () -> Unit) {
        if (!enabled(c) || Library.get(c).offline) return
        if (System.currentTimeMillis() - fetchedAt < 120_000) return
        fetchedAt = System.currentTimeMillis()
        val app = c.applicationContext
        io.execute {
            if (!MusicConnect.joined(app)) return@execute
            val sessions = runCatching {
                val r = Connect.client(app).call("GET", "/api/v1/music/nowplaying").obj()?.get("sessions") ?: return@execute
                Http.json.decodeFromJsonElement(ListSerializer(Session.serializer()), r)
            }.getOrNull() ?: return@execute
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
