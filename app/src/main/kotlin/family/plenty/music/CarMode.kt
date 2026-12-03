package family.plenty.music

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
import family.plenty.music.player.MusicPlayer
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
        val yellow = family.plenty.theme.PlentyTheme.accentColor(this)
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
                row.addView(text(label, 1.15f, family.plenty.theme.PlentyTheme.onColor(if (colour == 0x1AFFFFFF) dark else colour), bold = true, lines = 2).apply {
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
        val lib = Library.get(this)
        val what = intent.getStringExtra("play") ?: "liked"
        val tracks: List<Track> = when {
            what.startsWith("playlist:") -> {
                val key = what.removePrefix("playlist:")
                val p = lib.merged().playlists.firstOrNull { it.key == key }
                val downloaded = Downloads.get(this)
                // the playlist's songs: from the server if it can be reached, else the ones downloaded
                p?.let { runCatching { java.util.concurrent.Executors.newSingleThreadExecutor().submit<List<Track>> { lib.source(it.sourceId)?.playlistTracks(it) }.get(8, java.util.concurrent.TimeUnit.SECONDS) }.getOrNull() }
                    ?: lib.merged().tracks.filter { downloaded.isDownloaded(it.key) }
            }
            what == "mix" -> lib.merged().tracks.filter { it.liked || it.playCount > 2 }
            else -> lib.liked()
        }
        if (tracks.isNotEmpty()) {
            MusicPlayer.init(this)
            val fade = intent.getIntExtra("fade_seconds", 30)
            MusicPlayer.exo.volume = if (fade > 0) 0.05f else 1f
            MusicPlayer.play(this, tracks.shuffled(), 0, "Wake-up music")
            if (fade > 0) {
                val h = android.os.Handler(mainLooper)
                for (i in 1..20) h.postDelayed({ MusicPlayer.exo.volume = (i / 20f).coerceAtLeast(0.05f) }, fade * 1000L * i / 20)
            }
        }
        setResult(if (tracks.isNotEmpty()) RESULT_OK else RESULT_CANCELED)
        finish()
    }
}
