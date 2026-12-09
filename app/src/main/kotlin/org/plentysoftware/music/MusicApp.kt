package org.plentysoftware.music

import android.content.Context
import org.plentysoftware.music.listen.Found
import org.plentysoftware.music.connect.MusicConnect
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
        org.plentysoftware.share.PlentyBackups.schedule(this)
        // Music keeps its settings on Plenty Connect its own way (its connect/ sync)
        org.plentysoftware.connect.ConnectSettingsCopy.enabled = false
        // Plenty Music's own settings file, with every setting's default, so Move your data, settings files and phone
        // sync give a new phone all of them. Keys and tokens never go in it (the shared rules leave them out).
        org.plentysoftware.settings.PlentySettingsFile.addFile(MusicPrefs.FILE, MusicPrefs.DEFAULTS)
        // this phone's own (its speakers, offline mode) stay here; privacy switches a file can only turn off
        org.plentysoftware.settings.PlentySettingsFile.phoneOnly(MusicPrefs.FILE, *MusicPrefs.PHONE_ONLY.toTypedArray())
        MusicPrefs.PROTECTED.forEach { (k, safe) -> org.plentysoftware.settings.PlentySettingsFile.protect(MusicPrefs.FILE, k, safeValue = safe) }
        org.plentysoftware.settings.PlentySettingsRules.appTextRules = org.plentysoftware.settings.PlentySettingsRules.appTextRules + MusicPrefs.TEXT_RULES
        MusicPrefs(this).moveState()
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
            org.plentysoftware.music.connect.ServerFeatures.forget(c)
        }
        // Sync with your other phone (Settings › Plenty Connect › Other ways to sync): sources, pins and settings,
        // never the music itself
        org.plentysoftware.sync.PlentySync.register(this, MusicPhoneSync)
        org.plentysoftware.welcome.PlentyWelcome.connectKinds = MusicConnect.KINDS
        // Settings › Permissions: what each one is for, in Plenty Music's own words
        org.plentysoftware.settings.PlentyPermissions.why = mapOf(
            org.plentysoftware.settings.PlentyPermissions.MICROPHONE to "Listen hears the song playing near you, only while the Listen screen is listening. Nothing is recorded.",
            org.plentysoftware.settings.PlentyPermissions.AUDIO to "Plays the songs stored on this phone, alongside the music on your servers.",
            org.plentysoftware.settings.PlentyPermissions.STORAGE to "Plays the songs stored on this phone, alongside the music on your servers.",
            org.plentysoftware.settings.PlentyPermissions.NEARBY to "Knows when your car's Bluetooth connects (for car mode), and which speaker or headphones are playing (each keeps its own sound).",
            org.plentysoftware.settings.PlentyPermissions.CAMERA to "Scans QR codes: joining Plenty Connect, pairing with your other phone, and things sent to you once.",
            org.plentysoftware.settings.PlentyPermissions.NOTIFICATIONS to "Shows what's playing, with play, pause and skip, on the lock screen and in the notification shade.",
        )
        // Settings › Make it yours: the widgets, with how the app looks on your phone
        org.plentysoftware.settings.SharedPages.makeItYoursExtras = { c ->
            listOf(
                org.plentysoftware.settings.SettingsSection("Widgets", listOf(
                    org.plentysoftware.settings.SettingsRow.Note("Now playing (the cover, play, pause and skip) and a one-tap Listen button. Touch and hold your home screen, tap Widgets, and find Plenty Music."),
                    org.plentysoftware.settings.SettingsRow.Note("Listen in quick settings: swipe down twice, tap the pencil, and drag Listen in."),
                )),
            )
        }
        org.plentysoftware.welcome.PlentyWelcome.privacyNote = "Listen" to
            "When you tap Listen, a short fingerprint of the sound (not the recording) goes to the song finder you choose. Nothing is sent until you tap it."
        Downloads.get(this).scheduleSmart()
        // covers: plain http only at home, like songs
        CoverGuard.install(this)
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
        val prefs = context.getSharedPreferences(MusicPrefs.FILE, Context.MODE_PRIVATE).all.filterValues { it != null }.mapValues { (k, v) ->
            when {
                v is Set<*> -> "set:" + v.joinToString("\u001f")
                // keys are locked to this phone: the file carries them open, so they work on the new phone
                k in MusicPrefs.SECRETS && v is String -> "String:" + Secrets.open(v)
                else -> "${v!!::class.simpleName}:$v"
            }
        // left out: this phone's own state, and its own ids (Carry on's device id, the Listen widget's key)
        }.filterKeys { !MusicPrefs.isState(it) && it !in MusicPrefs.PHONE_ONLY }
        val b = Bundle(accounts = Library.get(context).accounts.filter { it.kind != "local" }, settings = prefs,
            finds = ListenHistory.get(context).all(), plays = PlayLog.get(context).all())
        val name = "plenty-music-" + SimpleDateFormat("yyyy-MM-dd-HHmm", Locale.US).format(Date()) + ".json"
        return PlentyExport(name, "application/json", Http.json.encodeToString(Bundle.serializer(), b).toByteArray())
    }

    /** A setting a Plenty Music file may bring in: one of its own (with its default), a key, a pin or a speaker's sound. */
    fun settingAllowed(k: String) = !MusicPrefs.isState(k) && k !in MusicPrefs.PHONE_ONLY &&
        (k in MusicPrefs.DEFAULTS || k in MusicPrefs.SECRETS || k == "pins" || MusicPrefs.PER_OUTPUT_PREFIXES.any { k.startsWith(it) && k.length <= 200 })

    private fun textAllowed(k: String, v: String): Boolean {
        if (v.length > 20_000 || v.any { it.code < 0x20 && it != '\n' && it != '\t' }) return false
        MusicPrefs.TEXT_RULES[k]?.let { return runCatching { it(v) }.getOrDefault(false) }
        return when {
            k == "pins" -> runCatching { Http.json.decodeFromString(kotlinx.serialization.builtins.ListSerializer(Pin.serializer()), v) }.isSuccess
            MusicPrefs.PER_OUTPUT_PREFIXES.any { k.startsWith(it) } -> speakerValueOk(k, v)
            else -> v.length <= 4000
        }
    }

    /** A speaker's or car's own sound: a preset's name, or ten slider levels from -12 to 12 dB. */
    fun speakerValueOk(k: String, v: String): Boolean = when {
        k.startsWith("eq_preset_") -> v in org.plentysoftware.music.player.Eq.PRESETS.keys || v == "Custom"
        k.startsWith("eq_custom_") -> v.split(',').let { p -> p.size == 10 && p.all { it.toFloatOrNull()?.let { f -> f in -12f..12f } == true } }
        else -> false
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
        val e = context.getSharedPreferences(MusicPrefs.FILE, Context.MODE_PRIVATE).edit()
        b.settings.forEach { (k, raw) ->
            // only Plenty Music's own settings, each as its own kind and a value it can use: never this phone's
            // state (another phone's Carry on id), nor anything a file made up
            if (!settingAllowed(k)) return@forEach
            val type = raw.substringBefore(':')
            val v = raw.substringAfter(':')
            val kind = MusicPrefs.DEFAULTS[k]
            when (type) {
                "set" -> if (kind == null || kind is Set<*>) e.putStringSet(k, v.split('\u001f').filter { it.isNotEmpty() && it.length <= 400 }.take(1000).toSet())
                // a privacy switch only ever turned off by a file (see MusicPrefs.PROTECTED)
                "Boolean" -> if ((kind == null || kind is Boolean) && MusicPrefs.fileMaySet(k, v == "true")) e.putBoolean(k, v == "true")
                "Int" -> if (kind == null || kind is Int) v.toIntOrNull()?.let { e.putInt(k, it) }
                "Long" -> if (kind == null || kind is Long) v.toLongOrNull()?.let { e.putLong(k, it) }
                "Float" -> if (kind == null || kind is Float) v.toFloatOrNull()?.takeIf { it.isFinite() }?.let { e.putFloat(k, it) }
                else -> if ((kind == null || kind is String) && textAllowed(k, v)) e.putString(k, if (k in MusicPrefs.SECRETS) Secrets.lock(v) else v)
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
