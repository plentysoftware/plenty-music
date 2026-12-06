package org.plentysoftware.music

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.plentysoftware.settings.PlentySettingsRules

/** Plenty Music 0.20.0: settings that reach a new phone, Carry on's limits, sign-in answers, sharing, phone sync. */
@androidx.media3.common.util.UnstableApi
class Music020Test {
    // ------------------------------------------------------------------ settings

    @Test fun everySettingCanTravel() {
        // a setting the shared rules took for a secret or this phone's own would never reach a new phone
        MusicPrefs.DEFAULTS.keys.forEach { k ->
            assertFalse("$k looks secret", PlentySettingsRules.isSecret(k))
            assertFalse("$k looks like this phone's own", PlentySettingsRules.isThisPhoneOnly(k))
        }
    }

    @Test fun everyDefaultIsAKindTheFileKnows() {
        MusicPrefs.DEFAULTS.forEach { (k, v) -> assertNotNull("$k has no kind", PlentySettingsRules.kindOf(v)) }
    }

    @Test fun secretsNeverGoInASettingsFile() {
        MusicPrefs.SECRETS.forEach { assertTrue("$it should be secret", PlentySettingsRules.isSecret(it)) }
        // pins hold names, not secrets, but the shared rules keep them out: they travel by phone sync instead
        assertTrue(PlentySettingsRules.isSecret("pins"))
    }

    @Test fun textDefaultsPassTheirOwnRules() {
        MusicPrefs.TEXT_RULES.forEach { (k, rule) ->
            val d = MusicPrefs.DEFAULTS[k] as? String ?: return@forEach
            assertTrue("$k's default \"$d\" is refused", rule(d))
        }
    }

    @Test fun badTextFromAFileIsRefused() {
        assertFalse(MusicPrefs.TEXT_RULES.getValue("wifi_quality")("9999"))
        assertFalse(MusicPrefs.TEXT_RULES.getValue("recognizer")("evil"))
        assertFalse(MusicPrefs.TEXT_RULES.getValue("start_tab")("settings"))
        assertFalse(MusicPrefs.TEXT_RULES.getValue("acr_host")("https://x.example/<script>"))
        assertTrue(MusicPrefs.TEXT_RULES.getValue("acr_host")("identify-ap-southeast-1.acrcloud.com"))
        assertTrue(MusicPrefs.TEXT_RULES.getValue("home_sections")("pinned:1,jump:0,carry:1"))
    }

    @Test fun thisPhonesStateNeverMoves() {
        listOf("carry_device", "listen_widget_key", "problem_abc", "refresh_abc", "skipped_abc").forEach {
            assertTrue(MusicPrefs.isState(it))
            assertFalse("$it came in from a file", MusicData.settingAllowed(it))
        }
        assertFalse(MusicPrefs.isState("carry_on"))
        assertTrue(MusicData.settingAllowed("carry_on"))
        assertTrue(MusicData.settingAllowed("eq_preset_Car stereo"))
        assertFalse(MusicData.settingAllowed("made_up_setting"))
    }

    @Test fun thisPhonesOwnSettingsStayHere() {
        // the speakers this phone has met and offline mode never go to another phone, and never come from one
        MusicPrefs.PHONE_ONLY.forEach { k ->
            assertTrue("$k should stay on this phone", PlentySettingsRules.isThisPhoneOnly(k, MusicPrefs.PHONE_ONLY))
            assertFalse("$k came in from a file", MusicData.settingAllowed(k))
        }
        val taken = PlentySettingsRules.accept(
            mapOf("downloaded_only" to false, "gapless" to true),
            mapOf("downloaded_only" to PlentySettingsRules.Value.Bool(true), "gapless" to PlentySettingsRules.Value.Bool(false)),
            defaults = MusicPrefs.DEFAULTS, phoneOnly = MusicPrefs.PHONE_ONLY,
        )
        assertEquals(mapOf<String, Any>("gapless" to false), taken)
    }

    @Test fun privacySwitchesAreOnlyTurnedOffByAFile() {
        MusicPrefs.PROTECTED.keys.forEach { k -> assertTrue("$k should have a default", k in MusicPrefs.DEFAULTS) }
        val guard = MusicPrefs.PROTECTED.mapValues { (_, v) -> PlentySettingsRules.kindOf(v) }
        // turned off here: a file can't turn Carry on back on
        assertTrue(PlentySettingsRules.accept(mapOf("carry_on" to false), mapOf("carry_on" to PlentySettingsRules.Value.Bool(true)), defaults = MusicPrefs.DEFAULTS, guarded = guard).isEmpty())
        // but it can turn it off
        assertEquals(false, PlentySettingsRules.accept(mapOf("carry_on" to true), mapOf("carry_on" to PlentySettingsRules.Value.Bool(false)), defaults = MusicPrefs.DEFAULTS, guarded = guard)["carry_on"])
        // Plenty Music's own file (Export everything) follows the same rule
        assertFalse(MusicPrefs.fileMaySet("report_plays", true))
        assertTrue(MusicPrefs.fileMaySet("report_plays", false))
        assertTrue(MusicPrefs.fileMaySet("gapless", true))
    }

    @Test fun speakersSoundIsChecked() {
        assertTrue(MusicData.speakerValueOk("eq_preset_Headphones", "Flat"))
        assertFalse(MusicData.speakerValueOk("eq_preset_Headphones", "Loud!!"))
        assertTrue(MusicData.speakerValueOk("eq_custom_Car", "0,1,2,3,4,5,6,7,8,-12"))
        assertFalse(MusicData.speakerValueOk("eq_custom_Car", "0,1,2"))
        assertFalse(MusicData.speakerValueOk("eq_custom_Car", "0,0,0,0,0,0,0,0,0,99"))
    }

    // ------------------------------------------------------------------ Carry on

    @Test fun carryOnSendsAtMost400Songs() {
        assertEquals(0 until 400, CarryOn.window(2000, 50))
        assertEquals(400 until 800, CarryOn.window(2000, 500))
        // up to 100 before the song that's playing, and what's after it
        assertEquals(1899 until 2000, CarryOn.window(2000, 1999))
        assertTrue(CarryOn.window(2000, 1999).count() <= CarryOn.MAX_ITEMS)
        assertTrue(1999 in CarryOn.window(2000, 1999))
        assertEquals(0 until 3, CarryOn.window(3, 7))
        assertTrue(CarryOn.window(0, 0).isEmpty())
    }

    @Test fun deviceIdsTheServerTakes() {
        assertTrue(CarryOn.isDeviceId(java.util.UUID.randomUUID().toString()))
        assertFalse(CarryOn.isDeviceId("short"))
        assertFalse(CarryOn.isDeviceId("has spaces in it"))
        assertFalse(CarryOn.isDeviceId("x".repeat(65)))
    }

    // ------------------------------------------------------------------ signing in through Plenty Connect

    @Test fun signInAnswersInPlainWords() {
        assertTrue(LinkedAccounts.refusal("no-quick-connect", 409, null)!!.password)
        assertTrue(LinkedAccounts.refusal("quick-connect-failed", 409, "Jellyfin said no")!!.password)
        assertEquals("Jellyfin said no", LinkedAccounts.refusal("quick-connect-failed", 409, "Jellyfin said no")!!.message)
        assertFalse(LinkedAccounts.refusal("not-linked", 403, null)!!.password)
        assertFalse(LinkedAccounts.refusal("taken", 403, null)!!.password)
        assertTrue(LinkedAccounts.refusal("quick-connect-off", 403, null)!!.password)
        assertNull(LinkedAccounts.refusal("server", 500, null))
    }

    // ------------------------------------------------------------------ share with someone

    @Test fun shareLinks() {
        val jf = Account("a", "jellyfin", "Home", url = "http://192.168.1.10:8096", awayUrl = "https://music.example.com/")
        assertEquals("https://music.example.com/web/#/details?id=abc", MusicShare.serverLink(jf, "song", "abc"))
        val nd = Account("b", "subsonic", "Navidrome", url = "https://nd.example.com")
        assertEquals("https://nd.example.com/app/#/album/al%201/show", MusicShare.serverLink(nd, "album", "al 1"))
        assertNull(MusicShare.serverLink(nd, "song", "x"))
        assertNull(MusicShare.serverLink(Account("c", "smb", "NAS", url = "nas.local"), "album", "x"))
        val text = MusicShare.message("Song", "Band", "Home" to "https://h/x", MusicShare.serviceLink(setOf("spotify"), "Song Band"))
        assertTrue(text.startsWith("Song · Band\nOn Home: https://h/x\nFind it on Spotify: https://open.spotify.com/search/"))
        assertNull(MusicShare.serviceLink(emptySet(), "Song"))
    }

    // ------------------------------------------------------------------ sync with your other phone

    @Test fun sourcesGoWithTheirSignIn() {
        val a = Account("id1", "jellyfin", "Home", url = "https://jf.example.com", user = "declan", token = "t0k", userId = "u1")
        val data = MusicPhoneSync.sourceData(a)
        assertEquals(a, MusicPhoneSync.sourceFrom(data, ""))
        assertEquals("here", MusicPhoneSync.sourceFrom(data, "here")!!.id)
        // this phone's own songs never go, and nothing odd comes in
        assertNull(MusicPhoneSync.sourceFrom(MusicPhoneSync.sourceData(Account("local", "local", "On this phone")), ""))
        assertNull(MusicPhoneSync.sourceFrom(MusicPhoneSync.sourceData(a.copy(kind = "ftp")), ""))
    }

    @Test fun theSameServerIsOneSource() {
        val a = Account("1", "jellyfin", "Home", url = "https://jf.example.com/", user = "Declan")
        assertTrue(MusicPhoneSync.sameSource(a, a.copy(id = "2", url = "https://JF.example.com", user = "declan")))
        assertFalse(MusicPhoneSync.sameSource(a, a.copy(id = "2", user = "sarah")))
        assertFalse(MusicPhoneSync.sameSource(a, a.copy(id = "2", kind = "emby")))
    }
}
