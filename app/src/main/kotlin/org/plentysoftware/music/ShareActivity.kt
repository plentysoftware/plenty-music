package org.plentysoftware.music

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/** Sharing a playlist with people on the same Jellyfin server: done in Jellyfin, so it's the same in every app. */
@UnstableApi
class ShareActivity : MusicBase() {
    private lateinit var top: PlentyTopBar
    private lateinit var content: LinearLayout
    private lateinit var playlist: Playlist
    private var users: List<ServerUser>? = null
    private var shares = HashMap<String, PlaylistShare?>()
    private var original = HashMap<String, PlaylistShare?>()
    private var problem: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        playlist = Http.json.decodeFromString(Playlist.serializer(), intent.getStringExtra("playlist") ?: run { finish(); return })
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        top.showBack { finish() }
        top.setTitle("Share ${playlist.name}")
        root.addView(top)
        content = vbox().apply { setPadding(dp(16), dp(12), dp(16), dp(24)) }
        root.addView(ScrollView(this).apply { addView(content); setBackgroundColor(page) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        load()
    }

    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        if (!isDestroyed) draw()
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
        draw()
    }

    private fun load() {
        ensureBackgroundThread {
            val src = Library.get(this).source(playlist.sourceId)
            try {
                val u = src?.users().orEmpty()
                val s = src?.shares(playlist).orEmpty().associate { it.userId to it }
                users = u
                u.forEach { shares[it.id] = s[it.id]; original[it.id] = s[it.id] }
            } catch (e: Exception) {
                problem = Library.friendly(e)
                users = emptyList()
            }
            runOnUiThread { if (!isDestroyed) draw() }
        }
    }

    private fun draw() {
        content.removeAllViews()
        content.addView(note("Shared inside ${Library.get(this).account(playlist.sourceId)?.name ?: "Jellyfin"}, so it's the same in the Jellyfin app and on the web. Listen: they can play it. Edit: they can add and take out songs."))
        val u = users
        if (u == null) { content.addView(note("Loading the people on the server…")); return }
        problem?.let { content.addView(note(it)) }
        if (u.isEmpty() && problem == null) content.addView(note("Nobody else is on this server yet."))
        u.forEach { user ->
            val row = hbox().apply { setPadding(dp(4), dp(8), dp(4), dp(8)); minimumHeight = dp(60) }
            row.addView(text(PlentyUi.initials(user.name), 0.95f, 0xFFFFFFFF.toInt(), bold = true).apply {
                gravity = Gravity.CENTER; background = PlentyUi.rounded(this@ShareActivity, AVATAR[Math.floorMod(user.name.hashCode(), AVATAR.size)], 20)
            }, LinearLayout.LayoutParams(dp(40), dp(40)))
            row.addView(text(user.name, 1f, bold = true).apply { setPadding(dp(12), 0, dp(8), 0) }, weight())
            val seg = hbox().apply { background = PlentyUi.rounded(this@ShareActivity, card, 18); setPadding(dp(3), dp(3), dp(3), dp(3)) }
            val now = shares[user.id]
            listOf(null to "None", false to "Listen", true to "Edit").forEach { (edit, label) ->
                val on = (edit == null && now == null) || (edit != null && now != null && now.canEdit == edit)
                seg.addView(text(label, 0.8f, if (on) PlentyTheme.onColor(accent) else muted, bold = true).apply {
                    gravity = Gravity.CENTER; minHeight = dp(36); setPadding(dp(10), 0, dp(10), 0)
                    background = if (on) PlentyUi.rounded(this@ShareActivity, accent, 15) else null
                    isClickable = true; contentDescription = "${user.name}: $label" + if (on) ", selected" else ""
                    setOnClickListener { shares[user.id] = edit?.let { PlaylistShare(user.id, it) }; draw() }
                })
            }
            row.addView(seg)
            content.addView(row, matchW())
        }
        content.addView(button("Save sharing", null) { save() }, matchW(18))
        content.addView(button("Export as M3U, CSV or JSPF", null, main = false) {
            ensureBackgroundThread {
                val tracks = runCatching { Library.get(this).source(playlist.sourceId)?.playlistTracks(playlist) }.getOrNull().orEmpty()
                runOnUiThread { PlaylistFiles.exportPicker(this, playlist.name, tracks) }
            }
        }, matchW(8))
    }

    private fun save() {
        val src = Library.get(this).source(playlist.sourceId) ?: return
        val changes = shares.filter { (id, s) -> original[id] != s }
        if (changes.isEmpty()) { finish(); return }
        ensureBackgroundThread {
            try {
                changes.forEach { (id, s) -> src.setShare(playlist, id, s) }
                runOnUiThread { toast("Sharing saved"); finish() }
            } catch (e: Exception) {
                runOnUiThread { toast(Library.friendly(e)) }
            }
        }
    }

    companion object {
        fun open(c: Context, p: Playlist) = c.startActivity(Intent(c, ShareActivity::class.java).putExtra("playlist", Http.json.encodeToString(Playlist.serializer(), p)))
    }
}
