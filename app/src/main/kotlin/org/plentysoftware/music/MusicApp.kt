package org.plentysoftware.music

import android.content.Context
import org.plentysoftware.music.listen.Found
import org.plentysoftware.music.listen.ListenHistory
import org.plentysoftware.share.PlentyDataSource
import org.plentysoftware.share.PlentyExport
import kotlinx.serialization.Serializable
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class MusicApp : org.fossify.commons.FossifyApp() {
    override fun onCreate() {
        super.onCreate()
        org.plentysoftware.share.PlentyData.app = MusicData
        Library.get(this).ensureLocal()
        org.plentysoftware.connect.ConnectSync.register(this) { c, _, done ->
            // the only things kept on the server for Plenty Music are song finds and requests; the music itself
            // stays on Jellyfin, Emby or wherever it lives
            org.fossify.commons.helpers.ensureBackgroundThread {
                val retried = runCatching { ListenHistory.get(c).retryOffline(c) }.getOrDefault(0)
                if (retried > 0) ListenHistory.get(c).all().take(retried).forEach { org.plentysoftware.music.connect.MusicConnect.saveFound(c, it) }
                done(null)
            }
        }
        org.plentysoftware.welcome.PlentyWelcome.connectKinds = listOf("finds" to "Songs you found with Listen, and music requests")
        org.plentysoftware.welcome.PlentyWelcome.privacyNote = "Listen" to
            "When you tap Listen, a short fingerprint of the sound (not the recording) goes to the song finder you choose. Nothing is sent until you tap it."
        Downloads.get(this).scheduleSmart()
    }
}

/** Move your data: your sources, settings, song finds and play history, in one file (playlists stay on your servers). */
object MusicData : PlentyDataSource {
    override val appName = "Plenty Music"
    override val kind = "music"

    @Serializable
    data class Bundle(
        val app: String = "music",
        val version: Int = 1,
        val accounts: List<Account> = emptyList(),
        val settings: Map<String, String> = emptyMap(),
        val finds: List<Found> = emptyList(),
        val plays: List<PlayLog.Play> = emptyList(),
    )

    override fun export(context: Context): PlentyExport {
        val prefs = context.getSharedPreferences("music", Context.MODE_PRIVATE).all.mapValues { (_, v) ->
            when (v) { is Set<*> -> "set:" + v.joinToString("\u001f"); else -> "${v!!::class.simpleName}:$v" }
        }
        val b = Bundle(accounts = Library.get(context).accounts.filter { it.kind != "local" }, settings = prefs,
            finds = ListenHistory.get(context).all(), plays = PlayLog.get(context).all())
        val name = "plenty-music-" + SimpleDateFormat("yyyy-MM-dd-HHmm", Locale.US).format(Date()) + ".json"
        return PlentyExport(name, "application/json", Http.json.encodeToString(Bundle.serializer(), b).toByteArray())
    }

    override fun import(context: Context, bytes: ByteArray, name: String?): String {
        val b = try {
            Http.json.decodeFromString(Bundle.serializer(), String(bytes))
        } catch (_: Exception) {
            throw IllegalArgumentException("That isn't a Plenty Music file. To bring in a playlist, use Import a playlist in Library.")
        }
        val lib = Library.get(context)
        b.accounts.forEach { a -> if (lib.accounts.none { it.url == a.url && it.user == a.user && it.kind == a.kind }) lib.addOrUpdate(a) }
        val e = context.getSharedPreferences("music", Context.MODE_PRIVATE).edit()
        b.settings.forEach { (k, raw) ->
            val type = raw.substringBefore(':')
            val v = raw.substringAfter(':')
            when (type) {
                "set" -> e.putStringSet(k, v.split('\u001f').filter { it.isNotEmpty() }.toSet())
                "Boolean" -> e.putBoolean(k, v == "true")
                "Int" -> v.toIntOrNull()?.let { e.putInt(k, it) }
                "Long" -> v.toLongOrNull()?.let { e.putLong(k, it) }
                "Float" -> v.toFloatOrNull()?.let { e.putFloat(k, it) }
                else -> e.putString(k, v)
            }
        }
        e.apply()
        val hist = ListenHistory.get(context)
        b.finds.reversed().forEach { hist.add(it) }
        if (PlayLog.get(context).all().isEmpty()) {
            val f = java.io.File(context.filesDir, "plays.jsonl")
            f.writeText(b.plays.joinToString("\n") { Http.json.encodeToString(PlayLog.Play.serializer(), it) } + "\n")
        }
        lib.refresh()
        return "Added ${b.accounts.size} sources, your settings, ${b.finds.size} song finds and ${b.plays.size} plays"
    }
}
