package org.plentysoftware.music

import android.content.Context
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import org.plentysoftware.sync.PlentySync
import org.plentysoftware.sync.PlentySyncSource

/**
 * Sync with your other phone (Settings › Plenty Connect › Other ways to sync): your music sources, your pins and
 * Plenty Music's settings. Never the music itself: songs stay on your servers (and downloads on each phone).
 *
 * A source goes with its sign-in, so it plays on the other phone straight away. That's why only the phone-to-phone way
 * is offered: it's end to end encrypted between your own two phones, while a sync folder could be left unlocked.
 * Songs on the phone ("On this phone") are each phone's own and never go.
 */
object MusicPhoneSync : PlentySyncSource {
    const val SOURCES = "musicsources"
    const val PINS = "musicpins"
    const val SETTINGS = "settings"
    private const val PINS_ID = "pins"

    override val collections = listOf(SOURCES, PINS, SETTINGS)

    /** Only between your own paired phones: sources carry their sign-ins. */
    override val ways = setOf(PlentySync.Way.PHONE)

    private val settings get() = PlentySync.settingsSource()

    // ------------------------------------------------------------------ the records

    /** A source as it goes to your other phone: everything it needs, sign-in included (opened from this phone's lock). */
    fun sourceData(a: Account): JsonObject = Http.json.encodeToJsonElement(Account.serializer(), a).jsonObject

    /** A source from your other phone (as [id] here, or its own id), or null if it isn't one this phone can use. */
    fun sourceFrom(data: JsonObject, id: String): Account? {
        val a = runCatching { Http.json.decodeFromJsonElement(Account.serializer(), data) }.getOrNull() ?: return null
        if (a.kind !in org.plentysoftware.music.sources.Source.KINDS || a.kind == "local") return null
        if (a.url.isBlank() || a.url.length > 2000 || a.name.length > 200) return null
        // the other phone's id where this phone has none for it yet, so pins naming it work here too
        return if (id.isNotBlank()) a.copy(id = id) else a
    }

    /** The same server and user on both phones is one source, even when each phone added it by itself. */
    fun sameSource(a: Account, b: Account) = a.kind == b.kind && a.user.equals(b.user, true) &&
        (a.url.trimEnd('/').equals(b.url.trimEnd('/'), true) || (a.awayUrl.isNotBlank() && a.awayUrl.trimEnd('/').equals(b.awayUrl.trimEnd('/'), true)))

    override fun records(context: Context, collection: String): Map<String, JsonObject> = when (collection) {
        SOURCES -> Library.get(context).accounts.filter { it.kind != "local" }.associate { a -> a.id to sourceData(a) }
        PINS -> mapOf(PINS_ID to buildJsonObject {
            put("pins", Http.json.encodeToJsonElement(ListSerializer(Pin.serializer()), Pins.all(context)))
        })
        SETTINGS -> settings.records(context, collection).mapValues { (_, v) -> withSpeakers(context, v) }
        else -> emptyMap()
    }

    override fun sharedIdOf(context: Context, collection: String, localId: String, data: JsonObject): String? = when (collection) {
        PINS -> PINS_ID
        SETTINGS -> settings.sharedIdOf(context, collection, localId, data)
        else -> null
    }

    override fun include(context: Context, collection: String, localId: String, data: JsonObject): Boolean =
        collection != SOURCES || Library.get(context).account(localId)?.kind != "local"

    override fun write(context: Context, collection: String, localId: String?, data: JsonObject): String? = when (collection) {
        SOURCES -> writeSource(context, localId, data)
        PINS -> {
            val list = (data["pins"] as? JsonArray)?.let { runCatching { Http.json.decodeFromJsonElement(ListSerializer(Pin.serializer()), it) }.getOrNull() }
            if (list == null) null else { Pins.replace(context, list); PINS_ID }
        }
        SETTINGS -> settings.write(context, collection, localId, data).also { speakersFrom(context, data) }
        else -> null
    }

    private fun writeSource(context: Context, localId: String?, data: JsonObject): String? {
        val lib = Library.get(context)
        val here = localId?.let { lib.account(it) }
        val incoming = sourceFrom(data, here?.id ?: "") ?: return null
        val same = here ?: lib.accounts.firstOrNull { it.kind != "local" && sameSource(it, incoming) }
        val id = same?.id ?: incoming.id.takeIf { it.isNotBlank() && lib.account(it) == null } ?: java.util.UUID.randomUUID().toString()
        // a sign-in that didn't come (an older phone) keeps this phone's own
        val merged = incoming.copy(
            id = id,
            token = incoming.token.ifEmpty { same?.token ?: "" },
            password = incoming.password.ifEmpty { same?.password ?: "" },
            userId = incoming.userId.ifEmpty { same?.userId ?: "" },
        )
        if (merged == same) return id
        lib.addOrUpdate(merged)
        if (merged.enabled && (same == null || same.url != merged.url || same.token != merged.token || same.password != merged.password || !same.enabled)) lib.refresh(id)
        return id
    }

    /** Removed on your other phone: its songs leave this phone's library too (nothing changes on the server). */
    override fun delete(context: Context, collection: String, localId: String) {
        if (collection != SOURCES) return
        val lib = Library.get(context)
        if (lib.account(localId)?.kind?.let { it != "local" } == true) lib.remove(localId)
    }

    override fun synced(context: Context, changed: Int) {
        if (changed > 0) runCatching { Widgets.refreshAll(context) }
    }

    // ------------------------------------------------------------------ each speaker's own sound

    /** The settings record, with each speaker's and car's own sound (their names make keys the file can't know). */
    private fun withSpeakers(context: Context, settings: JsonObject): JsonObject {
        val p = context.getSharedPreferences(MusicPrefs.FILE, Context.MODE_PRIVATE).all
        val eq = p.filterKeys { k -> MusicPrefs.PER_OUTPUT_PREFIXES.any { k.startsWith(it) } }.mapNotNull { (k, v) -> (v as? String)?.let { k to JsonPrimitive(it) } }.toMap()
        return if (eq.isEmpty()) settings else JsonObject(settings + ("musicSpeakers" to JsonObject(eq.toSortedMap())))
    }

    private fun speakersFrom(context: Context, data: JsonObject) {
        val eq = data["musicSpeakers"] as? JsonObject ?: return
        val e = context.getSharedPreferences(MusicPrefs.FILE, Context.MODE_PRIVATE).edit()
        var n = 0
        eq.forEach { (k, v) ->
            val s = (v as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull ?: return@forEach
            if (n < 200 && MusicData.settingAllowed(k) && MusicPrefs.PER_OUTPUT_PREFIXES.any { k.startsWith(it) } && MusicData.speakerValueOk(k, s)) { e.putString(k, s); n++ }
        }
        e.apply()
    }
}
