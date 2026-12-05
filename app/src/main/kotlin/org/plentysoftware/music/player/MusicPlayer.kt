package org.plentysoftware.music.player

import android.content.Context
import android.content.Intent
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import org.plentysoftware.music.Downloads
import org.plentysoftware.music.Http
import org.plentysoftware.music.Library
import org.plentysoftware.music.MusicPrefs
import org.plentysoftware.music.PlayLog
import org.plentysoftware.music.Track
import java.util.concurrent.CopyOnWriteArrayList

/**
 * The one player, shared by every screen, the notification and the lock screen. It plays a queue of [Track]s from
 * any source (downloaded copies first), runs the equaliser and volume levelling, reports plays to the source, and
 * keeps the sleep timer.
 */
@UnstableApi
object MusicPlayer {
    private lateinit var app: Context
    lateinit var exo: ExoPlayer
        private set
    val eq = EqProcessor()
    private val main = Handler(Looper.getMainLooper())
    private val listeners = CopyOnWriteArrayList<() -> Unit>()
    var started = false
        private set

    /** The queue, in play order as the person set it (shuffle is ExoPlayer's, on top). */
    var queue: List<Track> = emptyList()
        private set
    /** Where the queue came from ("Album · Low Tide Lights"), for the top of Now playing. */
    var queueFrom: String = ""
        private set
    /** Plays are reported under this label locally (for your listening story). */
    var current: Track? = null
        private set

    var output: String = "This phone"
        private set

    var sleepAt: Long = 0
        private set
    var sleepEndOfSong = false
        private set

    fun onChange(l: () -> Unit) { listeners += l }
    fun removeListener(l: () -> Unit) { listeners -= l }
    private fun changed() { main.post { listeners.forEach { runCatching { it() } } } }

    fun init(context: Context) {
        if (started) return
        started = true
        app = context.applicationContext
        // FFmpeg's decoders step in for anything the phone's own can't play (ALAC on older phones, AC-3, DTS, TrueHD)
        val renderers = object : DefaultRenderersFactory(app) {
            init { setExtensionRendererMode(EXTENSION_RENDERER_MODE_ON) }

            override fun buildAudioSink(context: Context, enableFloatOutput: Boolean, enableAudioTrackPlaybackParams: Boolean): AudioSink =
                DefaultAudioSink.Builder(context)
                    .setEnableFloatOutput(false)
                    .setEnableAudioTrackPlaybackParams(enableAudioTrackPlaybackParams)
                    .setAudioProcessors(arrayOf(eq))
                    .build()
        }
        exo = ExoPlayer.Builder(app, renderers)
            .setMediaSourceFactory(DefaultMediaSourceFactory(MusicDataSourceFactory(app)))
            .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        exo.addListener(object : Player.Listener {
            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                val before = current
                if (before != null) {
                    report(before, finished = reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO)
                    org.plentysoftware.music.Jam.played(before)
                }
                current = trackFor(mediaItem)
                current?.let { t ->
                    playStartedAt = System.currentTimeMillis()
                    applyLevelling(t)
                    if (!restoring && MusicPrefs(app).reportPlays) Library.get(app).run { Library.get(app).source(t)?.reportStart(t) }
                }
                saveState()
                if (sleepEndOfSong && reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO) {
                    exo.pause()
                    cancelSleep()
                }
                changed()
            }

            override fun onIsPlayingChanged(isPlaying: Boolean) {
                if (isPlaying) scheduleProgress() else saveState()
                changed()
            }

            override fun onPlaybackStateChanged(playbackState: Int) { changed() }
            override fun onShuffleModeEnabledChanged(shuffleModeEnabled: Boolean) { changed() }
            override fun onRepeatModeChanged(repeatMode: Int) { changed() }

            override fun onPlayerError(error: PlaybackException) {
                lastError = when (error.errorCode) {
                    PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_FAILED, PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_TIMEOUT -> "Can't reach the server for this song"
                    PlaybackException.ERROR_CODE_IO_BAD_HTTP_STATUS -> "The server wouldn't send this song"
                    PlaybackException.ERROR_CODE_DECODING_FORMAT_UNSUPPORTED, PlaybackException.ERROR_CODE_DECODER_INIT_FAILED -> "This phone can't play this kind of file. Try a lower streaming quality so the server converts it."
                    else -> "This song couldn't be played"
                }
                // skip to the next song rather than stopping the music
                if (exo.hasNextMediaItem()) {
                    exo.seekToNextMediaItem()
                    exo.prepare()
                    exo.play()
                }
                changed()
            }
        })
        watchOutputs()
        applyEq()
        restoreState()
        // the home screen widget follows the song and play/pause
        onChange { org.plentysoftware.music.NowPlayingWidget.refresh(app) }
    }

    // --- the queue, kept so it's still there after Android closes the app in the background ---

    @kotlinx.serialization.Serializable
    private data class Saved(val keys: List<String>, val index: Int, val positionMs: Long, val from: String = "")

    private var restoring = false
    private fun stateFile() = java.io.File(app.filesDir, "queue.json")

    private fun saveState() {
        if (!started) return
        val keys = (0 until exo.mediaItemCount).map { exo.getMediaItemAt(it).mediaId }
        val saved = Saved(keys.take(2000), exo.currentMediaItemIndex, exo.currentPosition.coerceAtLeast(0), queueFrom)
        // Carry on elsewhere (Plenty Connect): not while putting the old queue back
        if (!restoring && keys.isNotEmpty()) {
            if (exo.isPlaying) org.plentysoftware.music.CarryOn.report(app, keys, saved.index, saved.positionMs, queueFrom)
            else org.plentysoftware.music.CarryOn.flush(app, keys, saved.index, saved.positionMs, queueFrom)
        }
        Library.get(app).run {
            runCatching {
                val f = stateFile()
                val tmp = java.io.File(f.path + ".tmp")
                tmp.writeText(Http.json.encodeToString(Saved.serializer(), saved))
                tmp.renameTo(f)
            }
        }
    }

    /** Puts the last queue back, paused where it was (nothing plays until the person presses play). */
    private fun restoreState() {
        val saved = runCatching { Http.json.decodeFromString(Saved.serializer(), stateFile().readText()) }.getOrNull() ?: return
        val lib = Library.get(app)
        val pairs = saved.keys.mapIndexedNotNull { i, k -> lib.track(k)?.let { i to it } }
        if (pairs.isEmpty()) return
        val at = pairs.indexOfFirst { it.first == saved.index }.let { if (it < 0) 0 else it }
        restoring = true
        try {
            queue = pairs.map { it.second }
            queueFrom = saved.from
            exo.setMediaItems(queue.map { item(it) }, at, if (pairs[at].first == saved.index) saved.positionMs else 0)
            current = queue.getOrNull(at)
        } finally {
            // the player tells its listeners about the new queue just after: still quiet then
            main.post { restoring = false }
        }
    }

    var lastError: String? = null
    private var playStartedAt = 0L

    private fun trackFor(item: MediaItem?): Track? {
        val key = item?.mediaId ?: return null
        return queue.firstOrNull { it.key == key } ?: Library.get(app).track(key)
    }

    /** Plays [tracks] starting at [start]. */
    fun play(context: Context, tracks: List<Track>, start: Int = 0, from: String = "", shuffle: Boolean = false) {
        if (tracks.isEmpty()) return
        init(context)
        startService(context)
        queue = tracks
        queueFrom = from
        exo.shuffleModeEnabled = shuffle
        exo.setMediaItems(tracks.map { item(it) }, if (shuffle && start == 0) (tracks.indices.random()) else start.coerceIn(0, tracks.size - 1), 0)
        exo.prepare()
        exo.play()
        changed()
    }

    /** Android Auto (or another controller) set the songs straight on the player: keep the queue in step. */
    fun adopt(tracks: List<Track>, from: String) {
        queue = tracks
        queueFrom = from
        changed()
    }

    fun adoptAdded(tracks: List<Track>) {
        queue = queue + tracks
        changed()
    }

    fun playNext(context: Context, tracks: List<Track>) {
        if (queue.isEmpty()) return play(context, tracks)
        val at = (exo.currentMediaItemIndex + 1).coerceAtMost(exo.mediaItemCount)
        exo.addMediaItems(at, tracks.map { item(it) })
        queue = queue.toMutableList().apply { addAll(at.coerceAtMost(size), tracks) }
        changed()
    }

    fun addToQueue(context: Context, tracks: List<Track>) {
        if (queue.isEmpty()) return play(context, tracks)
        exo.addMediaItems(tracks.map { item(it) })
        queue = queue + tracks
        changed()
    }

    fun removeAt(index: Int) {
        if (index !in 0 until exo.mediaItemCount) return
        val key = exo.getMediaItemAt(index).mediaId
        exo.removeMediaItem(index)
        queue = queue.filterIndexed { i, t -> !(t.key == key && i == index) }
        changed()
    }

    fun move(from: Int, to: Int) {
        if (!started || from !in 0 until exo.mediaItemCount || to !in 0 until exo.mediaItemCount) return
        exo.moveMediaItem(from, to)
        // keep the queue in the same order as the player
        queue = (0 until exo.mediaItemCount).mapNotNull { i -> trackFor(exo.getMediaItemAt(i)) }
        changed()
    }

    /** What's coming, in the order it will actually play (shuffle included). */
    fun upNext(): List<Pair<Int, Track>> {
        val out = mutableListOf<Pair<Int, Track>>()
        if (!started) return out
        val tl = exo.currentTimeline
        if (tl.isEmpty) return out
        var i = exo.currentMediaItemIndex
        var guard = 0
        while (guard++ < 500) {
            i = tl.getNextWindowIndex(i, Player.REPEAT_MODE_OFF, exo.shuffleModeEnabled)
            if (i == C.INDEX_UNSET) break
            trackFor(exo.getMediaItemAt(i))?.let { out += i to it }
        }
        return out
    }

    private fun startService(context: Context) {
        try {
            context.startService(Intent(context, PlaybackService::class.java))
        } catch (_: Exception) {
        }
    }

    /** The best way to play a song right now: the downloaded copy, else a stream at the right quality. */
    fun item(t: Track): MediaItem {
        val downloaded = Downloads.get(app).file(t)
        val prefs = MusicPrefs(app)
        val uri: String = if (downloaded != null) Uri.fromFile(downloaded).toString() else {
            val src = Library.get(app).source(t)
            val q = if (onMobileData()) prefs.mobileQuality else prefs.wifiQuality
            val info = src?.stream(t, q.toIntOrNull())
            info?.let { StreamHeaders.put(it.url, it.headers) }
            info?.url ?: t.location
        }
        val art = Library.get(app).source(t)?.coverUrl(t.cover, 600) ?: t.cover
        val meta = MediaMetadata.Builder()
            .setTitle(t.title).setArtist(t.artist).setAlbumTitle(t.album).setAlbumArtist(t.albumArtist)
            .setArtworkUri(art?.let { Uri.parse(it) })
            .setTrackNumber(t.trackNo.takeIf { it > 0 })
            .setIsPlayable(true).setIsBrowsable(false)
            .build()
        return MediaItem.Builder().setMediaId(t.key).setUri(uri).setMediaMetadata(meta).build()
    }

    fun onMobileData(): Boolean {
        val cm = app.getSystemService(ConnectivityManager::class.java) ?: return false
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) && !caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
    }

    // --- volume levelling ---

    private fun applyLevelling(t: Track) {
        val mode = MusicPrefs(app).levelling
        val db = when (mode) {
            "off" -> 0f
            "album" -> t.albumGainDb ?: t.gainDb ?: 0f
            else -> t.gainDb ?: t.albumGainDb ?: 0f
        }
        eq.setPreGain(db)
    }

    // --- the equaliser, one setting per output ---

    fun applyEq() {
        val prefs = MusicPrefs(app)
        val preset = prefs.eqPreset(output)
        val gains = if (preset == "Custom") prefs.eqCustom(output) else (Eq.PRESETS[preset] ?: FloatArray(10))
        eq.set(prefs.eqOn, gains)
    }

    private fun watchOutputs() {
        val am = app.getSystemService(AudioManager::class.java) ?: return
        val update = {
            val outs = am.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
            val pick = outs.firstOrNull { it.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP }
                ?: outs.firstOrNull { it.type == AudioDeviceInfo.TYPE_WIRED_HEADPHONES || it.type == AudioDeviceInfo.TYPE_WIRED_HEADSET || it.type == AudioDeviceInfo.TYPE_USB_HEADSET }
                ?: outs.firstOrNull { it.type == AudioDeviceInfo.TYPE_USB_DEVICE }
            val name = when (pick?.type) {
                null -> "This phone"
                AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> pick.productName?.toString()?.takeIf { it.isNotBlank() } ?: "Bluetooth"
                AudioDeviceInfo.TYPE_USB_DEVICE -> "USB audio"
                else -> "Headphones"
            }
            if (name != output) {
                output = name
                val prefs = MusicPrefs(app)
                prefs.knownOutputs = prefs.knownOutputs + name
                applyEq()
                org.plentysoftware.music.CarMode.outputChanged(app, pick)
                changed()
            }
        }
        am.registerAudioDeviceCallback(object : AudioDeviceCallback() {
            override fun onAudioDevicesAdded(addedDevices: Array<out AudioDeviceInfo>) = update()
            override fun onAudioDevicesRemoved(removedDevices: Array<out AudioDeviceInfo>) = update()
        }, main)
        update()
    }

    // --- sleep timer ---

    private val sleepRunnable = Runnable {
        fadeOutAndPause()
    }

    fun sleepIn(minutes: Int) {
        cancelSleep()
        sleepAt = System.currentTimeMillis() + minutes * 60_000L
        main.postDelayed(sleepRunnable, minutes * 60_000L)
        changed()
    }

    fun sleepAtEndOfSong() {
        cancelSleep()
        sleepEndOfSong = true
        exo.pauseAtEndOfMediaItems = !exo.hasNextMediaItem()
        changed()
    }

    fun cancelSleep() {
        main.removeCallbacks(sleepRunnable)
        sleepAt = 0
        sleepEndOfSong = false
        if (started) exo.pauseAtEndOfMediaItems = false
        changed()
    }

    /** Fades out over 10 seconds, pauses, then puts the volume back for next time. */
    private fun fadeOutAndPause() {
        val steps = 20
        for (i in 1..steps) {
            main.postDelayed({
                exo.volume = 1f - i / steps.toFloat()
                if (i == steps) {
                    exo.pause()
                    exo.volume = 1f
                    sleepAt = 0
                    changed()
                }
            }, i * 500L)
        }
    }

    // --- reporting plays ---

    private val progressRunnable = object : Runnable {
        override fun run() {
            val t = current ?: return
            if (!exo.isPlaying) return
            if (MusicPrefs(app).reportPlays) {
                val pos = exo.currentPosition
                Library.get(app).run { Library.get(app).source(t)?.reportProgress(t, pos, false) }
            }
            main.postDelayed(this, 30_000)
        }
    }

    private fun scheduleProgress() {
        main.removeCallbacks(progressRunnable)
        main.postDelayed(progressRunnable, 30_000)
    }

    private fun report(t: Track, finished: Boolean) {
        if (restoring) return
        val heard = if (finished) t.durationMs else exo.currentPosition.coerceAtLeast(0)
        val listened = System.currentTimeMillis() - playStartedAt
        PlayLog.get(app).add(t, minOf(listened, if (t.durationMs > 0) t.durationMs else listened))
        if (MusicPrefs(app).reportPlays) Library.get(app).run { Library.get(app).source(t)?.reportStop(t, heard, finished) }
    }

    fun stopAndReport() {
        current?.let { report(it, false) }
    }

    // --- simple controls for the screens ---

    val isPlaying get() = started && exo.isPlaying
    fun toggle() { if (!started) return; if (exo.isPlaying) exo.pause() else { if (exo.playbackState == Player.STATE_IDLE) exo.prepare(); exo.play() } }
    fun next() { if (started && exo.hasNextMediaItem()) exo.seekToNextMediaItem() }
    fun previous() { if (started) exo.seekToPrevious() }
    fun seekTo(ms: Long) { if (started) exo.seekTo(ms) }
    fun position() = if (started) exo.currentPosition else 0L
    fun duration() = if (started) exo.duration.takeIf { it != C.TIME_UNSET } ?: (current?.durationMs ?: 0L) else 0L
    fun setShuffle(on: Boolean) { if (started) exo.shuffleModeEnabled = on }
    fun cycleRepeat() {
        if (!started) return
        exo.repeatMode = when (exo.repeatMode) { Player.REPEAT_MODE_OFF -> Player.REPEAT_MODE_ALL; Player.REPEAT_MODE_ALL -> Player.REPEAT_MODE_ONE; else -> Player.REPEAT_MODE_OFF }
    }

    /** The playing song was liked or unliked: keep the queue's copy up to date. */
    fun updateTrack(t: Track) {
        queue = queue.map { if (it.key == t.key) t else it }
        if (current?.key == t.key) current = t
        changed()
    }
}
