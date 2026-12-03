package org.plentysoftware.music

import android.annotation.SuppressLint
import android.content.Intent
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi

/** The bar above the tabs while music plays: the song, play/pause, and a thin progress line. Tap for Now playing. */
@UnstableApi
@SuppressLint("ViewConstructor")
class MiniPlayer(private val a: MusicBase) : FrameLayout(a) {
    private val dark = 0xFF0A0F1F.toInt()
    private val coverSlot = FrameLayout(a)
    private val title: TextView = a.text("", 0.95f, 0xFFFFFFFF.toInt(), bold = true)
    private val sub: TextView = a.text("", 0.8f, 0xCCFFFFFF.toInt())
    private val playBtn: ImageView
    private val progress = View(a)
    private var lastKey: String? = null
    private val tick = object : Runnable {
        override fun run() {
            drawProgress()
            if (isAttachedToWindow) postDelayed(this, 1000)
        }
    }
    private val changed: () -> Unit = { post { draw() } }

    init {
        val inner = a.hbox().apply {
            background = PlentyUi.rounded(a, dark, 16)
            setPadding(a.dp(8), a.dp(8), a.dp(4), a.dp(10))
            isClickable = true
            contentDescription = "Now playing"
            setOnClickListener { a.startActivity(Intent(a, NowPlayingActivity::class.java)) }
        }
        inner.addView(coverSlot, LinearLayout.LayoutParams(a.dp(44), a.dp(44)))
        val words = a.vbox().apply { setPadding(a.dp(10), 0, a.dp(6), 0) }
        words.addView(title)
        words.addView(sub)
        inner.addView(words, a.weight())
        playBtn = a.iconButton(R.drawable.mu_ic_pause, "Pause", 0xFFFFFFFF.toInt()) { MusicPlayer.toggle() }
        inner.addView(playBtn)
        inner.addView(a.iconButton(R.drawable.mu_ic_next, "Next song", 0xFFFFFFFF.toInt()) { MusicPlayer.next() })
        addView(inner, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
        addView(progress, LayoutParams(0, a.dp(3)).apply { gravity = Gravity.BOTTOM or Gravity.START; leftMargin = a.dp(10); bottomMargin = a.dp(2) })
        progress.background = PlentyUi.rounded(a, PlentyTheme.accentColor(a), 2)
        setPadding(a.dp(8), a.dp(6), a.dp(8), a.dp(6))
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        MusicPlayer.onChange(changed)
        draw()
        post(tick)
    }

    override fun onDetachedFromWindow() {
        MusicPlayer.removeListener(changed)
        removeCallbacks(tick)
        super.onDetachedFromWindow()
    }

    fun draw() {
        val t = MusicPlayer.current
        visibility = if (t == null) GONE else VISIBLE
        if (t == null) return
        if (t.key != lastKey) {
            lastKey = t.key
            coverSlot.removeAllViews()
            coverSlot.addView(a.cover(t.sourceId, t.cover, t.album.ifEmpty { t.title }, 44, 10))
        }
        title.text = t.title
        sub.text = listOf(t.artist, a.sourceName(t.sourceId)).filter { it.isNotEmpty() }.joinToString(" · ")
        val playing = MusicPlayer.isPlaying
        playBtn.setImageResource(if (playing) R.drawable.mu_ic_pause else R.drawable.mu_ic_play)
        playBtn.contentDescription = if (playing) "Pause" else "Play"
        drawProgress()
    }

    private fun drawProgress() {
        val d = MusicPlayer.duration()
        val w = width - a.dp(36)
        val lp = progress.layoutParams
        lp.width = if (d > 0 && w > 0) (w * (MusicPlayer.position().toFloat() / d)).toInt().coerceIn(0, w) else 0
        progress.layoutParams = lp
    }
}

fun MusicBase.sourceName(id: String): String = Library.get(this).account(id)?.let { a ->
    if (a.kind == "local") "On this phone" else org.plentysoftware.music.sources.Source.kindName(a.kind).substringBefore(" /")
} ?: ""
