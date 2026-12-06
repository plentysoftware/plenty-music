package org.plentysoftware.music

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.RippleDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.media3.common.util.UnstableApi
import com.bumptech.glide.Glide
import com.bumptech.glide.load.resource.bitmap.RoundedCorners
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.fossify.commons.activities.BaseSimpleActivity
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

abstract class MusicBase : BaseSimpleActivity() {
    override fun getAppIconIDs() = arrayListOf(R.mipmap.ic_launcher)
    override fun getAppLauncherName() = getString(R.string.app_launcher_name)
    override fun getRepositoryName() = null

    @UnstableApi
    override fun onCreate(savedInstanceState: android.os.Bundle?) {
        super.onCreate(savedInstanceState)
        // every screen can show the player: when Android brings back a screen after closing the app in the
        // background (Now playing, a Jam), the player has to be there before anything asks it
        MusicPlayer.init(this)
    }

    val page get() = getProperBackgroundColor()
    val ink get() = getProperTextColor()
    /** Quieter words: still 4.5:1 (WCAG 2.2 AA) on the page and on cards, whichever is harder to read on. */
    val muted get() = PlentyTheme.readableHint(ink, if (PlentyTheme.contrastRatio(ink, card) < PlentyTheme.contrastRatio(ink, page)) card else page, softest = 0.42f)
    val card get() = PlentyUi.cardColor(this)
    val accent get() = PlentyTheme.buttonColor(this)
    val bar get() = PlentyTheme.shownBarColor(this)
    val soft get() = PlentyTheme.mix(card, accent, if (PlentyTheme.isDark(this)) 0.28f else 0.2f)
    fun dp(v: Int) = PlentyUi.dp(this, v)

    /** For full-screen pages with no top bar: keep their content clear of the status bar and the gesture bar. */
    fun clearOfSystemBars(v: View) {
        val l = v.paddingLeft; val t = v.paddingTop; val r = v.paddingRight; val b = v.paddingBottom
        v.setOnApplyWindowInsetsListener { view, insets ->
            val bars = androidx.core.view.WindowInsetsCompat.toWindowInsetsCompat(insets, view)
                .getInsets(androidx.core.view.WindowInsetsCompat.Type.systemBars() or androidx.core.view.WindowInsetsCompat.Type.displayCutout())
            view.setPadding(l + bars.left, t + bars.top, r + bars.right, b + bars.bottom)
            insets
        }
        v.requestApplyInsets()
    }

    fun bg(color: Int, radius: Int) = RippleDrawable(
        ColorStateList.valueOf(PlentyTheme.mix(color, if (PlentyTheme.luminance(color) > 0.5) 0xFF000000.toInt() else 0xFFFFFFFF.toInt(), 0.16f)),
        PlentyUi.rounded(this, color, radius, stroke = if (PlentyTheme.isSimple(this) || PlentyTheme.highContrast(this)) muted else 0), null,
    )

    fun text(s: CharSequence, scale: Float = 1f, color: Int = ink, bold: Boolean = false, lines: Int = 1) = PlentyUi.text(this, s, scale, color, bold).apply {
        if (lines > 0) { maxLines = lines; ellipsize = TextUtils.TruncateAt.END }
    }

    fun vbox(pad: Int = 0) = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; if (pad > 0) setPadding(dp(pad), dp(pad), dp(pad), dp(pad)) }
    fun hbox() = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    fun wrap() = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT)
    fun matchW(top: Int = 0) = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(top) }
    fun weight() = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
    /** An empty gap that takes the spare width in a row (a bare View set to wrap would take all the height too). */
    fun spacer() = LinearLayout.LayoutParams(0, 1, 1f)

    fun icon(res: Int, tint: Int, sizeDp: Int = 24) = ImageView(this).apply {
        setImageResource(res)
        imageTintList = ColorStateList.valueOf(tint)
        layoutParams = LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    fun iconButton(res: Int, description: String, tint: Int = ink, back: Int? = null, size: Int = 48, onClick: () -> Unit) = ImageView(this).apply {
        setImageResource(res)
        imageTintList = ColorStateList.valueOf(tint)
        scaleType = ImageView.ScaleType.CENTER
        contentDescription = description
        background = if (back != null) bg(back, size / 2) else bg(0x00000000, size / 2)
        isClickable = true
        isFocusable = true
        setOnClickListener { onClick() }
        layoutParams = LinearLayout.LayoutParams(dp(if (PlentyTheme.bigTouch(this@MusicBase)) maxOf(size, 52) else size), dp(if (PlentyTheme.bigTouch(this@MusicBase)) maxOf(size, 52) else size))
    }

    /** A pill button: filled with the accent (main) or soft. */
    fun button(label: String, iconRes: Int? = null, main: Boolean = true, onClick: () -> Unit): View {
        val fill = if (main) accent else soft
        val fg = if (main) PlentyTheme.onColor(fill) else PlentyTheme.readableAccent(accent, fill, true)
        return hbox().apply {
            gravity = Gravity.CENTER
            background = bg(fill, 24)
            minimumHeight = dp(if (PlentyTheme.bigTouch(this@MusicBase)) 56 else 48)
            setPadding(dp(16), 0, dp(18), 0)
            isClickable = true
            isFocusable = true
            contentDescription = label
            setOnClickListener { onClick() }
            if (iconRes != null) addView(icon(iconRes, fg, 20).apply { (layoutParams as LinearLayout.LayoutParams).marginEnd = dp(8) })
            addView(text(label, 0.95f, fg, bold = true))
        }
    }

    fun chip(label: String, on: Boolean, onClick: () -> Unit) = text(label, 0.88f, if (on) PlentyTheme.onColor(accent) else ink, bold = on).apply {
        gravity = Gravity.CENTER
        background = bg(if (on) accent else card, 18)
        // 48dp to tap (WCAG 2.2 AA and Android's own advice)
        minHeight = dp(if (PlentyTheme.bigTouch(this@MusicBase)) 56 else 48)
        setPadding(dp(14), 0, dp(14), 0)
        isClickable = true
        isFocusable = true
        contentDescription = label
        // screen readers say "selected" for the chip that's on
        isSelected = on
        androidx.core.view.ViewCompat.setAccessibilityDelegate(this, object : androidx.core.view.AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: androidx.core.view.accessibility.AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = android.widget.Button::class.java.name
                if (on) info.stateDescription = getString(org.fossify.commons.R.string.plenty_selected)
            }
        })
        setOnClickListener { onClick() }
    }

    fun chips(items: List<Pair<String, String>>, selected: String, onPick: (String) -> Unit): View {
        val row = hbox()
        items.forEach { (id, label) -> row.addView(chip(label, id == selected) { onPick(id) }, wrap().apply { marginEnd = dp(8) }) }
        return HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(row) }
    }

    fun section(title: String, action: String? = null, onAction: (() -> Unit)? = null): View = hbox().apply {
        setPadding(dp(2), dp(18), dp(2), dp(8))
        addView(text(title, 1.18f, bold = true), weight())
        if (action != null && onAction != null) addView(text(action, 0.88f, PlentyTheme.textAccent(this@MusicBase), bold = true).apply {
            setPadding(dp(12), dp(8), dp(8), dp(8)); minHeight = dp(48); gravity = Gravity.CENTER_VERTICAL
            isClickable = true; isFocusable = true; contentDescription = "$action: $title"; setOnClickListener { onAction() }
        })
    }

    fun note(s: String) = text(s, 0.85f, muted, lines = 0).apply { setPadding(dp(4), dp(8), dp(4), dp(8)) }

    fun empty(iconRes: Int, title: String, body: String, action: String? = null, onAction: (() -> Unit)? = null): View = vbox().apply {
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(dp(24), dp(48), dp(24), dp(24))
        addView(ImageView(this@MusicBase).apply {
            setImageResource(iconRes); imageTintList = ColorStateList.valueOf(PlentyTheme.textAccent(this@MusicBase))
            background = PlentyUi.rounded(this@MusicBase, soft, 24); scaleType = ImageView.ScaleType.CENTER
        }, LinearLayout.LayoutParams(dp(72), dp(72)))
        addView(text(title, 1.15f, bold = true, lines = 0).apply { gravity = Gravity.CENTER; setPadding(0, dp(16), 0, dp(6)) })
        addView(text(body, 0.9f, muted, lines = 0).apply { gravity = Gravity.CENTER })
        if (action != null && onAction != null) addView(button(action, null, true, onAction), wrap().apply { topMargin = dp(18) })
    }

    // --- covers ---

    fun coverUrl(sourceId: String, cover: String?, size: Int = 400): String? {
        if (cover.isNullOrEmpty()) return null
        return Library.get(this).source(sourceId)?.coverUrl(cover, size) ?: cover
    }

    /** A square cover (or a coloured tile with the first letter when there's no picture). */
    fun cover(sourceId: String, cover: String?, name: String, sizeDp: Int, radiusDp: Int = 12, round: Boolean = false): View {
        val frame = FrameLayout(this)
        val colour = AVATAR[Math.floorMod(name.hashCode(), AVATAR.size)]
        val r = if (round) sizeDp / 2 else radiusDp
        frame.background = PlentyUi.rounded(this, colour, r)
        frame.addView(text(name.trim().take(1).uppercase(), sizeDp / 40f, 0xFFFFFFFF.toInt(), bold = true).apply { gravity = Gravity.CENTER },
            FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        val iv = ImageView(this).apply { scaleType = ImageView.ScaleType.CENTER_CROP; importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
        frame.addView(iv, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        val url = coverUrl(sourceId, cover, if (sizeDp > 120) 600 else 300)
        if (url != null && !isDestroyed) {
            runCatching {
                Glide.with(this).load(url).transform(RoundedCorners(dp(r).coerceAtLeast(1))).into(iv)
            }
        }
        frame.layoutParams = LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
        return frame
    }

    // --- rows ---

    @UnstableApi
    fun trackRow(t: Track, list: List<Track>, index: Int, from: String, showCover: Boolean = true, number: Int? = null, extraMenu: List<PlentyChoice> = emptyList()): View {
        val row = hbox().apply {
            background = bg(page, 14)
            setPadding(dp(4), dp(6), dp(0), dp(6))
            minimumHeight = dp(60)
            isClickable = true
            contentDescription = "${t.title}, ${t.artist}"
            setOnClickListener { MusicPlayer.play(this@MusicBase, list, index, from) }
            setOnLongClickListener { trackMenu(t, extraMenu); true }
        }
        val playing = MusicPlayer.current?.key == t.key
        if (number != null) row.addView(text(number.toString(), 0.9f, if (playing) PlentyTheme.textAccent(this) else muted).apply { gravity = Gravity.CENTER; minWidth = dp(32) })
        else if (showCover) row.addView(cover(t.sourceId, t.cover, t.album.ifEmpty { t.title }, 48, 10))
        val words = vbox().apply { setPadding(dp(12), 0, dp(4), 0) }
        words.addView(text(t.title, 1f, if (playing) PlentyTheme.textAccent(this) else ink, bold = true))
        val sub = listOfNotNull(t.artist.ifEmpty { null }, if (number == null) t.album.ifEmpty { null } else null).joinToString(" · ")
        words.addView(text(sub, 0.84f, muted))
        row.addView(words, weight())
        if (Downloads.get(this).isDownloaded(t.key)) row.addView(icon(R.drawable.mu_ic_downloaded, 0xFF16A34A.toInt(), 18).apply { contentDescription = "Downloaded" })
        if (t.liked) row.addView(icon(R.drawable.mu_ic_heart, PlentyTheme.textAccent(this), 16).apply { (layoutParams as LinearLayout.LayoutParams).marginStart = dp(6) })
        row.addView(iconButton(R.drawable.mu_ic_more, "More for ${t.title}", muted) { trackMenu(t, extraMenu) })
        return row
    }

    @UnstableApi
    fun trackMenu(t: Track, extra: List<PlentyChoice> = emptyList()) {
        val lib = Library.get(this)
        val src = lib.source(t)
        val caps = src?.caps ?: emptySet()
        val dl = Downloads.get(this)
        val choices = mutableListOf<PlentyChoice>()
        choices += PlentyChoice("Play next") { MusicPlayer.playNext(this, listOf(t)); toast("Playing next") }
        choices += PlentyChoice("Add to queue") { MusicPlayer.addToQueue(this, listOf(t)); toast("Added to the queue") }
        if (org.plentysoftware.music.sources.Cap.LIKE in caps) choices += PlentyChoice(if (t.liked) "Remove from liked songs" else "Like") { like(t, !t.liked) }
        if (org.plentysoftware.music.sources.Cap.EDIT_PLAYLISTS in caps) choices += PlentyChoice("Add to a playlist") { addToPlaylist(listOf(t)) }
        if (org.plentysoftware.music.sources.Cap.INSTANT_MIX in caps) choices += PlentyChoice("Song radio", "An endless mix of songs like this from your library") { songRadio(t) }
        if (t.sourceId != "local") {
            choices += if (dl.isDownloaded(t.key)) PlentyChoice("Remove the download", danger = true) { dl.remove(listOf(t.key)); toast("Removed from this phone") }
            else PlentyChoice("Download") { dl.download(listOf(t)); toast("Downloading") }
        }
        if (t.albumId.isNotEmpty()) choices += PlentyChoice("Go to the album") { ListActivity.openAlbum(this, t.sourceId, t.albumId, t.album) }
        if (t.artistId.isNotEmpty()) choices += PlentyChoice("Go to the artist") { ListActivity.openArtist(this, t.sourceId, t.artistId, t.artist) }
        choices += PlentyChoice("Share with someone", "A link, as a QR code or through another app") { MusicShare.song(this, t) }
        choices += extra
        PlentyDialogs.choose(this, t.title, listOf(t.artist, t.album).filter { it.isNotEmpty() }.joinToString(" · "), choices)
    }

    @UnstableApi
    fun like(t: Track, on: Boolean) {
        val updated = t.copy(liked = on)
        Library.get(this).updateTrack(updated)
        MusicPlayer.updateTrack(updated)
        ensureBackgroundThread {
            try {
                Library.get(this).source(t)?.setLiked(t, on)
            } catch (e: Exception) {
                runOnUiThread { toast(Library.friendly(e)) }
                Library.get(this).updateTrack(t)
            }
        }
    }

    @UnstableApi
    fun songRadio(t: Track) {
        if (Library.get(this).offline) { toast("Song radio needs your server. Turn off offline mode first."); return }
        toast("Making a mix…")
        ensureBackgroundThread {
            val mix = runCatching { Library.get(this).source(t)?.instantMix(t) }.getOrNull().orEmpty()
            runOnUiThread {
                if (mix.isEmpty()) toast("No mix came back for this song") else MusicPlayer.play(this, listOf(t) + mix.filter { it.key != t.key }, 0, "Song radio · ${t.title}")
            }
        }
    }

    /** Picks a playlist (from the same source as the songs) or makes a new one. */
    fun addToPlaylist(tracks: List<Track>) {
        if (tracks.isEmpty()) return
        val sourceId = tracks.first().sourceId
        val lib = Library.get(this)
        val src = lib.source(sourceId) ?: return
        val mine = lib.snapshotOf(sourceId).playlists.filter { it.canEdit }
        val choices = mutableListOf(PlentyChoice("New playlist…") {
            PlentyDialogs.ask(this, "New playlist", "Name") { name ->
                ensureBackgroundThread {
                    try {
                        val p = src.createPlaylist(name, tracks)
                        lib.updatePlaylists(sourceId, lib.snapshotOf(sourceId).playlists + p.copy(trackCount = tracks.size))
                        runOnUiThread { toast("Made \"$name\"") }
                    } catch (e: Exception) {
                        runOnUiThread { toast(Library.friendly(e)) }
                    }
                }
            }
        })
        mine.forEach { p ->
            choices += PlentyChoice(p.name, "${p.trackCount} songs") {
                ensureBackgroundThread {
                    try {
                        src.addToPlaylist(p, tracks)
                        lib.updatePlaylists(sourceId, lib.snapshotOf(sourceId).playlists.map { if (it.id == p.id) it.copy(trackCount = it.trackCount + tracks.size) else it })
                        runOnUiThread { toast("Added to ${p.name}") }
                    } catch (e: Exception) {
                        runOnUiThread { toast(Library.friendly(e)) }
                    }
                }
            }
        }
        PlentyDialogs.choose(this, "Add to a playlist", "Saved on ${lib.account(sourceId)?.name ?: "the server"}", choices)
    }

    fun open(cls: Class<out Activity>, extras: Intent.() -> Unit = {}) = startActivity(Intent(this, cls).apply(extras))

    companion object {
        val AVATAR = intArrayOf(0xFF1D4ED8.toInt(), 0xFF0E7490.toInt(), 0xFF9F1239.toInt(), 0xFF3F6212.toInt(), 0xFF7C2D12.toInt(), 0xFF6B21A8.toInt(), 0xFF1E3A5F.toInt(), 0xFFA16207.toInt())
    }
}

/** A fixed-size tile for horizontal rows (albums, playlists, mixes). */
fun MusicBase.tile(sourceId: String, cover: String?, title: String, sub: String, sizeDp: Int = 132, round: Boolean = false, onClick: () -> Unit): View = vbox().apply {
    isClickable = true
    contentDescription = "$title, $sub"
    background = bg(page, 14)
    setOnClickListener { onClick() }
    addView(cover(sourceId, cover, title, sizeDp, 14, round))
    addView(text(title, 0.9f, bold = true).apply { setPadding(0, dp(6), 0, 0); maxWidth = dp(sizeDp) })
    if (sub.isNotEmpty()) addView(text(sub, 0.8f, muted).apply { maxWidth = dp(sizeDp) })
}

fun MusicBase.tileRow(views: List<View>): View {
    val row = hbox().apply { gravity = Gravity.TOP }
    views.forEach { row.addView(it, wrap().apply { marginEnd = dp(12) }) }
    return HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(row) }
}

fun Context.fmtCount(n: Int, one: String, many: String = one + "s") = "$n " + if (n == 1) one else many

fun Typeface?.boldOf(): Typeface = Typeface.create(this, Typeface.BOLD)
