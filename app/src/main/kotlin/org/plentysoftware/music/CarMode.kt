package org.plentysoftware.music

import android.Manifest
import android.app.Activity
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothDevice
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioDeviceInfo
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.WindowManager
import android.widget.LinearLayout
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.player.MusicPlayer
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance

/**
 * Car mode: big buttons when the phone is connected to the car. It switches on by itself when a car's Bluetooth
 * connects (cars say they're cars; any other device can be marked as one in Settings) and the app is open.
 */
object CarMode {
    @Volatile var inCar = false
        private set
    @Volatile private var shownFor: String? = null

    fun isCar(context: Context, device: BluetoothDevice?): Boolean {
        if (device == null) return false
        val name = try { if (hasBtPermission(context)) device.name ?: "" else "" } catch (_: SecurityException) { "" }
        if (name.isNotEmpty() && name in MusicPrefs(context).carDevices) return true
        val cls = try { device.bluetoothClass?.deviceClass } catch (_: SecurityException) { null }
        return cls == BluetoothClass.Device.AUDIO_VIDEO_CAR_AUDIO || cls == BluetoothClass.Device.AUDIO_VIDEO_HANDSFREE && name.contains(Regex("(?i)car|auto|toyota|ford|holden|mazda|hyundai|kia|nissan|chery|mitsubishi|subaru|vw|volkswagen|bmw|audi|tesla|honda|isuzu|ldv|gwm"))
    }

    fun hasBtPermission(context: Context) = Build.VERSION.SDK_INT < 31 || context.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

    fun connected(context: Context, device: BluetoothDevice?, on: Boolean) {
        if (!isCar(context, device)) return
        inCar = on
        if (!on) shownFor = null
    }

    /** The audio went to a Bluetooth device: check whether it's the car (needs no Bluetooth permission). */
    fun outputChanged(context: Context, device: AudioDeviceInfo?) {
        if (device == null || device.type != AudioDeviceInfo.TYPE_BLUETOOTH_A2DP) {
            inCar = false
            shownFor = null
            return
        }
        val name = device.productName?.toString() ?: ""
        if (name in MusicPrefs(context).carDevices) inCar = true
    }

    /** Opens car mode if the phone is in the car and it hasn't been shown for this drive yet. */
    @UnstableApi
    fun maybeOpen(a: Activity) {
        if (!MusicPrefs(a).carAuto || !inCar || a is CarModeActivity) return
        val drive = MusicPlayer.output
        if (shownFor == drive) return
        shownFor = drive
        a.startActivity(Intent(a, CarModeActivity::class.java))
    }
}

class CarReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        @Suppress("DEPRECATION")
        val device: BluetoothDevice? = if (Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE, BluetoothDevice::class.java) else intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE)
        when (intent.action) {
            BluetoothDevice.ACTION_ACL_CONNECTED -> CarMode.connected(context, device, true)
            BluetoothDevice.ACTION_ACL_DISCONNECTED -> CarMode.connected(context, device, false)
        }
    }
}

/** Driving: the song, three big buttons, and four big shortcuts. */
@UnstableApi
class CarModeActivity : MusicBase() {
    private lateinit var body: LinearLayout
    private val dark = 0xFF0A0F1F.toInt()
    private val changed: () -> Unit = { runOnUiThread { if (!isDestroyed) draw() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        body = vbox().apply { setPadding(dp(18), dp(24), dp(18), dp(26)); setBackgroundColor(dark) }
        setContentView(body)
        clearOfSystemBars(body)
        MusicPlayer.onChange(changed)
    }

    override fun onDestroy() {
        MusicPlayer.removeListener(changed)
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        window.setStatusBarAppearance(dark)
        window.setNavigationBarAppearance(dark)
        draw()
    }

    private fun draw() {
        body.removeAllViews()
        val white = 0xFFFFFFFF.toInt()
        val yellow = org.plentysoftware.theme.PlentyTheme.accentColor(this)
        val head = hbox()
        head.addView(text("Car mode", 1f, yellow, bold = true), weight())
        head.addView(button("Exit", null, main = false) { finish() })
        body.addView(head, matchW())
        val t = MusicPlayer.current
        val now = hbox().apply { setPadding(0, dp(20), 0, dp(16)) }
        if (t != null) now.addView(cover(t.sourceId, t.cover, t.album.ifEmpty { t.title }, 110, 18))
        val w = vbox().apply { setPadding(dp(16), 0, 0, 0) }
        w.addView(text(t?.title ?: "Nothing playing", 1.7f, white, bold = true, lines = 2))
        w.addView(text(t?.artist ?: "Pick something below", 1.2f, 0xB3FFFFFF.toInt()))
        now.addView(w, weight())
        body.addView(now, matchW())
        val controls = hbox().apply { gravity = Gravity.CENTER }
        controls.addView(iconButton(R.drawable.mu_ic_previous, "Previous", white, 0x1AFFFFFF, 100) { MusicPlayer.previous() })
        controls.addView(android.view.View(this), weight())
        controls.addView(iconButton(if (MusicPlayer.isPlaying) R.drawable.mu_ic_pause else R.drawable.mu_ic_play, if (MusicPlayer.isPlaying) "Pause" else "Play", dark, yellow, 120) { MusicPlayer.toggle() })
        controls.addView(android.view.View(this), weight())
        controls.addView(iconButton(R.drawable.mu_ic_next, "Next", white, 0x1AFFFFFF, 100) { MusicPlayer.next() })
        body.addView(controls, matchW(8))
        body.addView(android.view.View(this), LinearLayout.LayoutParams(1, 0, 1f))
        val lib = Library.get(this)
        val liked = lib.liked()
        val tiles = listOf(
            Triple("Liked songs", 0xFF1D4ED8.toInt()) { MusicPlayer.play(this, liked.shuffled(), 0, "Liked mix") },
            Triple("Shuffle everything", 0xFF0E7490.toInt()) { MusicPlayer.play(this, lib.merged().tracks.shuffled().take(500), 0, "Everything") },
            Triple("Downloads", 0x1AFFFFFF) { MusicPlayer.play(this, Downloads.get(this).all().mapNotNull { lib.track(it.key) }.shuffled(), 0, "Downloads") },
            Triple("Listen", yellow) { open(ListenActivity::class.java) },
        )
        tiles.chunked(2).forEach { pair ->
            val row = hbox()
            pair.forEachIndexed { i, (label, colour, go) ->
                row.addView(text(label, 1.15f, org.plentysoftware.theme.PlentyTheme.onColor(if (colour == 0x1AFFFFFF) dark else colour), bold = true, lines = 2).apply {
                    gravity = Gravity.BOTTOM or Gravity.START
                    background = bg(colour, 20)
                    setPadding(dp(16), dp(16), dp(16), dp(16))
                    isClickable = true
                    setOnClickListener { go() }
                }, LinearLayout.LayoutParams(0, dp(100), 1f).apply { if (i == 0) marginEnd = dp(12) })
            }
            body.addView(row, matchW(12))
        }
    }
}

/** Plenty Clock opens this to wake you up to music: a playlist, your liked songs, or a mix. */
@UnstableApi
class WakeActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 27) { setShowWhenLocked(true); setTurnScreenOn(true) }
        val what = intent.getStringExtra("play") ?: "liked"
        if (what == "stop" || what == "pause") {
            pauseForSnooze()
            setResult(RESULT_OK)
            finish()
            return
        }
        val fade = intent.getIntExtra("fade_seconds", 30).coerceIn(0, 600)
        val app = applicationContext
        if (MusicPlayer.started && snoozedAt > System.currentTimeMillis() - 3 * 3600_000L && MusicPlayer.exo.mediaItemCount > 0) {
            // ringing again after a snooze: carry on where it stopped
            snoozedAt = 0
            fadeIn(fade)
            MusicPlayer.exo.play()
            setResult(RESULT_OK)
            finish()
            return
        }
        Thread {
            val tracks = runCatching { wakeTracks(app, what) }.getOrDefault(emptyList())
            runOnUiThread {
                if (tracks.isNotEmpty()) {
                    MusicPlayer.init(app)
                    MusicPlayer.exo.volume = if (fade > 0) 0.05f else 1f
                    MusicPlayer.play(app, tracks.shuffled(), 0, "Wake-up music")
                    fadeIn(fade)
                }
                setResult(if (tracks.isNotEmpty()) RESULT_OK else RESULT_CANCELED)
                finish()
            }
        }.start()
    }

    companion object {
        @Volatile var snoozedAt = 0L

        fun pauseForSnooze() {
            if (!MusicPlayer.started) return
            MusicPlayer.exo.pause()
            snoozedAt = System.currentTimeMillis()
        }

        fun fadeIn(seconds: Int) {
            MusicPlayer.exo.volume = if (seconds > 0) 0.05f else 1f
            if (seconds <= 0) return
            val h = android.os.Handler(android.os.Looper.getMainLooper())
            for (i in 1..20) h.postDelayed({ MusicPlayer.exo.volume = (i / 20f).coerceAtLeast(0.05f) }, seconds * 1000L * i / 20)
        }

        /** The songs to wake up to: a playlist (from the server, or what's downloaded if it can't be reached), liked songs or a mix. */
        fun wakeTracks(context: Context, what: String): List<Track> {
            val lib = Library.get(context)
            val downloaded = Downloads.get(context)
            return when {
                what.startsWith("playlist:") -> {
                    val key = what.removePrefix("playlist:")
                    val p = lib.merged().playlists.firstOrNull { it.key == key }
                    val fromServer = p?.let { runCatching { lib.source(it.sourceId)?.playlistTracks(it) }.getOrNull() }
                    fromServer?.takeIf { it.isNotEmpty() } ?: lib.merged().tracks.filter { downloaded.isDownloaded(it.key) }
                }
                what == "mix" -> lib.merged().tracks.filter { it.liked || it.playCount > 2 }.ifEmpty { lib.merged().tracks }
                else -> lib.liked().ifEmpty { lib.merged().tracks.filter { downloaded.isDownloaded(it.key) } }
            }
        }
    }
}

/** Plenty Clock tells this when an alarm playing music is snoozed. */
@UnstableApi
class WakeReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == "org.plentysoftware.music.action.WAKE_PAUSE") WakeActivity.pauseForSnooze()
    }
}

/** Plenty Clock opens this to pick what an alarm wakes you up to. It hands back "play" and a "name" to show. */
@UnstableApi
class WakePickActivity : MusicBase() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val top = org.plentysoftware.ui.PlentyTopBar(this)
        top.showBack { setResult(RESULT_CANCELED); finish() }
        top.setTitle("Wake up to")
        root.addView(top)
        val body = vbox().apply { setPadding(dp(16), dp(12), dp(16), dp(24)) }
        root.addView(android.widget.ScrollView(this).apply { addView(body); setBackgroundColor(page) },
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        val lib = Library.get(this)
        fun pick(play: String, name: String) {
            setResult(RESULT_OK, Intent().putExtra("play", play).putExtra("name", name))
            finish()
        }
        fun row(title: String, sub: String, onClick: () -> Unit) {
            val r = vbox().apply {
                background = bg(card, 14); setPadding(dp(16), dp(12), dp(16), dp(12)); isClickable = true
                setOnClickListener { onClick() }
            }
            r.addView(text(title, 1f, ink, bold = true))
            r.addView(text(sub, 0.85f, muted, lines = 2))
            body.addView(r, matchW(8))
        }
        row("Liked songs", "Your liked songs, shuffled") { pick("liked", "Liked songs") }
        row("A mix of your music", "Liked and most-played songs, shuffled") { pick("mix", "A mix of your music") }
        val lists = lib.merged().playlists
        if (lists.isNotEmpty()) body.addView(section("Playlists"), matchW(16))
        lists.forEach { p -> row(p.name, fmtCount(p.trackCount, "song")) { pick("playlist:${p.key}", p.name) } }
        body.addView(note("If your server can't be reached when the alarm goes off, the songs downloaded to this phone play. " +
            "If there's nothing to play, Plenty Clock rings its own sound."), matchW(12))
    }
}
