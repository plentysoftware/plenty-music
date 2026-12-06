package org.plentysoftware.music.connect

import android.content.Context
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import org.plentysoftware.connect.Connect
import org.plentysoftware.music.MusicPrefs

/**
 * What the household's Plenty Connect server can do, from its hello's `features` (Plenty Connect 0.20.0 and later).
 * Never guessed from a version number: a server without a feature in its list (or without the list at all) doesn't
 * have it, and a 404 from it means the same. Asked at most every few hours, never on the screen's thread.
 */
object ServerFeatures {
    /** Signing in to the household's Jellyfin through Plenty Connect (GET /api/v1/music/accounts, POST .../link). */
    const val MUSIC_ACCOUNTS = "music-accounts"

    /** Carry on elsewhere (PUT/GET /api/v1/music/nowplaying). */
    const val NOW_PLAYING = "nowplaying"

    private const val KEY = "server_features"
    private const val AT = "server_features_at"
    private const val EVERY_MS = 6 * 3_600_000L

    @Volatile private var cached: Set<String>? = null

    private fun st(c: Context) = c.applicationContext.getSharedPreferences(MusicPrefs.STATE_FILE, Context.MODE_PRIVATE)

    /** Whether the server has [feature]. Says hello first when the last answer is old. Off the main thread. */
    fun has(c: Context, feature: String, fresh: Boolean = false): Boolean = feature in features(c, fresh)

    /** What the server said last time, without asking again (for the screen's thread). */
    fun known(c: Context, feature: String): Boolean = feature in (cached ?: st(c).getStringSet(KEY, null).orEmpty())

    fun features(c: Context, fresh: Boolean = false): Set<String> {
        if (!MusicConnect.joined(c)) return emptySet()
        val p = st(c)
        val at = p.getLong(AT, 0)
        val now = System.currentTimeMillis()
        if (!fresh && now - at in 0 until EVERY_MS) return cached ?: p.getStringSet(KEY, null).orEmpty().also { cached = it }
        return try {
            val hello = Connect.client(c).hello()
            val list = (hello["features"] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.contentOrNull }?.toSet().orEmpty()
            p.edit().putStringSet(KEY, list).putLong(AT, now).apply()
            cached = list
            list
        } catch (_: Exception) {
            // unreachable just now: what it said last time
            cached ?: p.getStringSet(KEY, null).orEmpty()
        }
    }

    /** A 404 or 405 from a feature's address: the server hasn't got it after all (asked again next time). */
    fun missing(c: Context) {
        cached = null
        st(c).edit().remove(AT).apply()
    }

    /** Left the server, or joined another: ask the next one. */
    fun forget(c: Context) {
        cached = null
        st(c).edit().remove(KEY).remove(AT).apply()
    }
}
