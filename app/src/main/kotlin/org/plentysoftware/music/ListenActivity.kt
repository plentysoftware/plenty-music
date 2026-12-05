package org.plentysoftware.music

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.text.format.DateUtils
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.connect.MusicConnect
import org.plentysoftware.music.listen.Found
import org.plentysoftware.music.listen.Links
import org.plentysoftware.music.listen.Listen
import org.plentysoftware.music.listen.ListenHistory
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.util.concurrent.atomic.AtomicBoolean

/** Listen: what's this song? Then play it from your library, open it elsewhere, or request it. */
@UnstableApi
class ListenActivity : MusicBase() {
    private val dark = 0xFF0A0F1F.toInt()
    private val white = 0xFFFFFFFF.toInt()
    private val dim = 0xB3FFFFFF.toInt()
    private lateinit var body: LinearLayout
    private var state = "idle" // idle, listening, found, none, problem
    private var found: Found? = null
    private var links: Map<String, String> = emptyMap()
    private var message = ""
    private var level = 0f
    private val cancel = AtomicBoolean(false)
    private var circle: View? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        body = vbox().apply { setPadding(dp(18), dp(12), dp(18), dp(24)); setBackgroundColor(dark) }
        setContentView(ScrollView(this).apply { setBackgroundColor(dark); isFillViewport = true; addView(body); clearOfSystemBars(this) })
        if (startAsked(intent)) start()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (startAsked(intent) && state != "listening") start()
    }

    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        draw()
    }

    /**
     * Listening straight away is only for Plenty Music's own Listen tile: other apps can open this screen, but the
     * microphone only starts when the person taps (the tile's intent carries a key only this app knows).
     */
    private fun startAsked(i: Intent?) = i?.getBooleanExtra(START, false) == true &&
        i.getStringExtra(KEY).let { it == key || it == ListenWidget.widgetKey(this) }

    override fun onResume() {
        super.onResume()
        window.setStatusBarAppearance(dark)
        window.setNavigationBarAppearance(dark)
        draw()
    }

    override fun onDestroy() {
        cancel.set(true)
        super.onDestroy()
    }

    private fun start() {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 7)
            return
        }
        if (state == "listening") { cancel.set(true); return }
        cancel.set(false)
        state = "listening"
        found = null
        draw()
        // The player may only be touched on the main thread: read it here, before going to the background
        // (reading it from the background thread is what closed the app in 0.3.0).
        val pausedMusic = MusicPlayer.isPlaying
        if (pausedMusic) MusicPlayer.exo.pause()
        ensureBackgroundThread {
            val outcome = try {
                Listen.listen(this, { cancel.get() }) { l -> level = l; runOnUiThread { pulse() } }
            } catch (e: Throwable) {
                Listen.Outcome.Problem("The microphone couldn't be used. Close other apps that are recording and try again.")
            }
            if (pausedMusic) runOnUiThread { if (MusicPlayer.started) MusicPlayer.exo.play() }
            var newLinks: Map<String, String> = emptyMap()
            if (outcome is Listen.Outcome.Hit) {
                runCatching {
                    // with "Keep a list of finds" off, the find isn't kept anywhere: not here, not on the server
                    if (MusicPrefs(this).listenHistory) {
                        ListenHistory.get(this).add(outcome.found)
                        MusicConnect.saveFound(this, outcome.found)
                    }
                }
                newLinks = runCatching { Links.forFound(this@ListenActivity, outcome.found) }.getOrDefault(emptyMap())
            }
            runOnUiThread {
                when (outcome) {
                    is Listen.Outcome.Hit -> { found = outcome.found; links = newLinks; state = "found" }
                    is Listen.Outcome.NoMatch -> { state = if (cancel.get()) "idle" else "none" }
                    is Listen.Outcome.Problem -> { state = "problem"; message = outcome.message }
                }
                if (!isDestroyed) draw()
            }
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == 7 && grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) start()
        else if (requestCode == 7) toast("Listen needs the microphone to hear the song")
    }

    private fun pulse() {
        val c = circle ?: return
        val s = 1f + level.coerceIn(0f, 1f) * 0.25f
        if (!PlentyTheme.reduceMotion(this)) c.animate().scaleX(s).scaleY(s).setDuration(90).start()
    }

    private fun draw() {
        body.removeAllViews()
        val topRow = hbox()
        topRow.addView(iconButton(R.drawable.mu_ic_close, "Close", white, 0x1AFFFFFF) { finish() })
        topRow.addView(text(if (state == "found") "Found it" else "Listen", 1.1f, white, bold = true).apply { gravity = Gravity.CENTER }, weight())
        topRow.addView(iconButton(R.drawable.mu_ic_eq, "Listen settings", white, 0x1AFFFFFF) { open(SettingsActivity::class.java) { putExtra(SettingsActivity.PAGE, SettingsActivity.LISTEN) } })
        body.addView(topRow, matchW())
        val f = found
        if (state == "found" && f != null) drawFound(f) else drawListening()
        drawHistory()
    }

    private fun drawListening() {
        val accent = PlentyTheme.accentColor(this)
        val bar = PlentyTheme.shownBarColor(this)
        val holder = FrameLayout(this).apply { setPadding(0, dp(40), 0, dp(24)) }
        val outer = FrameLayout(this).apply {
            background = PlentyUi.rounded(this@ListenActivity, PlentyTheme.mix(dark, bar, 0.25f), 150)
            isClickable = true
            contentDescription = if (state == "listening") "Listening. Tap to stop" else "Tap to listen"
            setOnClickListener { start() }
        }
        val inner = FrameLayout(this).apply { background = PlentyUi.rounded(this@ListenActivity, PlentyTheme.mix(dark, bar, 0.5f), 118) }
        val core = FrameLayout(this).apply { background = PlentyUi.rounded(this@ListenActivity, bar, 86) }
        core.addView(icon(R.drawable.mu_ic_listen, accent, 84), FrameLayout.LayoutParams(dp(84), dp(84), Gravity.CENTER))
        inner.addView(core, FrameLayout.LayoutParams(dp(172), dp(172), Gravity.CENTER))
        outer.addView(inner, FrameLayout.LayoutParams(dp(236), dp(236), Gravity.CENTER))
        holder.addView(outer, FrameLayout.LayoutParams(dp(290), dp(290), Gravity.CENTER))
        circle = inner
        body.addView(holder, matchW())
        val (title, sub) = when (state) {
            "listening" -> "Listening…" to "Hold your phone near the music. Your library is checked first."
            "none" -> "Couldn't name that one" to "Try again closer to the speaker, or when the song is louder."
            "problem" -> "Something went wrong" to message
            else -> "Tap to listen" to "Find out what's playing, then play it from your library or open it in another app."
        }
        body.addView(text(title, 1.6f, white, bold = true).apply { gravity = Gravity.CENTER }, matchW())
        body.addView(text(sub, 0.95f, dim, lines = 3).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(6), dp(12), 0) }, matchW())
        val by = when (MusicPrefs(this).recognizer) { "audd" -> "AudD"; "acrcloud" -> "ACRCloud"; else -> "Shazam" }
        body.addView(hbox().apply {
            background = PlentyUi.rounded(this@ListenActivity, 0x14FFFFFF, 16)
            setPadding(dp(14), dp(10), dp(14), dp(10))
            addView(icon(R.drawable.mu_ic_info, dim, 16).apply { (layoutParams as LinearLayout.LayoutParams).marginEnd = dp(8) })
            addView(text("Only a short fingerprint of the sound goes to $by, and only while this screen listens.", 0.8f, dim, lines = 3), weight())
        }, matchW(28))
    }

    private fun drawFound(f: Found) {
        val lib = Library.get(this)
        val inLib = f.libraryKey?.let { lib.track(it) }
        val bar = PlentyTheme.shownBarColor(this)
        val accent = PlentyTheme.accentColor(this)
        val card = vbox().apply { background = PlentyUi.rounded(this@ListenActivity, bar, 24); setPadding(dp(16), dp(16), dp(16), dp(16)) }
        val head = hbox()
        head.addView(cover(inLib?.sourceId ?: "", inLib?.cover ?: f.cover, f.title, 96, 16))
        val w = vbox().apply { setPadding(dp(14), 0, 0, 0) }
        w.addView(text(f.title, 1.3f, PlentyTheme.onColor(bar), bold = true, lines = 2))
        w.addView(text(f.artist, 1f, PlentyTheme.onColor(bar)))
        if (f.album.isNotEmpty()) w.addView(text(listOf(f.album, f.year).filter { it.isNotEmpty() }.joinToString(" · "), 0.82f, PlentyTheme.mix(PlentyTheme.onColor(bar), bar, 0.3f)))
        if (inLib != null) w.addView(text("In your library · ${sourceName(inLib.sourceId)}", 0.75f, PlentyTheme.onColor(accent), bold = true).apply {
            background = PlentyUi.rounded(this@ListenActivity, accent, 8); setPadding(dp(8), dp(3), dp(8), dp(3))
        }, wrap().apply { topMargin = dp(6) })
        head.addView(w, weight())
        card.addView(head)
        val actions = hbox().apply { setPadding(0, dp(14), 0, 0) }
        if (inLib != null) {
            actions.addView(button("Play", R.drawable.mu_ic_play) { MusicPlayer.play(this, listOf(inLib), 0, "Found with Listen") }, weight())
            actions.addView(button("Add to…", R.drawable.mu_ic_plus, main = false) { trackMenu(inLib) }, weight().apply { marginStart = dp(8) })
        } else {
            actions.addView(button("Request", R.drawable.mu_ic_request) { Requests.ask(this, f.title, f.artist, f.album, isrc = f.isrc) }, weight())
            actions.addView(button("Listen again", R.drawable.mu_ic_listen, main = false) { start() }, weight().apply { marginStart = dp(8) })
        }
        card.addView(actions, matchW())
        body.addView(card, matchW(14))
        if (links.isNotEmpty()) {
            body.addView(text(if (inLib != null) "Also open in" else "Not in your library · open in", 0.85f, dim, bold = true).apply { setPadding(dp(4), dp(18), 0, dp(8)) })
            val row = hbox()
            links.forEach { (id, url) ->
                val name = Links.SERVICES.firstOrNull { it.id == id }?.name ?: id
                row.addView(text(name, 0.85f, white, bold = true).apply {
                    gravity = Gravity.CENTER
                    background = bg(0x1AFFFFFF, 14)
                    minHeight = dp(44)
                    setPadding(dp(14), 0, dp(14), 0)
                    isClickable = true
                    contentDescription = "Open in $name"
                    setOnClickListener { runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } }
                }, wrap().apply { marginEnd = dp(8) })
            }
            body.addView(android.widget.HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(row) }, matchW())
        }
        body.addView(text("Listen again", 0.95f, PlentyTheme.accentColor(this), bold = true).apply {
            gravity = Gravity.CENTER; setPadding(0, dp(20), 0, dp(4)); isClickable = true; setOnClickListener { start() }
        }, matchW())
    }

    private fun drawHistory() {
        val hist = ListenHistory.get(this)
        val list = hist.all()
        val offline = hist.offlineClips().size
        if (list.isEmpty() && offline == 0) return
        body.addView(text("Recent finds", 1.15f, white, bold = true).apply { setPadding(dp(4), dp(28), 0, dp(8)) })
        if (offline > 0) body.addView(text("$offline saved with no connection: they're identified once you're back online.", 0.82f, dim, lines = 2).apply { setPadding(dp(4), 0, dp(4), dp(8)) })
        val lib = Library.get(this)
        list.take(if (intent.getBooleanExtra("history", false)) 200 else 25).forEach { f ->
            val inLib = f.libraryKey?.let { lib.track(it) }
            val row = hbox().apply {
                background = bg(dark, 14)
                setPadding(dp(4), dp(8), dp(4), dp(8))
                minimumHeight = dp(60)
                isClickable = true
                setOnClickListener { found = f; state = "found"; links = emptyMap(); draw(); ensureBackgroundThread { links = Links.forFound(this@ListenActivity, f); runOnUiThread { draw() } } }
                setOnLongClickListener {
                    PlentyDialogs.choose(this@ListenActivity, f.title, f.artist, listOf(PlentyChoice("Remove from finds", danger = true) { hist.remove(f); org.plentysoftware.connect.ConnectSync.soon(this@ListenActivity); draw() }))
                    true
                }
            }
            row.addView(cover(inLib?.sourceId ?: "", inLib?.cover ?: f.cover, f.title, 48, 10))
            val w = vbox().apply { setPadding(dp(12), 0, dp(6), 0) }
            w.addView(text(f.title, 1f, white, bold = true))
            w.addView(text("${f.artist} · ${DateUtils.getRelativeTimeSpanString(f.at, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS, DateUtils.FORMAT_ABBREV_RELATIVE)}", 0.82f, dim))
            row.addView(w, weight())
            if (inLib != null) row.addView(text("IN LIBRARY", 0.68f, PlentyTheme.onColor(PlentyTheme.accentColor(this@ListenActivity)), bold = true).apply {
                background = PlentyUi.rounded(this@ListenActivity, PlentyTheme.accentColor(this@ListenActivity), 8); setPadding(dp(7), dp(3), dp(7), dp(3))
            })
            body.addView(row, matchW())
        }
    }

    companion object {
        const val START = "start"
        const val KEY = "key"
        /** Made fresh each time the app starts; never leaves the app. */
        val key: String = java.util.UUID.randomUUID().toString()
    }
}
