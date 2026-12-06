package org.plentysoftware.music

import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.sources.JellyfinSource
import org.plentysoftware.music.sources.Source
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/** Adding (or changing) a music source: pick the kind, then its address and sign-in. Checked before it's saved. */
@UnstableApi
class SourceActivity : MusicBase() {
    private lateinit var top: PlentyTopBar
    private lateinit var content: LinearLayout
    private var kind: String? = null
    private var editing: Account? = null
    private val fields = LinkedHashMap<String, EditText>()
    /** What the person has typed, kept when the page is drawn again (Save, an error, turning the phone). */
    private val typed = HashMap<String, String>()
    private var busy = false
    private var message: String? = null
    private var quickCode: String? = null
    private var quickSecret: String? = null
    private val handler = Handler(Looper.getMainLooper())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        editing = intent.getStringExtra("id")?.let { Library.get(this).account(it) }
        kind = savedInstanceState?.getString("kind") ?: editing?.kind
        savedInstanceState?.getBundle("typed")?.let { b -> b.keySet().forEach { k -> b.getString(k)?.let { typed[k] = it } } }
        message = savedInstanceState?.getString("message")
        // filled in from Plenty Connect (Emby, or a Jellyfin without Quick Connect): only the password is left to type
        if (savedInstanceState == null && editing == null) intent.getStringExtra("prefill_kind")?.let { k ->
            kind = k
            listOf("name", "url", "away", "user").forEach { f -> intent.getStringExtra("prefill_$f")?.takeIf { it.isNotEmpty() }?.let { typed[f] = it } }
            message = intent.getStringExtra("prefill_message")
        }
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        top.showBack { if (kind != null && editing == null) { kind = null; quickSecret = null; quickCode = null; typed.clear(); message = null; draw() } else finish() }
        root.addView(top)
        content = vbox().apply { setPadding(dp(16), dp(12), dp(16), dp(24)) }
        root.addView(ScrollView(this).apply { addView(content); setBackgroundColor(page) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        draw()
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
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("kind", kind)
        // passwords aren't kept in the saved state: they're typed again after the app was closed in the background
        outState.putBundle("typed", Bundle().apply { typed.filterKeys { it != "password" }.forEach { (k, v) -> putString(k, v) } })
        outState.putString("message", message)
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    private fun draw() {
        content.removeAllViews()
        fields.clear()
        val k = kind
        if (k == null) {
            top.setTitle("Add a music source")
            listOf(
                Triple("jellyfin", "Jellyfin", "Your Jellyfin server. Sign in with your own Jellyfin account, or Quick Connect."),
                Triple("subsonic", "Navidrome / Subsonic", "Navidrome, Gonic, Airsonic, Ampache, Nextcloud Music, or any Subsonic server."),
                Triple("emby", "Emby", "Your Emby server."),
                Triple("webdav", "WebDAV folder", "A music folder on Nextcloud, a NAS or anything that shares over WebDAV."),
                Triple("smb", "Network folder (SMB)", "A shared folder on TrueNAS, Windows or Samba."),
            ).forEach { (id, name, about) ->
                content.addView(hbox().apply {
                    background = bg(card, 18)
                    setPadding(dp(14), dp(14), dp(14), dp(14))
                    isClickable = true
                    contentDescription = "$name. $about"
                    setOnClickListener { kind = id; draw() }
                    addView(android.widget.FrameLayout(this@SourceActivity).apply {
                        background = PlentyUi.rounded(this@SourceActivity, bar, 12)
                        addView(icon(if (id == "webdav" || id == "smb") R.drawable.mu_ic_folder else R.drawable.mu_ic_server, PlentyTheme.onColor(bar), 22), android.widget.FrameLayout.LayoutParams(dp(22), dp(22), Gravity.CENTER))
                    }, LinearLayout.LayoutParams(dp(44), dp(44)))
                    val w = vbox().apply { setPadding(dp(12), 0, 0, 0) }
                    w.addView(text(name, 1.05f, bold = true))
                    w.addView(text(about, 0.84f, muted, lines = 3))
                    addView(w, weight())
                }, matchW(10))
            }
            content.addView(note("Songs on this phone are already in: Plenty Music reads Android's media library."))
            return
        }
        top.setTitle(Source.kindName(k))
        val e = editing
        fun field(id: String, label: String, hint: String, value: String, password: Boolean = false, url: Boolean = false) {
            content.addView(text(label, 0.88f, muted, bold = true).apply { setPadding(dp(4), dp(14), 0, dp(4)) })
            val f = EditText(this).apply {
                this.hint = hint
                contentDescription = label
                setText(typed[id] ?: value)
                addTextChangedListener(object : android.text.TextWatcher {
                    override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun afterTextChanged(s: android.text.Editable?) { typed[id] = s?.toString() ?: "" }
                })
                setTextColor(ink)
                // hint words readable on the field's own colour (WCAG 2.2 AA, 4.5:1)
                PlentyUi.readableHint(this, card)
                isSingleLine = true
                isEnabled = !busy
                inputType = when {
                    password -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
                    url -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
                    // names and folders: no autocorrect changing a user name or a path
                    id == "user" || id == "path" -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                    else -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_WORDS
                }
                // Next moves down the form; the password's Done signs in
                imeOptions = if (password) android.view.inputmethod.EditorInfo.IME_ACTION_DONE else android.view.inputmethod.EditorInfo.IME_ACTION_NEXT
                if (password) setOnEditorActionListener { _, action, _ ->
                    if (action == android.view.inputmethod.EditorInfo.IME_ACTION_DONE) { if (!busy) save(); true } else false
                }
                background = PlentyUi.rounded(this@SourceActivity, card, 14)
                setPadding(dp(14), dp(12), dp(14), dp(12))
                minHeight = dp(52)
            }
            fields[id] = f
            content.addView(f, matchW())
        }
        field("name", "Name", Source.kindName(k), e?.name ?: "")
        when (k) {
            "jellyfin", "emby", "subsonic" -> {
                field("url", "Address", if (k == "subsonic") "https://music.example.com" else "http://192.168.1.10:8096", e?.url ?: "", url = true)
                field("away", "Address away from home (optional)", "https://jellyfin.example.com", e?.awayUrl ?: "", url = true)
                field("user", "User name", "Your user name on the server", e?.user ?: "")
                field("password", "Password", if (e != null) "Leave empty to keep the current one" else "Your password", "", password = true)
            }
            "webdav" -> {
                field("url", "Address", "https://cloud.example.com/remote.php/dav/files/you", e?.url ?: "", url = true)
                field("path", "Music folder", "Music", e?.path ?: "Music")
                field("user", "User name (optional)", "", e?.user ?: "")
                field("password", "Password or app password", if (e != null) "Leave empty to keep the current one" else "", "", password = true)
            }
            "smb" -> {
                field("url", "Computer", "192.168.1.10 or truenas.local", e?.url ?: "", url = true)
                field("path", "Share and folder", "media/music", e?.path ?: "")
                field("user", "User name", "", e?.user ?: "")
                field("password", "Password", if (e != null) "Leave empty to keep the current one" else "", "", password = true)
            }
        }
        if (k == "jellyfin" || k == "emby") content.addView(note("Sign in with your own account: what you like and the playlists you make are saved on the server as yours, the same as in the Jellyfin app."))
        message?.let { content.addView(text(it, 0.9f, if (it.startsWith("✓")) PlentyTheme.textAccent(this) else 0xFFDC2626.toInt(), lines = 0).apply { setPadding(dp(4), dp(14), dp(4), 0) }) }
        val buttons = hbox().apply { setPadding(0, dp(18), 0, 0) }
        buttons.addView(button(if (busy) "Checking…" else if (e != null) "Save" else "Sign in and add", null) { if (!busy) save() })
        if (k == "jellyfin" && e == null) buttons.addView(button("Quick Connect", null, main = false) { if (!busy) quickConnect() }, wrap().apply { marginStart = dp(8) })
        content.addView(buttons, matchW())
        quickCode?.let { code ->
            content.addView(vbox().apply {
                gravity = Gravity.CENTER_HORIZONTAL
                background = PlentyUi.rounded(this@SourceActivity, soft, 20)
                setPadding(dp(16), dp(16), dp(16), dp(16))
                addView(text("Quick Connect code", 0.9f, muted))
                addView(text(code, 2.2f, bold = true).apply { letterSpacing = 0.2f })
                addView(text("In the Jellyfin app or website you're signed in to, go to your profile › Quick Connect and type this code. This page signs in by itself.", 0.85f, muted, lines = 0).apply { gravity = Gravity.CENTER })
            }, matchW(16))
        }
    }

    /** What's in a field: what was typed, else what it started with. Read on the main thread before any work starts. */
    private fun value(id: String) = (typed[id] ?: fields[id]?.text?.toString())?.trim() ?: ""

    private fun cleanUrl(u: String): String {
        val t = u.trim().trimEnd('/')
        if (t.isEmpty()) return t
        return if (kind == "smb" || t.startsWith("http://") || t.startsWith("https://")) t else "http://$t"
    }

    private fun save() {
        val k = kind ?: return
        val url = cleanUrl(value("url"))
        if (url.isEmpty()) { message = "Add the address first"; draw(); return }
        val name = value("name").ifEmpty { Source.kindName(k) }
        val typedPassword = fields["password"]?.text?.toString() ?: typed["password"] ?: ""
        val pass = typedPassword.ifEmpty { editing?.password ?: "" }
        val user = value("user")
        val away = cleanUrl(value("away"))
        val path = value("path")
        val was = editing
        busy = true
        message = null
        draw()
        ensureBackgroundThread {
            try {
                // plain http only at home: a password or key sent over the internet in the open could be read on the way
                if (k != "smb") listOf(url, away).filter { it.isNotEmpty() }.firstOrNull { !Net.allowed(it) }?.let { throw java.io.IOException(Net.HTTP_AWAY) }
                val account: Account = when (k) {
                    "jellyfin", "emby" -> {
                        val signed = if (was != null && typedPassword.isEmpty() && was.url == url && was.user == user) was
                        else JellyfinSource.signIn(this, k, url, user, typedPassword, name)
                        signed.copy(id = was?.id ?: signed.id, name = name, awayUrl = away)
                    }
                    else -> Account(
                        id = was?.id ?: java.util.UUID.randomUUID().toString(), kind = k, name = name, url = url, user = user,
                        password = pass, awayUrl = away, path = path, enabled = was?.enabled ?: true,
                    )
                }
                Source.open(this, account).check()
                Library.get(this).addOrUpdate(account)
                Library.get(this).refresh(account.id)
                runOnUiThread {
                    toast("${account.name} added. Your library is coming in now.")
                    finish()
                }
            } catch (e: Exception) {
                runOnUiThread {
                    busy = false
                    message = Library.friendly(e)
                    if (!isDestroyed) draw()
                }
            }
        }
    }

    private fun quickConnect() {
        val url = cleanUrl(value("url"))
        if (url.isEmpty()) { message = "Add the address first"; draw(); return }
        busy = true
        draw()
        ensureBackgroundThread {
            try {
                if (!Net.allowed(url)) throw java.io.IOException(Net.HTTP_AWAY)
                val (secret, code) = JellyfinSource.quickConnectStart(this, url)
                runOnUiThread {
                    quickSecret = secret
                    quickCode = code
                    busy = false
                    if (!isDestroyed) { draw(); poll(url) }
                }
            } catch (e: Exception) {
                runOnUiThread {
                    busy = false
                    message = if (e is Http.HttpException && e.code == 401) "Quick Connect is turned off on this server. Sign in with your user name and password." else Library.friendly(e)
                    if (!isDestroyed) draw()
                }
            }
        }
    }

    private fun poll(url: String) {
        val secret = quickSecret ?: return
        handler.postDelayed({
            val name = value("name").ifEmpty { "Jellyfin" }
            ensureBackgroundThread {
                val a = runCatching { JellyfinSource.quickConnectFinish(this, url, secret, name) }.getOrNull()
                runOnUiThread {
                    if (isDestroyed || quickSecret != secret) return@runOnUiThread
                    if (a != null) {
                        val acc = a.copy(awayUrl = cleanUrl(value("away")))
                        Library.get(this).addOrUpdate(acc)
                        Library.get(this).refresh(acc.id)
                        toast("Signed in as ${acc.user}. Your library is coming in now.")
                        finish()
                    } else poll(url)
                }
            }
        }, 3000)
    }
}
