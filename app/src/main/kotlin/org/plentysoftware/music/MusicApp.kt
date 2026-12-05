package org.plentysoftware.music

import android.content.Context
import org.plentysoftware.music.listen.Found
import org.plentysoftware.music.listen.ListenHistory
import org.plentysoftware.music.sources.Source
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
        org.fossify.commons.helpers.ensureBackgroundThread { MusicPrefs(this).lockSecrets() }
        org.plentysoftware.connect.ConnectSync.register(this) { c, _, done ->
            // the only things kept on the server for Plenty Music are song finds and requests; the music itself
            // stays on Jellyfin, Emby or wherever it lives
            org.fossify.commons.helpers.ensureBackgroundThread {
                runCatching { ListenHistory.get(c).retryOffline(c) }
                val problem = runCatching { org.plentysoftware.music.connect.MusicConnect.syncFinds(c) }.getOrElse { it.message ?: "Finds couldn't be synced" }
                done(problem)
            }
        }
        org.plentysoftware.connect.Connect.onLeft = { c ->
            ListenHistory.get(c).forgetServer()
            org.plentysoftware.music.connect.MusicConnect.forget()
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
        val prefs = context.getSharedPreferences("music", Context.MODE_PRIVATE).all.filterValues { it != null }.mapValues { (k, v) ->
            when {
                v is Set<*> -> "set:" + v.joinToString("\u001f")
                // keys are locked to this phone: the file carries them open, so they work on the new phone
                k in MusicPrefs.SECRETS && v is String -> "String:" + Secrets.open(v)
                else -> "${v!!::class.simpleName}:$v"
            }
        // left out: this phone's own state, and its own ids (Carry on's device id, the Listen widget's key)
        }.filterKeys { !it.startsWith("problem_") && !it.startsWith("refresh_") && !it.startsWith("skipped_") && it != "carry_device" && it != "listen_widget_key" }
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
        var added = 0
        b.accounts.filter { it.kind in Source.KINDS && it.kind != "local" }.forEach { a ->
            if (lib.accounts.none { it.url == a.url && it.user == a.user && it.kind == a.kind }) {
                // never replace a different source that happens to have the same id
                val id = if (lib.account(a.id) != null || a.id.isBlank()) java.util.UUID.randomUUID().toString() else a.id
                lib.addOrUpdate(a.copy(id = id))
                added++
            }
        }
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
                else -> e.putString(k, if (k in MusicPrefs.SECRETS) Secrets.lock(v) else v)
            }
        }
        e.apply()
        val finds = ListenHistory.get(context).merge(b.finds.filter { it.title.isNotBlank() }.take(500), fromServer = false)
        val plays = PlayLog.get(context).importIfEmpty(b.plays)
        lib.refresh()
        org.plentysoftware.connect.ConnectSync.soon(context)
        return "Added ${context.fmtCount(added, "source")}, your settings, ${context.fmtCount(finds, "song find")} and ${context.fmtCount(plays, "play")}"
    }
}
