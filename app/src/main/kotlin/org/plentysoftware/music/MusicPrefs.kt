package org.plentysoftware.music

import android.content.Context

/** Plenty Music's own settings (the look, accessibility and Plenty Connect are kept by the shared code). */
class MusicPrefs(context: Context) {
    companion object {
        /** Plenty Music's settings file (registered with the shared code, so it goes to a new phone). */
        const val FILE = "music"

        /** What this phone is doing (each source's last refresh and problems, Carry on's device id): never moves. */
        const val STATE_FILE = "music_state"

        /** The settings that are keys or tokens: locked here, opened for Export everything. */
        val SECRETS = setOf("audd_token", "acr_key", "acr_secret", "odesli_key", "ma_token")

        /** Keys that are this phone's own state, kept in [STATE_FILE] (before 0.20.0 they were in [FILE]). */
        private val STATE_PREFIXES = listOf("problem_", "refresh_", "skipped_")
        private val STATE_KEYS = setOf("carry_device", "listen_widget_key")

        fun isState(key: String) = key in STATE_KEYS || STATE_PREFIXES.any { key.startsWith(it) }

        /** Settings that differ per speaker or car: each name's own (any name), checked like other text. */
        val PER_OUTPUT_PREFIXES = listOf("eq_preset_", "eq_custom_")

        /**
         * Every setting a person can change, with its default (its kind): so Move your data, a settings file and
         * phone sync give a new phone every setting, not only the ones it already has. Secrets aren't here (they never
         * go in a settings file), nor this phone's own state.
         */
        val DEFAULTS: Map<String, Any> = mapOf(
            "merge" to true, "home_source" to "", "library_tab" to "playlists", "library_sort" to "name", "downloaded_only" to false,
            "wifi_quality" to "original", "mobile_quality" to "192", "download_quality" to "original",
            "gapless" to true, "crossfade" to 0, "crossfade_albums" to false, "levelling" to "album", "eq_on" to true,
            "outputs" to emptySet<String>(), "resume_headphones" to false,
            "smart_on" to false, "smart_liked" to true, "smart_most" to true, "smart_new" to false, "smart_playlists" to emptySet<String>(),
            "smart_limit" to "2g", "smart_wifi" to true, "smart_charging" to false, "downloads_wifi" to false,
            "recognizer" to "shazam", "acr_host" to "", "listen_history" to true, "listen_offline" to true, "offer_requests" to true,
            "link_services" to setOf("appleMusic", "spotify", "youtubeMusic"),
            "ma_connect" to true, "car_auto" to true, "car_devices" to emptySet<String>(),
            "jam_skip" to false, "jam_max" to 3,
            "show_lyrics" to false, "lyrics_screen_on" to true, "album_colours" to true, "report_plays" to true,
            "carry_on" to true, "home_sections" to "", "start_tab" to "home", "library_top" to true,
        )

        /**
         * Settings about this phone only, never sent to another phone or put in a settings file (and never taken from
         * one): the speakers and headphones this phone has played on, and offline mode (on a plane with this phone,
         * your tablet at home shouldn't go offline too).
         */
        val PHONE_ONLY = setOf("outputs", "downloaded_only")

        /**
         * Privacy switches a file can only turn off, never on (a settings file, Move your data, Export everything, your
         * other phone): what's playing going to Plenty Connect for Carry on, plays reported to your music server, and
         * keeping a list of finds (which also go to Plenty Connect).
         */
        val PROTECTED: Map<String, Boolean> = mapOf("carry_on" to false, "report_plays" to false, "listen_history" to false)

        /** Whether a file may set [key] to [value] here: protected switches only ever to their safe (off) value. */
        fun fileMaySet(key: String, value: Any?): Boolean = PROTECTED[key]?.let { safe -> value == safe } ?: true

        private val QUALITY = setOf("original", "320", "192", "128", "96")

        /** The values Plenty Music can use for its own text settings: anything else in a file is left out. */
        val TEXT_RULES: Map<String, (String) -> Boolean> = mapOf(
            "wifi_quality" to { v -> v in QUALITY },
            "mobile_quality" to { v -> v in QUALITY },
            "download_quality" to { v -> v in QUALITY },
            "levelling" to { v -> v in setOf("album", "track", "off") },
            "smart_limit" to { v -> v in setOf("25", "50", "100", "250", "1g", "2g", "5g", "10g") },
            "recognizer" to { v -> v in setOf("shazam", "audd", "acrcloud") },
            "library_tab" to { v -> v.length <= 40 && v.all { it.isLetterOrDigit() || it == '_' } },
            "library_sort" to { v -> v.length <= 40 && v.all { it.isLetterOrDigit() || it == '_' } },
            "start_tab" to { v -> v in setOf("home", "search", "library", "discover") },
            "home_sections" to { v -> v.length <= 400 && v.all { it.isLetterOrDigit() || it in ",:_" } },
            // an address typed on this phone: only a plain host name (the sign-in for it never moves)
            "acr_host" to { v -> v.length <= 200 && v.all { it.isLetterOrDigit() || it in ".-" } },
        )
    }

    private val p = context.applicationContext.getSharedPreferences(FILE, Context.MODE_PRIVATE)
    private val st = context.applicationContext.getSharedPreferences(STATE_FILE, Context.MODE_PRIVATE)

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

    /**
     * Before 0.20.0 this phone's own state (last refresh, problems, Carry on's device id) sat in the settings file,
     * so it would have gone to a new phone with the settings. Moved to its own file once, when the app starts.
     */
    fun moveState() {
        val old = p.all.filterKeys { isState(it) }
        if (old.isEmpty()) return
        val to = st.edit()
        old.forEach { (k, v) ->
            if (st.contains(k)) return@forEach
            when (v) {
                is String -> to.putString(k, v)
                is Long -> to.putLong(k, v)
                is Int -> to.putInt(k, v)
                is Boolean -> to.putBoolean(k, v)
            }
        }
        to.commit()
        val from = p.edit()
        old.keys.forEach { from.remove(it) }
        from.apply()
    }

    // Library
    var mergeDuplicates get() = b("merge", true); set(v) = setB("merge", v)
    var homeSource get() = s("home_source", ""); set(v) = setS("home_source", v)
    var libraryTab get() = s("library_tab", "playlists"); set(v) = setS("library_tab", v)
    var librarySort get() = s("library_sort", "name"); set(v) = setS("library_sort", v)
    /** Offline mode: only downloaded songs and songs on this phone, and nothing is fetched (kept under the old "downloaded only" key). */
    var offline get() = b("downloaded_only", false); set(v) = setB("downloaded_only", v)
    fun lastRefresh(id: String) = st.getLong("refresh_$id", 0)
    fun setLastRefresh(id: String, at: Long) = st.edit().putLong("refresh_$id", at).apply()
    /** Files a folder or this phone has in kinds the phone can't play by itself: "ape:12,wma:3". */
    fun skipped(id: String): Map<String, Int> = (st.getString("skipped_$id", "") ?: "").split(',').mapNotNull { e -> e.split(':').takeIf { it.size == 2 }?.let { it[0] to (it[1].toIntOrNull() ?: 0) } }.toMap()
    fun setSkipped(id: String, exts: List<String>) = st.edit().putString("skipped_$id", exts.groupingBy { it }.eachCount().entries.joinToString(",") { "${it.key}:${it.value}" }).apply()
    fun problem(id: String): String? = st.getString("problem_$id", null)
    fun setProblem(id: String, v: String?) = st.edit().putString("problem_$id", v).apply()

    /** This phone's own state ([STATE_FILE]): Carry on's device id, the Listen widget's key. */
    fun state(k: String): String? = st.getString(k, null)
    fun setState(k: String, v: String) = st.edit().putString(k, v).apply()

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
