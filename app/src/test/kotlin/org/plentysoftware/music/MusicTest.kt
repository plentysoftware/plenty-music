package org.plentysoftware.music

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MatchTest {
    private fun t(id: String, title: String, artist: String, album: String = "", ms: Long = 200_000, isrc: String = "") =
        Track("s", id, title, artist, album, durationMs = ms, isrc = isrc)

    private val lib = listOf(
        t("1", "Bohemian Rhapsody", "Queen", "A Night at the Opera", 354_000),
        t("2", "Bohemian Rhapsody (Live Aid)", "Queen", "Live", 300_000),
        t("3", "Hey Jude - Remastered 2015", "The Beatles", "1", 431_000, isrc = "GBAYE0601690"),
        t("4", "Señorita", "Shawn Mendes & Camila Cabello", "", 191_000),
    )
    private val index = Match.Index(lib)

    @Test fun isrcWins() {
        val r = index.find(Match.Wanted("Something else", "Nobody", isrc = "gbaye0601690"))
        assertEquals("3", r.track?.id)
        assertEquals(Match.Level.EXACT, r.level)
    }

    @Test fun exactTitleArtistLength() {
        val r = index.find(Match.Wanted("Bohemian Rhapsody", "Queen", "A Night at the Opera", 355_000))
        assertEquals("1", r.track?.id)
        assertEquals(Match.Level.EXACT, r.level)
    }

    @Test fun remasterIsTheSameSong() {
        val r = index.find(Match.Wanted("Hey Jude", "The Beatles", durationMs = 431_000))
        assertEquals("3", r.track?.id)
        assertTrue(r.level == Match.Level.EXACT || r.level == Match.Level.CLOSE)
    }

    @Test fun accentsAndFeaturing() {
        val r = index.find(Match.Wanted("Senorita", "Shawn Mendes feat. Camila Cabello", durationMs = 191_000))
        assertEquals("4", r.track?.id)
    }

    @Test fun missingIsNone() {
        val r = index.find(Match.Wanted("Thunderstruck", "AC/DC"))
        assertNull(r.track)
        assertEquals(Match.Level.NONE, r.level)
    }

    @Test fun wrongArtistIsNotExact() {
        val r = index.find(Match.Wanted("Bohemian Rhapsody", "Panic! at the Disco", durationMs = 220_000))
        assertTrue(r.level != Match.Level.EXACT)
    }
}

class SmartPlanTest {
    @Test fun songLimit() {
        val wanted = (1..10).map { "k$it" to 5_000_000L }
        assertEquals(listOf("k1", "k2", "k3"), SmartPlan.choose(wanted, "3", 0))
    }

    @Test fun byteLimitCountsManualDownloads() {
        val wanted = (1..10).map { "k$it" to 300_000_000L }
        // 1 GB limit with 500 MB already downloaded by hand: one 300 MB song fits
        assertEquals(listOf("k1"), SmartPlan.choose(wanted, "1g", 500_000_000L))
    }

    @Test fun noRepeats() {
        assertEquals(listOf("a", "b"), SmartPlan.choose(listOf("a" to 1L, "a" to 1L, "b" to 1L), "25", 0))
    }

    @Test fun skipsTooBigButKeepsGoing() {
        val r = SmartPlan.choose(listOf("big" to 2_000_000_000L, "small" to 10L), "1g", 0)
        assertEquals(listOf("small"), r)
    }
}

class PlaylistFilesTest {
    @Test fun exportifyCsv() {
        val csv = "\"Track URI\",\"Track Name\",\"Artist Name(s)\",\"Album Name\",\"Duration (ms)\",\"ISRC\"\n" +
            "\"spotify:track:1\",\"Hey Jude\",\"The Beatles\",\"1\",\"431000\",\"GBAYE0601690\"\n" +
            "\"spotify:track:2\",\"Song, with comma\",\"A;B\",\"X\",\"1000\",\"\"\n"
        val p = PlaylistFiles.parse(csv.toByteArray(), "Road trip.csv").single()
        assertEquals("Road trip", p.name)
        assertEquals(2, p.songs.size)
        assertEquals("GBAYE0601690", p.songs[0].isrc)
        assertEquals("Song, with comma", p.songs[1].title)
        assertEquals("A, B", p.songs[1].artist)
    }

    @Test fun m3uWithExtinf() {
        val m3u = "#EXTM3U\n#PLAYLIST:Night\n#EXTINF:215,Mira Vale - Golden Hour\n/music/Mira Vale/Night/01 Golden Hour.flac\nArtist/Album/03 Plain Name.mp3\n"
        val p = PlaylistFiles.parse(m3u.toByteArray(), "x.m3u8").single()
        assertEquals("Night", p.name)
        assertEquals("Golden Hour", p.songs[0].title)
        assertEquals("Mira Vale", p.songs[0].artist)
        assertEquals(215_000L, p.songs[0].durationMs)
        assertEquals("Plain Name", p.songs[1].title)
        assertEquals("Artist", p.songs[1].artist)
    }

    @Test fun xspf() {
        val x = """<?xml version="1.0"?><playlist version="1" xmlns="http://xspf.org/ns/0/"><title>Mix</title><trackList><track><title>A</title><creator>B</creator><duration>1000</duration></track></trackList></playlist>"""
        val p = PlaylistFiles.parse(x.toByteArray(), "m.xspf").single()
        assertEquals("Mix", p.name)
        assertEquals("A", p.songs.single().title)
    }

    @Test fun jspf() {
        val j = """{"playlist":{"title":"LB","track":[{"title":"T","creator":"C","identifier":["https://musicbrainz.org/recording/abc"]}]}}"""
        val p = PlaylistFiles.parse(j.toByteArray(), "l.jspf").single()
        assertEquals("abc", p.songs.single().mbid)
    }

    @Test fun spotifyDataDownload() {
        val j = """{"playlists":[{"name":"Gym","items":[{"track":{"trackName":"T1","artistName":"A1","albumName":"B1"}}]},{"name":"Empty","items":[]}]}"""
        val p = PlaylistFiles.parse(j.toByteArray(), "Playlist1.json")
        assertEquals(1, p.size)
        assertEquals("Gym", p[0].name)
    }

    @Test fun csvRoundTrip() {
        val tracks = listOf(Track("s", "1", "Quote \"me\"", "Art", "Alb", durationMs = 1000))
        val back = PlaylistFiles.parse(PlaylistFiles.toCsv(tracks).toByteArray(), "x.csv").single()
        assertEquals("Quote \"me\"", back.songs.single().title)
    }
}

class LyricsTest {
    @Test fun lrc() {
        val l = Lyrics.parseLrc("[00:12.50]Hello\n[01:02]World\nno time")
        assertEquals(2, l.size)
        assertEquals(12_500L, l[0].startMs)
        assertEquals(62_000L, l[1].startMs)
        assertEquals("World", l[1].text)
    }
}

class FolderNamesTest {
    @Test fun trackNumbers() {
        assertEquals(1 to "Song", org.plentysoftware.music.sources.FolderSource.splitName("01 - Song"))
        assertEquals(12 to "Song Name", org.plentysoftware.music.sources.FolderSource.splitName("12. Song Name"))
        assertEquals(0 to "1999", org.plentysoftware.music.sources.FolderSource.splitName("1999"))
    }
}

class EqTest {
    @Test fun flatFilterIsIdentity() {
        val c = org.plentysoftware.music.player.Eq.peaking(44100, 1000f, 0f)
        assertEquals(1.0, c[0] + 0.0, 1e-9)
        assertEquals(c[1], c[3], 1e-9)
        assertEquals(c[2], c[4], 1e-9)
    }

    @Test fun limiterNeverClips() {
        for (x in listOf(-5.0, -1.0, 0.95, 1.5, 10.0)) assertTrue(kotlin.math.abs(org.plentysoftware.music.player.Eq.limit(x)) <= 1.0)
        assertEquals(0.5, org.plentysoftware.music.player.Eq.limit(0.5), 1e-12)
    }
}

class FftTest {
    @Test fun singleTone() {
        val n = 2048
        val re = DoubleArray(n) { kotlin.math.cos(2 * Math.PI * 64 * it / n) }
        val im = DoubleArray(n)
        org.plentysoftware.music.listen.Fft.transform(re, im)
        val peak = (0 until n / 2).maxByOrNull { re[it] * re[it] + im[it] * im[it] }
        assertEquals(64, peak)
        assertNotNull(peak)
    }
}

class XmlSafetyTest {
    @Test fun entitiesAreRefused() {
        val bomb = """<?xml version="1.0"?><!DOCTYPE lolz [<!ENTITY lol "lol"><!ENTITY lol2 "&lol;&lol;&lol;&lol;">]>
            <playlist xmlns="http://xspf.org/ns/0/"><trackList><track><title>&lol2;</title><creator>Sam</creator></track></trackList></playlist>"""
        var refused = false
        try { PlaylistFiles.xmlDocument(bomb) } catch (_: IllegalArgumentException) { refused = true }
        assertTrue(refused)
        var parsedAnything = true
        try { parsedAnything = PlaylistFiles.parse(bomb.toByteArray(), "bomb.xspf").isNotEmpty() } catch (_: Exception) { parsedAnything = false }
        assertTrue(!parsedAnything)
    }

    @Test fun appleLibraryWithDoctypeStillReads() {
        val plist = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Tracks</key><dict><key>1</key><dict><key>Track ID</key><integer>1</integer><key>Name</key><string>Song</string><key>Artist</key><string>Sam</string></dict></dict>
<key>Playlists</key><array><dict><key>Name</key><string>Mine</string><key>Playlist Items</key><array><dict><key>Track ID</key><integer>1</integer></dict></array></dict></array>
</dict></plist>"""
        val p = PlaylistFiles.parse(plist.toByteArray(), "Library.xml")
        assertEquals(1, p.size)
        assertEquals("Mine", p[0].name)
        assertEquals("Song", p[0].songs[0].title)
    }
}

class FindKeyTest {
    @Test fun keyIsWhenAndTitle() {
        val f = org.plentysoftware.music.listen.Found("Song\nTwo", "Sam", at = 1234L)
        assertEquals("1234|Song Two", org.plentysoftware.music.listen.ListenHistory.key(f))
    }
}

class FormatsTest {
    @Test fun phonePlaysCommonFormats() {
        listOf("song.mp3", "a/b/Song.FLAC", "x.m4a", "x.ogg", "x.opus", "x.wav", "x.mka", "x.ac3", "flac", "m4a", "mp3,mp2").forEach {
            assertTrue(it, Formats.phonePlays(it))
        }
    }

    @Test fun serverOnlyFormats() {
        listOf("x.wma", "x.ape", "x.wv", "x.aiff", "x.dsf", "x.dff", "x.tta", "ape", "asf", "dsf").forEach {
            assertTrue(it, !Formats.phonePlays(it))
        }
    }

    @Test fun unknownIsTried() {
        assertTrue(Formats.phonePlays(""))
        assertTrue(Formats.phonePlays("mystery"))
    }

    @Test fun folderListsEveryKnownAudioFile() {
        assertTrue(org.plentysoftware.music.sources.FolderSource.isAudio("Music/A/B/01 x.ape"))
        assertTrue(org.plentysoftware.music.sources.FolderSource.isAudio("Music/A/B/01 x.flac"))
        assertTrue(!org.plentysoftware.music.sources.FolderSource.isAudio("Music/A/B/cover.jpg"))
    }
}

@androidx.media3.common.util.UnstableApi
class CarryOnTest {
    @Test fun sameServerSameKeyOnEveryPhone() {
        val a = Account("phone-a-id", "jellyfin", "Home", url = "http://192.168.1.10:8096/", userId = "ABC")
        val b = Account("phone-b-id", "jellyfin", "Jellyfin", url = "http://192.168.1.10:8096", userId = "abc")
        assertEquals(CarryOn.serverKey(a), CarryOn.serverKey(b))
    }

    @Test fun differentUserDifferentKey() {
        val a = Account("1", "jellyfin", "Home", url = "http://nas:8096", userId = "declan")
        val b = Account("2", "jellyfin", "Home", url = "http://nas:8096", userId = "emily")
        assertTrue(CarryOn.serverKey(a) != CarryOn.serverKey(b))
    }

    @Test fun phoneSongsMatchByName() {
        assertEquals("phone", CarryOn.serverKey(Account("local", "local", "This phone")))
        assertEquals("phone", CarryOn.serverKey(null))
    }
}

class FileNameTest {
    @Test fun trackNumberSplitOff() {
        assertEquals(8 to "Tone AC3", org.plentysoftware.music.sources.FolderSource.splitName("08 Tone AC3"))
        assertEquals(12 to "Song", org.plentysoftware.music.sources.FolderSource.splitName("12 - Song"))
        assertEquals(0 to "1999", org.plentysoftware.music.sources.FolderSource.splitName("1999"))
    }
}
