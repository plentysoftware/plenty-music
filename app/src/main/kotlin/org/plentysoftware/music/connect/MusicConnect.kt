package org.plentysoftware.music.connect

import android.content.Context
import org.plentysoftware.connect.Connect
import org.plentysoftware.music.Http
import org.plentysoftware.music.MusicPrefs
import org.plentysoftware.music.a
import org.plentysoftware.music.bool
import org.plentysoftware.music.listen.Found
import org.plentysoftware.music.listen.ListenHistory
import org.plentysoftware.music.listen.foundFrom
import org.plentysoftware.music.o
import org.plentysoftware.music.obj
import org.plentysoftware.music.str
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * The music parts of Plenty Connect, the household server: requests to Lidarr (its key never leaves the server),
 * Music Assistant speakers set up once for everyone, and "open in" link lookups with one key and a shared cache.
 * Every call is optional: with no server, Plenty Music does without or uses its own settings.
 */
object MusicConnect {
    data class Config(
        val requests: Boolean,
        val wholeArtist: Boolean,
        val approval: Boolean,
        val maUrl: String?,
        val maToken: String?,
        val links: Boolean,
        val why: String?,
    )

    @Volatile private var cached: Pair<Long, Config>? = null

    /** What Plenty Music keeps on the household's server, in words (Settings › Plenty Connect, and the welcome). */
    val KINDS = listOf(
        "finds" to "Songs you found with Listen, and music requests",
        "nowplaying" to "What's playing, so another phone or tablet of yours can carry on",
        "settings" to "Your music sources, pins and Plenty Music settings (in this phone's backups on the server)",
    )

    fun joined(context: Context) = runCatching { Connect.client(context).isJoined }.getOrDefault(false)

    /** What the household's server offers (cached for 10 minutes). Null when not joined or unreachable. */
    fun config(context: Context, fresh: Boolean = false): Config? {
        if (!joined(context)) return null
        cached?.let { (at, c) -> if (!fresh && System.currentTimeMillis() - at < 600_000) return c }
        return try {
            val r = Connect.client(context).call("GET", "/api/v1/music/config").obj()
            val c = Config(
                requests = r.bool("requests"), wholeArtist = r.bool("wholeArtist"), approval = r.bool("approval"),
                maUrl = r.o("musicAssistant").str("url").ifEmpty { null }, maToken = r.o("musicAssistant").str("token").ifEmpty { null },
                links = r.bool("links"), why = r.str("why").ifEmpty { null },
            )
            cached = System.currentTimeMillis() to c
            c
        } catch (_: Exception) {
            null
        }
    }

    data class RequestResult(val ok: Boolean, val message: String)

    /** Asks the household's Lidarr for a song (its single, else its album), an album, or everything by an artist. */
    fun request(context: Context, kind: String, title: String, artist: String, album: String, isrc: String = ""): RequestResult = try {
        val r = Connect.client(context).call("POST", "/api/v1/music/requests", buildJsonObject {
            put("kind", kind); put("title", title); put("artist", artist); put("album", album); put("isrc", isrc)
        }).obj()
        RequestResult(true, r.str("message").ifEmpty { "Requested" })
    } catch (e: Exception) {
        RequestResult(false, problemWords(e, "The request couldn't be sent"))
    }

    data class MyRequest(val title: String, val artist: String, val kind: String, val status: String, val at: Long)

    fun myRequests(context: Context): List<MyRequest> = try {
        Connect.client(context).call("GET", "/api/v1/music/requests").obj().a("requests").mapNotNull { it.obj() }.map {
            MyRequest(it.str("title"), it.str("artist"), it.str("kind"), it.str("status"), it.str("at").toLongOrNull() ?: 0)
        }
    } catch (_: Exception) {
        emptyList()
    }

    /** "Open in" links from the server (it keeps the Odesli key and a cache); null to fall back. */
    fun links(context: Context, f: Found): Map<String, String>? {
        val c = config(context) ?: return null
        if (!c.links) return null
        return try {
            val r = Connect.client(context).call("POST", "/api/v1/music/links", buildJsonObject {
                put("title", f.title); put("artist", f.artist); put("isrc", f.isrc)
                put("appleMusic", f.links["appleMusic"] ?: ""); put("spotify", f.links["spotify"] ?: "")
            }).obj().o("links") ?: return null
            r.keys.associateWith { r.str(it) }.filterValues { it.isNotEmpty() }
        } catch (_: Exception) {
            null
        }
    }

    /** Music Assistant: the household's (from Plenty Connect) or the one set on this phone. */
    fun musicAssistant(context: Context): Pair<String, String>? {
        val prefs = MusicPrefs(context)
        if (prefs.maFromConnect) config(context)?.let { c -> if (c.maUrl != null && c.maToken != null) return c.maUrl to c.maToken }
        return if (prefs.maUrl.isNotBlank()) prefs.maUrl to prefs.maToken else null
    }

    fun forget() { cached = null }

    /** Song finds, saved to the server too so they're on every phone of yours. True when the server has it. */
    fun saveFound(context: Context, f: Found): Boolean {
        if (!joined(context)) return false
        return runCatching {
            Connect.client(context).call("POST", "/api/v1/music/finds", Http.json.encodeToJsonElement(Found.serializer(), f))
            ListenHistory.get(context).markSent(f)
        }.isSuccess
    }

    /** "Not there yet": a server from before finds could be read back or taken off (Plenty Connect 0.11 and older). */
    private fun missing(e: Throwable) = (e as? org.plentysoftware.connect.ConnectClient.ConnectException)?.status.let { it == 404 || it == 405 }

    /** The server's reasons that have plain words of their own (when it sent none of its own). */
    private val REASONS = setOf(
        org.plentysoftware.connect.ConnectProblem.TOO_BIG, org.plentysoftware.connect.ConnectProblem.FULL,
        org.plentysoftware.connect.ConnectProblem.PRIVATE_ONLY, org.plentysoftware.connect.ConnectProblem.TAKEN,
        org.plentysoftware.connect.ConnectProblem.VIEW_ONLY, org.plentysoftware.connect.ConnectProblem.NOT_OWNER,
    )

    /**
     * What went wrong, in plain words for Settings › Plenty Connect: the server's own words, or for a reason it gave
     * without any ("full", "too-big"...) the shared plain words, never "The server answered 507."
     */
    fun problemWords(e: Throwable, fallback: String): String {
        val c = e as? org.plentysoftware.connect.ConnectClient.ConnectException
        if (c != null && c.code in REASONS && (c.message.isNullOrBlank() || c.message!!.startsWith("The server answered"))) {
            return org.plentysoftware.connect.ConnectProblem.wordsFor(c.code)
        }
        return e.message?.takeIf { it.isNotBlank() } ?: fallback
    }

    /**
     * Keeps the person's finds the same here and on the server: sends what the server hasn't got, takes off what was
     * removed here, and brings in what other phones of theirs (or this phone before a reinstall) found.
     * Returns a problem to show, or null.
     */
    fun syncFinds(context: Context): String? {
        if (!joined(context)) return null
        val hist = ListenHistory.get(context)
        if (!MusicPrefs(context).listenHistory) return null
        val client = Connect.client(context)
        // 1. what this phone found that the server hasn't got (made offline, or before joining)
        for (f in hist.unsent().take(500)) {
            try {
                client.call("POST", "/api/v1/music/finds", Http.json.encodeToJsonElement(Found.serializer(), f))
                hist.markSent(f)
            } catch (e: Exception) {
                return problemWords(e, "Finds couldn't be sent")
            }
        }
        // 2. finds taken off the list here
        val gone = hist.removedHere()
        if (gone.isNotEmpty()) {
            try {
                client.call("POST", "/api/v1/music/finds/remove", buildJsonObject {
                    put("finds", kotlinx.serialization.json.buildJsonArray {
                        gone.forEach { k -> add(buildJsonObject { put("at", k.substringBefore('|').toLongOrNull() ?: 0L); put("title", k.substringAfter('|')) }) }
                    })
                })
                hist.forgetRemoved(gone)
            } catch (e: Exception) {
                if (!missing(e)) return problemWords(e, "Finds couldn't be taken off the server")
                // an older server can't take finds off yet: kept here, so they're sent when it can
            }
        }
        // 3. the person's finds from the server
        try {
            val list = client.call("GET", "/api/v1/music/finds").obj().a("finds").mapNotNull { it.obj() }.map { foundFrom(it) }
            hist.merge(list)
        } catch (e: Exception) {
            if (!missing(e)) return problemWords(e, "Finds couldn't be fetched")
        }
        return null
    }
}
