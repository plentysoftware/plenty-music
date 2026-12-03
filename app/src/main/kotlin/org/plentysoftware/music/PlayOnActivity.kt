package org.plentysoftware.music

import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.music.player.Remote
import org.plentysoftware.music.player.Speaker
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.helpers.ensureBackgroundThread

/** Where the music plays: this phone (and whatever it's connected to), Music Assistant speakers, DLNA speakers. */
@UnstableApi
class PlayOnActivity : MusicBase() {
    private lateinit var top: PlentyTopBar
    private lateinit var content: LinearLayout
    private var ma: List<Speaker>? = null
    private var dlna: List<Speaker>? = null
    private var maProblem: String? = null
    @Volatile private var maSetUp = true
    private val changed: () -> Unit = { runOnUiThread { if (!isDestroyed) draw() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        top.showBack { finish() }
        top.setTitle("Play on")
        top.addAction(R.drawable.mu_ic_search, "Look for speakers again") { find() }
        root.addView(top)
        content = vbox().apply { setPadding(dp(16), dp(8), dp(16), dp(24)) }
        root.addView(ScrollView(this).apply { addView(content); setBackgroundColor(page) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        Remote.onChange(changed)
        MusicPlayer.onChange(changed)
        find()
    }

    override fun onDestroy() {
        Remote.removeListener(changed)
        MusicPlayer.removeListener(changed)
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
        draw()
    }

    private fun find() {
        ma = null; dlna = null; maProblem = null
        draw()
        ensureBackgroundThread {
            maSetUp = org.plentysoftware.music.connect.MusicConnect.musicAssistant(this) != null
            ma = try { Remote.musicAssistantSpeakers(this) } catch (e: Exception) { maProblem = Library.friendly(e); emptyList() }
            runOnUiThread { if (!isDestroyed) draw() }
            dlna = Remote.dlnaSpeakers(this)
            runOnUiThread { if (!isDestroyed) draw() }
        }
    }

    private fun draw() {
        content.removeAllViews()
        val active = Remote.active
        if (active != null) {
            val box = vbox().apply { background = PlentyUi.rounded(this@PlayOnActivity, soft, 20); setPadding(dp(16), dp(16), dp(16), dp(16)) }
            box.addView(text("Playing on ${active.name}", 1.1f, bold = true))
            Remote.currentTrack?.let { box.addView(text("${it.title} · ${it.artist}", 0.9f, muted)) }
            val row = hbox().apply { gravity = Gravity.CENTER; setPadding(0, dp(12), 0, dp(6)) }
            row.addView(button(if (Remote.playing) "Pause" else "Play", if (Remote.playing) R.drawable.mu_ic_pause else R.drawable.mu_ic_play) { Remote.toggle() })
            row.addView(button("Next", R.drawable.mu_ic_next, main = false) { Remote.next(this) }, wrap().apply { marginStart = dp(8) })
            box.addView(row, matchW())
            box.addView(text("Volume", 0.85f, muted))
            box.addView(SeekBar(this).apply {
                max = 100; progress = Remote.volume; contentDescription = "Volume on ${active.name}"
                setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                    override fun onProgressChanged(sb: SeekBar, p: Int, fromUser: Boolean) { if (fromUser) Remote.setVolume(p) }
                    override fun onStartTrackingTouch(sb: SeekBar) {}
                    override fun onStopTrackingTouch(sb: SeekBar) {}
                })
            }, matchW())
            box.addView(button("Back to this phone", R.drawable.mu_ic_phone, main = false) { Remote.stop(this) }, wrap().apply { topMargin = dp(8) })
            content.addView(box, matchW(4))
        }
        Remote.problem?.let { content.addView(note(it)) }
        content.addView(section("This phone"))
        content.addView(speakerRow(R.drawable.mu_ic_phone, MusicPlayer.output, if (MusicPlayer.output == "This phone") "Speaker" else "Connected to this phone", active == null) {
            if (active != null) Remote.stop(this)
        })
        content.addView(note("To use Bluetooth headphones or a car, connect them in Android's Bluetooth settings: the music follows."))
        content.addView(section("Music Assistant"))
        when {
            ma == null -> content.addView(note("Looking…"))
            maProblem != null -> content.addView(note("Music Assistant couldn't be reached: $maProblem"))
            !maSetUp -> content.addView(note("Not set up. Your Plenty Connect server can share it with everyone, or add it just for this phone in Settings › Speakers."))
            ma!!.isEmpty() -> content.addView(note("No speakers are available in Music Assistant right now."))
            else -> ma!!.forEach { s -> content.addView(speakerRow(R.drawable.mu_ic_speaker, s.name, s.detail, active?.id == s.id) { Remote.start(this, s) }) }
        }
        content.addView(section("On this Wi-Fi"))
        when {
            dlna == null -> content.addView(note("Looking for DLNA speakers and TVs…"))
            dlna!!.isEmpty() -> content.addView(note("No DLNA speakers found. Chromecast, AirPlay and Sonos speakers play through Music Assistant (Chromecast's own app library isn't open source, so it can't be built into Plenty Music)."))
            else -> dlna!!.forEach { s -> content.addView(speakerRow(R.drawable.mu_ic_speaker, s.name, s.detail, active?.id == s.id) { Remote.start(this, s) }) }
        }
    }

    private fun speakerRow(iconRes: Int, name: String, detail: String, on: Boolean, onClick: () -> Unit) = hbox().apply {
        background = bg(card, 16)
        setPadding(dp(12), dp(10), dp(12), dp(10))
        minimumHeight = dp(60)
        isClickable = true
        contentDescription = "$name, $detail" + if (on) ", playing here" else ""
        setOnClickListener { onClick() }
        addView(android.widget.FrameLayout(this@PlayOnActivity).apply {
            background = PlentyUi.rounded(this@PlayOnActivity, if (on) accent else bar, 12)
            addView(icon(iconRes, PlentyTheme.onColor(if (on) accent else bar), 20), android.widget.FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
        }, LinearLayout.LayoutParams(dp(40), dp(40)))
        val w = vbox().apply { setPadding(dp(12), 0, dp(8), 0) }
        w.addView(text(name, 1f, bold = true))
        w.addView(text(detail, 0.82f, muted))
        addView(w, weight())
        if (on) addView(icon(R.drawable.mu_ic_check, PlentyTheme.textAccent(this@PlayOnActivity), 22))
        (layoutParams as? LinearLayout.LayoutParams)?.topMargin = dp(8)
    }.also { it.layoutParams = matchW(8) }
}
