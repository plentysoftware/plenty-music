package org.plentysoftware.music

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.core.content.FileProvider
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import java.io.File
import java.util.Calendar

/**
 * Your listening story: hours, top artist, busiest time and top songs, for this month, this year or all time.
 * Worked out on this phone from what played in Plenty Music, plus play counts from your servers for all time.
 */
@UnstableApi
class StatsActivity : MusicBase() {
    private val dark = 0xFF0A0F1F.toInt()
    private val white = 0xFFFFFFFF.toInt()
    private val dim = 0xB3FFFFFF.toInt()
    private lateinit var body: LinearLayout
    private var range = "year"

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        body = vbox().apply { setPadding(dp(16), dp(12), dp(16), dp(24)); setBackgroundColor(dark) }
        setContentView(ScrollView(this).apply { setBackgroundColor(dark); isFillViewport = true; addView(body); clearOfSystemBars(this) })
    }

    override fun onResume() {
        super.onResume()
        window.setStatusBarAppearance(dark)
        window.setNavigationBarAppearance(dark)
        draw()
    }

    private fun since(): Long {
        val c = Calendar.getInstance()
        return when (range) {
            "month" -> { c.set(Calendar.DAY_OF_MONTH, 1); c.set(Calendar.HOUR_OF_DAY, 0); c.set(Calendar.MINUTE, 0); c.timeInMillis }
            "year" -> { c.set(Calendar.DAY_OF_YEAR, 1); c.set(Calendar.HOUR_OF_DAY, 0); c.set(Calendar.MINUTE, 0); c.timeInMillis }
            else -> 0L
        }
    }

    private fun draw() {
        body.removeAllViews()
        val yellow = PlentyTheme.accentColor(this)
        val head = hbox()
        head.addView(iconButton(R.drawable.mu_ic_back, "Back", white, 0x1AFFFFFF) { finish() })
        head.addView(View(this), spacer())
        val seg = hbox().apply { background = PlentyUi.rounded(this@StatsActivity, 0x1AFFFFFF, 18); setPadding(dp(3), dp(3), dp(3), dp(3)) }
        listOf("month" to "Month", "year" to "Year", "all" to "All time").forEach { (id, label) ->
            seg.addView(text(label, 0.82f, if (range == id) dark else white, bold = true).apply {
                gravity = Gravity.CENTER; minHeight = dp(42); setPadding(dp(12), 0, dp(12), 0)
                background = if (range == id) PlentyUi.rounded(this@StatsActivity, yellow, 16) else null
                isClickable = true; contentDescription = label + if (range == id) ", selected" else ""
                setOnClickListener { range = id; draw() }
            })
        }
        head.addView(seg)
        head.addView(View(this), spacer())
        head.addView(iconButton(R.drawable.mu_ic_share, "Share", white, 0x1AFFFFFF) { share() })
        body.addView(head, matchW())
        val story = PlayLog.get(this).story(since())
        val lib = Library.get(this)
        val label = when (range) { "month" -> "This month"; "year" -> "This year"; else -> "All time" }
        val hero = vbox().apply { background = PlentyUi.rounded(this@StatsActivity, PlentyTheme.shownBarColor(this@StatsActivity), 24); setPadding(dp(18), dp(18), dp(18), dp(18)) }
        hero.addView(text("Your listening story · $label", 0.85f, dim))
        hero.addView(text("%.0f".format(story.hours), 3f, yellow, bold = true))
        hero.addView(text(if (story.hours.toInt() == 1) "hour of music" else "hours of music", 1.05f, white, bold = true))
        hero.addView(text("${fmtCount(story.plays, "play")} · ${fmtCount(story.songs, "different song")}", 0.85f, dim))
        body.addView(hero, matchW(14))
        val grid = hbox().apply { gravity = Gravity.TOP }
        val left = vbox().apply { background = PlentyUi.rounded(this@StatsActivity, 0x12FFFFFF, 18); setPadding(dp(14), dp(14), dp(14), dp(14)) }
        left.addView(text("Top artist", 0.78f, dim))
        val artist = story.topArtist
        val art = lib.merged().artists.firstOrNull { Match.norm(it.name) == Match.norm(artist) }
        // keep the avatar's own size (a wrap-content size squashed it into an oval)
        left.addView(cover(art?.sourceId ?: "", art?.image, artist.ifEmpty { "?" }, 56, 0, round = true), android.widget.LinearLayout.LayoutParams(dp(56), dp(56)).apply { topMargin = dp(6) })
        left.addView(text(artist.ifEmpty { "Not yet" }, 1f, white, bold = true).apply { setPadding(0, dp(6), 0, 0) })
        if (story.topArtistPlays > 0) left.addView(text(fmtCount(story.topArtistPlays, "play"), 0.8f, dim))
        grid.addView(left, weight())
        val right = vbox().apply { background = PlentyUi.rounded(this@StatsActivity, 0x12FFFFFF, 18); setPadding(dp(14), dp(14), dp(14), dp(14)) }
        right.addView(text("Busiest time", 0.78f, dim))
        val bars = hbox().apply { gravity = Gravity.BOTTOM; setPadding(0, dp(6), 0, 0) }
        val max = story.hourly.maxOrNull()?.coerceAtLeast(1) ?: 1
        for (h in 0 until 24 step 3) {
            val v = (h until h + 3).sumOf { story.hourly[it] }
            val top = (h until h + 3).contains(story.busiestHour)
            bars.addView(View(this).apply { background = PlentyUi.rounded(this@StatsActivity, if (top && story.plays > 0) yellow else 0x4DFFFFFF, 3) },
                LinearLayout.LayoutParams(0, dp((8 + 48 * v / (max * 3).coerceAtLeast(1)).coerceAtMost(56)), 1f).apply { marginEnd = dp(3) })
        }
        right.addView(bars, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(56)))
        right.addView(text(partOfDay(story.busiestHour, story.plays), 1f, white, bold = true).apply { setPadding(0, dp(6), 0, 0) })
        if (story.plays > 0) right.addView(text("Mostly around ${hourText(story.busiestHour)}", 0.8f, dim))
        grid.addView(right, weight().apply { marginStart = dp(10) })
        body.addView(grid, matchW(12))
        body.addView(text("Top songs", 1.15f, white, bold = true).apply { setPadding(dp(2), dp(18), 0, dp(6)) })
        val top = if (range == "all" && story.top.isEmpty()) {
            lib.merged().tracks.filter { it.playCount > 0 }.sortedByDescending { it.playCount }.take(10).map { it to it.playCount }
        } else story.top.mapNotNull { (p, n) -> (lib.track(p.key) ?: Track(p.sourceId, p.key, p.title, p.artist, p.album, cover = p.cover)) to n }
        if (top.isEmpty()) body.addView(text("Play some music and your story starts here.", 0.9f, dim))
        val tracks = top.map { it.first }
        top.forEachIndexed { i, (t, n) ->
            val row = hbox().apply { minimumHeight = dp(54); isClickable = true; setOnClickListener { MusicPlayer.play(this@StatsActivity, tracks, i, "Your top songs") } }
            row.addView(text("${i + 1}", 1f, yellow, bold = true).apply { minWidth = dp(26) })
            row.addView(cover(t.sourceId, t.cover, t.album.ifEmpty { t.title }, 42, 8))
            val w = vbox().apply { setPadding(dp(12), 0, dp(6), 0) }
            w.addView(text(t.title, 0.95f, white, bold = true))
            w.addView(text(t.artist, 0.8f, dim))
            row.addView(w, weight())
            row.addView(text(fmtCount(n, "play"), 0.78f, dim))
            body.addView(row, matchW())
        }
        body.addView(text("From what played in Plenty Music on this phone" + (if (range == "all") ", and play counts from your servers" else "") + ". It stays on your phone.", 0.75f, dim, lines = 3).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(20), dp(8), 0) }, matchW())
    }

    private fun partOfDay(h: Int, plays: Int) = if (plays == 0) "Not yet" else when (h) { in 5..11 -> "Mornings"; in 12..16 -> "Afternoons"; in 17..21 -> "Evenings"; else -> "Late nights" }
    private fun hourText(h: Int) = when { h == 0 -> "midnight"; h < 12 -> "$h am"; h == 12 -> "midday"; else -> "${h - 12} pm" }

    private fun share() {
        val v = body
        val bmp = Bitmap.createBitmap(v.width.coerceAtLeast(1), v.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
        v.draw(Canvas(bmp))
        val f = File(File(cacheDir, "shared").apply { mkdirs() }, "listening-story.png")
        f.outputStream().use { bmp.compress(Bitmap.CompressFormat.PNG, 95, it) }
        val uri = FileProvider.getUriForFile(this, "$packageName.provider", f)
        startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("image/png").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), "Share your listening story"))
    }
}
