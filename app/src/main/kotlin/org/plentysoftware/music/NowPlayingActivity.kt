package org.plentysoftware.music

import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.music.sources.Cap
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/** The playing song, big: cover, controls, and Lyrics or Up next underneath. */
@UnstableApi
class NowPlayingActivity : MusicBase() {
    private val dark = 0xFF0A0F1F.toInt()
    private val white = 0xFFFFFFFF.toInt()
    private val dim = 0xB3FFFFFF.toInt()
    private val yellow get() = org.plentysoftware.theme.PlentyTheme.accentColor(this)
    private lateinit var body: LinearLayout
    private lateinit var seek: SeekBar
    private lateinit var posText: TextView
    private lateinit var durText: TextView
    private lateinit var playBtn: ImageView
    private lateinit var panel: LinearLayout
    private var panelKind = "none"
    private var lyrics: List<LyricLine> = emptyList()
    private var lyricsFor: String? = null
    private var shownKey: String? = null
    private val changed: () -> Unit = { runOnUiThread { if (!isDestroyed) update() } }
    private val tick = object : Runnable {
        override fun run() {
            drawTime()
            body.postDelayed(this, 500)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        body = vbox().apply { setPadding(dp(22), dp(12), dp(22), dp(24)); setBackgroundColor(dark) }
        setContentView(ScrollView(this).apply { setBackgroundColor(dark); isFillViewport = true; addView(body); clearOfSystemBars(this) })
        MusicPlayer.onChange(changed)
        panelKind = if (MusicPrefs(this).showLyrics) "lyrics" else "none"
    }

    override fun onResume() {
        super.onResume()
        window.setStatusBarAppearance(dark)
        window.setNavigationBarAppearance(dark)
        shownKey = null
        update()
        body.post(tick)
    }

    override fun onPause() {
        body.removeCallbacks(tick)
        super.onPause()
    }

    override fun onDestroy() {
        MusicPlayer.removeListener(changed)
        super.onDestroy()
    }

    private fun update() {
        val t = MusicPlayer.current
        if (t == null) { finish(); return }
        if (t.key != shownKey) { shownKey = t.key; build(t) } else refreshControls(t)
    }

    private fun build(t: Track) {
        body.removeAllViews()
        // top: close, where it's playing from, menu
        val topRow = hbox()
        topRow.addView(iconButton(R.drawable.mu_ic_chevron_down, "Close", white) { finish() })
        val from = vbox().apply { gravity = Gravity.CENTER }
        from.addView(text(if (MusicPlayer.queueFrom.isNotEmpty()) MusicPlayer.queueFrom.substringBefore(" · ").uppercase().let { "PLAYING FROM ${it}" } else "NOW PLAYING", 0.72f, dim).apply { gravity = Gravity.CENTER; letterSpacing = 0.08f })
        from.addView(text(MusicPlayer.queueFrom.substringAfter(" · ", t.album), 0.92f, white, bold = true).apply { gravity = Gravity.CENTER })
        topRow.addView(from, weight())
        topRow.addView(iconButton(R.drawable.mu_ic_more, "More", white) { menu(t) })
        body.addView(topRow, matchW())
        // cover
        val coverBox = FrameLayout(this).apply { setPadding(0, dp(18), 0, dp(18)) }
        // as wide as the screen allows, but never so tall that the controls are pushed off it (sideways, small phones)
        val dm = resources.displayMetrics
        val size = minOf((dm.widthPixels / dm.density).toInt() - 44, (dm.heightPixels / dm.density * 0.42f).toInt()).coerceAtLeast(120)
        coverBox.addView(cover(t.sourceId, t.cover, t.album.ifEmpty { t.title }, size.coerceAtMost(420), 24), FrameLayout.LayoutParams(dp(size.coerceAtMost(420)), dp(size.coerceAtMost(420)), Gravity.CENTER))
        body.addView(coverBox, matchW())
        // title and like
        val titleRow = hbox()
        val words = vbox()
        words.addView(text(t.title, 1.5f, white, bold = true, lines = 2))
        words.addView(text(t.artist, 1.05f, dim).apply {
            isClickable = t.artistId.isNotEmpty()
            setOnClickListener { if (t.artistId.isNotEmpty()) ListActivity.openArtist(this@NowPlayingActivity, t.sourceId, t.artistId, t.artist) }
        })
        titleRow.addView(words, weight())
        val caps = Library.get(this).source(t)?.caps ?: emptySet()
        if (Cap.LIKE in caps) titleRow.addView(iconButton(if (t.liked) R.drawable.mu_ic_heart else R.drawable.mu_ic_heart_outline, if (t.liked) "Remove from liked songs" else "Like", if (t.liked) yellow else white) {
            like(t, !t.liked)
        })
        body.addView(titleRow, matchW(4))
        // seek bar and times
        seek = SeekBar(this).apply {
            max = 1000
            progressTintList = android.content.res.ColorStateList.valueOf(yellow)
            thumbTintList = android.content.res.ColorStateList.valueOf(white)
            progressBackgroundTintList = android.content.res.ColorStateList.valueOf(0x40FFFFFF)
            contentDescription = "Position in the song"
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(sb: SeekBar, p: Int, fromUser: Boolean) {
                    if (fromUser) posText.text = Match.mmss(MusicPlayer.duration() * p / 1000)
                }
                override fun onStartTrackingTouch(sb: SeekBar) {}
                override fun onStopTrackingTouch(sb: SeekBar) = MusicPlayer.seekTo(MusicPlayer.duration() * sb.progress / 1000)
            })
        }
        body.addView(seek, matchW(12))
        val times = hbox()
        posText = text("0:00", 0.78f, dim)
        durText = text("", 0.78f, dim)
        times.addView(posText, weight())
        val quality = qualityText(t)
        if (quality.isNotEmpty()) times.addView(text(quality, 0.72f, dim, bold = true).apply { background = PlentyUi.rounded(this@NowPlayingActivity, 0x24FFFFFF, 8); setPadding(dp(8), dp(2), dp(8), dp(2)) })
        times.addView(durText, weight().apply { }).also { durText.gravity = Gravity.END }
        body.addView(times, matchW())
        // controls
        val controls = hbox().apply { gravity = Gravity.CENTER }
        controls.addView(iconButton(R.drawable.mu_ic_shuffle, "Shuffle", if (MusicPlayer.exo.shuffleModeEnabled) yellow else dim) { MusicPlayer.setShuffle(!MusicPlayer.exo.shuffleModeEnabled) }.apply { tag = "shuffle" })
        controls.addView(View(this), spacer())
        controls.addView(iconButton(R.drawable.mu_ic_previous, "Previous", white, size = 56) { MusicPlayer.previous() })
        controls.addView(View(this), spacer())
        playBtn = iconButton(R.drawable.mu_ic_pause, "Pause", dark, yellow, 76) { MusicPlayer.toggle() }
        controls.addView(playBtn)
        controls.addView(View(this), spacer())
        controls.addView(iconButton(R.drawable.mu_ic_next, "Next", white, size = 56) { MusicPlayer.next() })
        controls.addView(View(this), spacer())
        controls.addView(iconButton(R.drawable.mu_ic_repeat, "Repeat", dim) { MusicPlayer.cycleRepeat() }.apply { tag = "repeat" })
        body.addView(controls, matchW(10))
        // the three pills: Play on, Lyrics, Up next
        val pills = hbox().apply { gravity = Gravity.CENTER }
        pills.addView(pill(R.drawable.mu_ic_speaker, MusicPlayer.output) { open(PlayOnActivity::class.java) })
        pills.addView(View(this), LinearLayout.LayoutParams(dp(8), 1))
        if (Cap.LYRICS in caps || t.sourceId == "local") pills.addView(pill(R.drawable.mu_ic_lyrics, "Lyrics") { togglePanel("lyrics") })
        pills.addView(View(this), LinearLayout.LayoutParams(dp(8), 1))
        pills.addView(pill(R.drawable.mu_ic_queue, "Up next") { togglePanel("queue") })
        body.addView(HorizontalScrollViewNoBar(pills), matchW(18))
        if (MusicPlayer.sleepAt > 0 || MusicPlayer.sleepEndOfSong) body.addView(text(sleepText(), 0.82f, yellow).apply { gravity = Gravity.CENTER; setPadding(0, dp(10), 0, 0) }, matchW())
        MusicPlayer.lastError?.let { body.addView(text(it, 0.82f, dim, lines = 2).apply { gravity = Gravity.CENTER; setPadding(0, dp(10), 0, 0) }, matchW()); MusicPlayer.lastError = null }
        panel = vbox().apply { setPadding(0, dp(14), 0, 0) }
        body.addView(panel, matchW())
        drawPanel(t)
        refreshControls(t)
    }

    private fun HorizontalScrollViewNoBar(v: View) = android.widget.HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(v) }

    private fun pill(iconRes: Int, label: String, onClick: () -> Unit) = hbox().apply {
        background = bg(0x24FFFFFF, 22)
        minimumHeight = dp(44)
        setPadding(dp(14), 0, dp(16), 0)
        isClickable = true
        contentDescription = label
        setOnClickListener { onClick() }
        addView(icon(iconRes, white, 18).apply { (layoutParams as LinearLayout.LayoutParams).marginEnd = dp(8) })
        addView(text(label, 0.88f, white, bold = true))
    }

    private fun qualityText(t: Track): String {
        val down = Downloads.get(this).isDownloaded(t.key)
        val src = sourceName(t.sourceId)
        val fmt = t.container.uppercase().ifEmpty { null }
        val how = when {
            t.sourceId == "local" -> null
            down -> "Downloaded"
            (if (MusicPlayer.onMobileData()) MusicPrefs(this).mobileQuality else MusicPrefs(this).wifiQuality) != "original" -> "Converted to save data"
            else -> "Direct play"
        }
        return listOfNotNull(src.ifEmpty { null }, fmt, how).joinToString(" · ")
    }

    private fun refreshControls(t: Track) {
        val playing = MusicPlayer.isPlaying
        playBtn.setImageResource(if (playing) R.drawable.mu_ic_pause else R.drawable.mu_ic_play)
        playBtn.contentDescription = if (playing) "Pause" else "Play"
        body.findViewWithTag<ImageView>("shuffle")?.imageTintList = android.content.res.ColorStateList.valueOf(if (MusicPlayer.exo.shuffleModeEnabled) yellow else dim)
        body.findViewWithTag<ImageView>("repeat")?.let {
            val mode = MusicPlayer.exo.repeatMode
            it.setImageResource(if (mode == Player.REPEAT_MODE_ONE) R.drawable.mu_ic_repeat_one else R.drawable.mu_ic_repeat)
            it.imageTintList = android.content.res.ColorStateList.valueOf(if (mode == Player.REPEAT_MODE_OFF) dim else yellow)
            it.contentDescription = when (mode) { Player.REPEAT_MODE_ONE -> "Repeat: this song"; Player.REPEAT_MODE_ALL -> "Repeat: all"; else -> "Repeat: off" }
        }
        if (panelKind == "queue") drawPanel(t)
        drawTime()
    }

    private fun drawTime() {
        if (!::seek.isInitialized) return
        val d = MusicPlayer.duration()
        val p = MusicPlayer.position()
        if (!seek.isPressed) seek.progress = if (d > 0) (p * 1000 / d).toInt() else 0
        posText.text = Match.mmss(p)
        durText.text = if (d > 0) Match.mmss(d) else ""
        if (panelKind == "lyrics") highlightLyric(p)
    }

    private fun togglePanel(kind: String) {
        panelKind = if (panelKind == kind) "none" else kind
        MusicPrefs(this).showLyrics = panelKind == "lyrics"
        MusicPlayer.current?.let { drawPanel(it) }
    }

    private fun drawPanel(t: Track) {
        panel.removeAllViews()
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        when (panelKind) {
            "queue" -> {
                panel.addView(text("Up next", 1.15f, white, bold = true).apply { setPadding(0, 0, 0, dp(8)) })
                val next = MusicPlayer.upNext()
                if (next.isEmpty()) panel.addView(text("Nothing after this song.", 0.9f, dim))
                next.take(40).forEach { (index, q) ->
                    val row = hbox().apply {
                        minimumHeight = dp(56)
                        isClickable = true
                        background = bg(dark, 12)
                        setOnClickListener { MusicPlayer.exo.seekTo(index, 0) }
                    }
                    row.addView(cover(q.sourceId, q.cover, q.album.ifEmpty { q.title }, 42, 8))
                    val w = vbox().apply { setPadding(dp(12), 0, 0, 0) }
                    w.addView(text(q.title, 0.95f, white, bold = true))
                    w.addView(text(q.artist, 0.82f, dim))
                    row.addView(w, weight())
                    row.addView(iconButton(org.fossify.commons.R.drawable.ic_cross_vector, "Take ${q.title} out of the queue", dim) { MusicPlayer.removeAt(index) })
                    panel.addView(row, matchW())
                }
            }
            "lyrics" -> {
                if (MusicPrefs(this).keepScreenOnLyrics) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                if (lyricsFor != t.key) {
                    lyrics = emptyList()
                    lyricsFor = t.key
                    panel.addView(text("Looking for lyrics…", 0.95f, dim))
                    ensureBackgroundThread {
                        val l = runCatching { Library.get(this).source(t)?.lyrics(t) }.getOrNull().orEmpty().ifEmpty { Lyrics.lrclib(t) }
                        runOnUiThread { if (lyricsFor == t.key) { lyrics = l; drawPanel(t) } }
                    }
                    return
                }
                if (lyrics.isEmpty()) { panel.addView(text("No lyrics for this song.", 0.95f, dim)); return }
                lyrics.forEachIndexed { i, line ->
                    panel.addView(text(line.text.ifBlank { "♪" }, 1.12f, dim, bold = true, lines = 0).apply {
                        tag = "lyric$i"
                        setPadding(0, dp(5), 0, dp(5))
                        if (line.startMs != null) { isClickable = true; setOnClickListener { MusicPlayer.seekTo(line.startMs) } }
                    })
                }
            }
        }
    }

    private var lastLyric = -1

    private fun highlightLyric(pos: Long) {
        if (lyrics.isEmpty() || lyrics.first().startMs == null) return
        val i = lyrics.indexOfLast { (it.startMs ?: Long.MAX_VALUE) <= pos }
        if (i == lastLyric) return
        panel.findViewWithTag<TextView>("lyric$lastLyric")?.setTextColor(dim)
        lastLyric = i
        panel.findViewWithTag<TextView>("lyric$i")?.let { tv ->
            tv.setTextColor(white)
            (body.parent as? ScrollView)?.smoothScrollTo(0, panel.top + body.top + tv.top - dp(160))
        }
    }

    private fun sleepText() = if (MusicPlayer.sleepEndOfSong) "Sleep timer: stops after this song" else {
        val mins = ((MusicPlayer.sleepAt - System.currentTimeMillis()) / 60_000).coerceAtLeast(0) + 1
        "Sleep timer: stops in $mins min"
    }

    private fun menu(t: Track) {
        val choices = mutableListOf<PlentyChoice>()
        choices += PlentyChoice("Sleep timer", if (MusicPlayer.sleepAt > 0 || MusicPlayer.sleepEndOfSong) sleepText() else "Stop the music after a while") { sleepMenu() }
        choices += PlentyChoice("Sound and equaliser", "${MusicPrefs(this).eqPreset(MusicPlayer.output)} on ${MusicPlayer.output}") { open(SettingsActivity::class.java) { putExtra(SettingsActivity.PAGE, SettingsActivity.SOUND) } }
        choices += PlentyChoice("Play on…", MusicPlayer.output) { open(PlayOnActivity::class.java) }
        choices += PlentyChoice(if (Jam.running) "Jam (on now)" else "Start a Jam", if (Jam.running) "See who's in, or end it" else "Friends add songs from their phones") { open(JamActivity::class.java) }
        choices += PlentyChoice("Car mode", "Big buttons for driving") { open(CarModeActivity::class.java) }
        val caps = Library.get(this).source(t)?.caps ?: emptySet()
        if (Cap.INSTANT_MIX in caps) choices += PlentyChoice("Song radio") { songRadio(t) }
        if (Cap.EDIT_PLAYLISTS in caps) choices += PlentyChoice("Add to a playlist") { addToPlaylist(listOf(t)) }
        if (t.albumId.isNotEmpty()) choices += PlentyChoice("Go to the album") { ListActivity.openAlbum(this, t.sourceId, t.albumId, t.album) }
        if (t.sourceId != "local") {
            val dl = Downloads.get(this)
            choices += if (dl.isDownloaded(t.key)) PlentyChoice("Remove the download") { dl.remove(listOf(t.key)); toast("Removed from this phone") }
            else PlentyChoice("Download") { dl.download(listOf(t)); toast("Downloading") }
        }
        PlentyDialogs.choose(this, t.title, t.artist, choices)
    }

    private fun sleepMenu() {
        val choices = listOf(15, 30, 45, 60, 90).map { m -> PlentyChoice(if (m < 60) "$m minutes" else if (m == 60) "1 hour" else "1½ hours") { MusicPlayer.sleepIn(m); toast("The music stops in ${if (m < 60) "$m minutes" else if (m == 60) "an hour" else "an hour and a half"}") } } +
            PlentyChoice("At the end of this song") { MusicPlayer.sleepAtEndOfSong(); toast("The music stops after this song") } +
            (if (MusicPlayer.sleepAt > 0 || MusicPlayer.sleepEndOfSong) listOf(PlentyChoice("Turn the timer off", danger = true) { MusicPlayer.cancelSleep() }) else emptyList())
        PlentyDialogs.choose(this, "Sleep timer", "The music fades out and stops.", choices)
        shownKey = null
    }
}

/** Lyrics from LRCLIB (free, open, no key) when the server has none. */
object Lyrics {
    fun lrclib(t: Track): List<LyricLine> = try {
        val q = Http.query(mapOf("track_name" to t.title, "artist_name" to t.artist, "album_name" to t.album, "duration" to (t.durationMs / 1000).takeIf { it > 0 }))
        val o = Http.get("https://lrclib.net/api/get?$q", timeoutMs = 10_000).json().obj()
        val synced = o.str("syncedLyrics")
        if (synced.isNotBlank()) parseLrc(synced) else o.str("plainLyrics").lines().map { LyricLine(null, it) }
    } catch (_: Exception) {
        emptyList()
    }

    fun parseLrc(s: String): List<LyricLine> {
        val re = Regex("\\[(\\d+):(\\d+)(?:[.:](\\d+))?]")
        return s.lines().mapNotNull { line ->
            val m = re.find(line) ?: return@mapNotNull null
            val frac = m.groupValues[3]
            val ms = m.groupValues[1].toLong() * 60_000 + m.groupValues[2].toLong() * 1000 + (if (frac.isEmpty()) 0 else frac.padEnd(3, '0').take(3).toLong())
            LyricLine(ms, line.replace(re, "").trim())
        }
    }
}
