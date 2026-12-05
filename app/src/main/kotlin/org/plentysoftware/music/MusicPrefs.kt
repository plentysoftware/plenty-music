package org.plentysoftware.music

import android.content.Context

/** Plenty Music's own settings (the look, accessibility and Plenty Connect are kept by the shared code). */
class MusicPrefs(context: Context) {
    companion object {
        /** The settings that are keys or tokens: locked here, opened for Export everything. */
        val SECRETS = setOf("audd_token", "acr_key", "acr_secret", "odesli_key", "ma_token")
    }

    private val p = context.applicationContext.getSharedPreferences("music", Context.MODE_PRIVATE)

    private fun b(k: String, d: Boolean) = p.getBoolean(k, d)
    private fun s(k: String, d: String) = p.getString(k, d) ?: d
    private fun i(k: String, d: Int) = p.getInt(k, d)
    private fun setB(k: String, v: Boolean) = p.edit().putBoolean(k, v).apply()
    private fun setS(k: String, v: String?) = p.edit().putString(k, v).apply()
    private fun setI(k: String, v: Int) = p.edit().putInt(k, v).apply()
    private fun set(k: String): Set<String> = p.getStringSet(k, null)?.toSet() ?: emptySet()
    private fun setSet(k: String, v: Set<String>) = p.edit().putStringSet(k, v).apply()
    /** Keys and tokens: locked on the phone (see [Secrets]). */
    private fun secret(k: String) = Secrets.open(s(k, ""))
    private fun setSecret(k: String, v: String) = setS(k, Secrets.lock(v))

    /** Keys saved before they were locked: lock them now (once, when the app starts). */
    fun lockSecrets() {
        SECRETS.forEach { k -> val v = s(k, ""); if (v.isNotEmpty() && !Secrets.isLocked(v)) setSecret(k, v) }
    }

    // Library
    var mergeDuplicates get() = b("merge", true); set(v) = setB("merge", v)
    var homeSource get() = s("home_source", ""); set(v) = setS("home_source", v)
    var libraryTab get() = s("library_tab", "playlists"); set(v) = setS("library_tab", v)
    var librarySort get() = s("library_sort", "name"); set(v) = setS("library_sort", v)
    /** Offline mode: only downloaded songs and songs on this phone, and nothing is fetched (kept under the old "downloaded only" key). */
    var offline get() = b("downloaded_only", false); set(v) = setB("downloaded_only", v)
    fun lastRefresh(id: String) = p.getLong("refresh_$id", 0)
    fun setLastRefresh(id: String, at: Long) = p.edit().putLong("refresh_$id", at).apply()
    /** Files a folder or this phone has in kinds the phone can't play by itself: "ape:12,wma:3". */
    fun skipped(id: String): Map<String, Int> = s("skipped_$id", "").split(',').mapNotNull { e -> e.split(':').takeIf { it.size == 2 }?.let { it[0] to (it[1].toIntOrNull() ?: 0) } }.toMap()
    fun setSkipped(id: String, exts: List<String>) = setS("skipped_$id", exts.groupingBy { it }.eachCount().entries.joinToString(",") { "${it.key}:${it.value}" })
    fun problem(id: String): String? = p.getString("problem_$id", null)
    fun setProblem(id: String, v: String?) = setS("problem_$id", v)

    // Streaming quality: "original", or a bit rate in kbps
    var wifiQuality get() = s("wifi_quality", "original"); set(v) = setS("wifi_quality", v)
    var mobileQuality get() = s("mobile_quality", "192"); set(v) = setS("mobile_quality", v)
    var downloadQuality get() = s("download_quality", "original"); set(v) = setS("download_quality", v)

    // Sound
    var gapless get() = b("gapless", true); set(v) = setB("gapless", v)
    var crossfadeSeconds get() = i("crossfade", 0); set(v) = setI("crossfade", v)
    var crossfadeAlbums get() = b("crossfade_albums", false); set(v) = setB("crossfade_albums", v)
    var levelling get() = s("levelling", "album"); set(v) = setS("levelling", v)
    var eqOn get() = b("eq_on", true); set(v) = setB("eq_on", v)
    fun eqPreset(output: String) = s("eq_preset_$output", "Flat")
    fun setEqPreset(output: String, v: String) = setS("eq_preset_$output", v)
    fun eqCustom(output: String): FloatArray = s("eq_custom_$output", "").split(',').mapNotNull { it.toFloatOrNull() }.let { if (it.size == 10) it.toFloatArray() else FloatArray(10) }
    fun setEqCustom(output: String, gains: FloatArray) = setS("eq_custom_$output", gains.joinToString(","))
    var knownOutputs get() = set("outputs"); set(v) = setSet("outputs", v)
    var resumeOnHeadphones get() = b("resume_headphones", false); set(v) = setB("resume_headphones", v)

    // Smart downloads
    var smartOn get() = b("smart_on", false); set(v) = setB("smart_on", v)
    var smartLiked get() = b("smart_liked", true); set(v) = setB("smart_liked", v)
    var smartMost get() = b("smart_most", true); set(v) = setB("smart_most", v)
    var smartNew get() = b("smart_new", false); set(v) = setB("smart_new", v)
    var smartPlaylists get() = set("smart_playlists"); set(v) = setSet("smart_playlists", v)
    /** "25", "50", "100", "250" songs, or "1g", "2g", "5g", "10g" */
    var smartLimit get() = s("smart_limit", "2g"); set(v) = setS("smart_limit", v)
    var smartWifiOnly get() = b("smart_wifi", true); set(v) = setB("smart_wifi", v)
    var smartChargingOnly get() = b("smart_charging", false); set(v) = setB("smart_charging", v)
    var downloadsWifiOnly get() = b("downloads_wifi", false); set(v) = setB("downloads_wifi", v)

    // Listen
    var recognizer get() = s("recognizer", "shazam"); set(v) = setS("recognizer", v)
    var auddToken get() = secret("audd_token"); set(v) = setSecret("audd_token", v)
    var acrHost get() = s("acr_host", ""); set(v) = setS("acr_host", v)
    var acrKey get() = secret("acr_key"); set(v) = setSecret("acr_key", v)
    var acrSecret get() = secret("acr_secret"); set(v) = setSecret("acr_secret", v)
    var listenHistory get() = b("listen_history", true); set(v) = setB("listen_history", v)
    var listenSaveLocation get() = b("listen_location", false); set(v) = setB("listen_location", v)
    var listenOfflineQueue get() = b("listen_offline", true); set(v) = setB("listen_offline", v)
    var offerRequests get() = b("offer_requests", true); set(v) = setB("offer_requests", v)
    var odesliKey get() = secret("odesli_key"); set(v) = setSecret("odesli_key", v)
    /** Which services' links show; Apple Music, Spotify and YouTube Music to start with. */
    var linkServices: Set<String>
        get() = p.getStringSet("link_services", null)?.toSet() ?: setOf("appleMusic", "spotify", "youtubeMusic")
        set(v) = setSet("link_services", v)

    // Music Assistant directly (when not set up in Plenty Connect)
    var maUrl get() = s("ma_url", ""); set(v) = setS("ma_url", v)
    var maToken get() = secret("ma_token"); set(v) = setSecret("ma_token", v)
    var maFromConnect get() = b("ma_connect", true); set(v) = setB("ma_connect", v)

    // Car mode
    var carAuto get() = b("car_auto", true); set(v) = setB("car_auto", v)
    var carDevices get() = set("car_devices"); set(v) = setSet("car_devices", v)

    // Jam
    var jamGuestsSkip get() = b("jam_skip", false); set(v) = setB("jam_skip", v)
    var jamMaxEach get() = i("jam_max", 3); set(v) = setI("jam_max", v)
    var jamOverInternet get() = b("jam_internet", true); set(v) = setB("jam_internet", v)

    // Now playing
    var showLyrics get() = b("show_lyrics", false); set(v) = setB("show_lyrics", v)
    var keepScreenOnLyrics get() = b("lyrics_screen_on", true); set(v) = setB("lyrics_screen_on", v)
    var albumColours get() = b("album_colours", true); set(v) = setB("album_colours", v)
    var reportPlays get() = b("report_plays", true); set(v) = setB("report_plays", v)
}
