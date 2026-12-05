package org.plentysoftware.music

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import android.widget.RemoteViews
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.music.player.PlaybackService
import org.plentysoftware.theme.PlentyTheme
import java.util.concurrent.Executors

/** The Now playing widget: cover, song, artist, and previous / play-pause / next. Follows the app's colours. */
@UnstableApi
class NowPlayingWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = refresh(context)

    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            PLAY, NEXT, PREVIOUS -> {
                MusicPlayer.init(context)
                runCatching { context.startService(Intent(context, PlaybackService::class.java)) }
                when (intent.action) {
                    PLAY -> MusicPlayer.toggle()
                    NEXT -> MusicPlayer.next()
                    PREVIOUS -> MusicPlayer.previous()
                }
                refresh(context)
            }
            else -> super.onReceive(context, intent)
        }
    }

    companion object {
        private const val PLAY = "org.plentysoftware.music.widget.PLAY"
        private const val NEXT = "org.plentysoftware.music.widget.NEXT"
        private const val PREVIOUS = "org.plentysoftware.music.widget.PREVIOUS"
        private val io = Executors.newSingleThreadExecutor()
        private val main = Handler(Looper.getMainLooper())
        @Volatile private var coverFor: String? = null
        @Volatile private var cover: Bitmap? = null
        private var queued = false

        private fun action(c: Context, a: String, code: Int) = PendingIntent.getBroadcast(
            c, code, Intent(c, NowPlayingWidget::class.java).setAction(a), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        /** Redraws every Now playing widget (called when the song or play/pause changes); at most a few times a second. */
        fun refresh(context: Context) {
            val c = context.applicationContext
            if (queued) return
            queued = true
            main.postDelayed({ queued = false; draw(c) }, 250)
        }

        private fun draw(c: Context) {
            val manager = AppWidgetManager.getInstance(c)
            val ids = runCatching { manager.getAppWidgetIds(ComponentName(c, NowPlayingWidget::class.java)) }.getOrNull() ?: return
            if (ids.isEmpty()) return
            val t = if (MusicPlayer.started) MusicPlayer.current else null
            val playing = MusicPlayer.isPlaying
            val bar = PlentyTheme.shownBarColor(c)
            val on = PlentyTheme.onColor(bar)
            val v = RemoteViews(c.packageName, R.layout.widget_now_playing)
            v.setInt(R.id.w_bg, "setColorFilter", bar)
            v.setTextViewText(R.id.w_title, t?.title ?: "Plenty Music")
            v.setTextViewText(R.id.w_artist, t?.artist?.ifEmpty { null } ?: if (t == null) "Tap play to carry on" else "")
            v.setTextColor(R.id.w_title, on)
            v.setTextColor(R.id.w_artist, PlentyTheme.mix(on, bar, 0.3f))
            listOf(R.id.w_prev, R.id.w_play, R.id.w_next).forEach { v.setInt(it, "setColorFilter", on) }
            v.setImageViewResource(R.id.w_play, if (playing) R.drawable.mu_ic_pause else R.drawable.mu_ic_play)
            v.setContentDescription(R.id.w_play, if (playing) "Pause" else "Play")
            v.setOnClickPendingIntent(R.id.w_play, action(c, PLAY, 1))
            v.setOnClickPendingIntent(R.id.w_next, action(c, NEXT, 2))
            v.setOnClickPendingIntent(R.id.w_prev, action(c, PREVIOUS, 3))
            v.setOnClickPendingIntent(R.id.w_root, PendingIntent.getActivity(
                c, 4, Intent(c, MainActivity::class.java).putExtra(MainActivity.OPEN_PLAYER, t != null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            ))
            val key = t?.key
            if (key != null && key == coverFor && cover != null) v.setImageViewBitmap(R.id.w_cover, cover)
            else { v.setImageViewResource(R.id.w_cover, R.drawable.mu_ic_album); v.setInt(R.id.w_cover, "setColorFilter", on) }
            runCatching { manager.updateAppWidget(ids, v) }
            // the cover is fetched away from the main thread, then the widget is drawn again
            if (t != null && key != coverFor) {
                coverFor = key
                cover = null
                io.execute {
                    cover = loadCover(c, t)
                    if (cover != null) main.post { draw(c) }
                }
            }
        }

        private fun loadCover(c: Context, t: Track): Bitmap? = runCatching {
            val url = Library.get(c).source(t)?.coverUrl(t.cover, 256) ?: t.cover ?: return null
            com.bumptech.glide.Glide.with(c).asBitmap().load(url).centerCrop().submit(256, 256).get(10, java.util.concurrent.TimeUnit.SECONDS)
        }.getOrNull()
    }
}

/** The Listen widget: one tap opens Listen and starts listening. */
@UnstableApi
class ListenWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = refresh(context)

    companion object {
        /** A key only this app knows (kept on the phone), so only its own widget can start the microphone. */
        fun widgetKey(c: Context): String {
            val p = c.applicationContext.getSharedPreferences("music", Context.MODE_PRIVATE)
            return p.getString("listen_widget_key", null) ?: java.util.UUID.randomUUID().toString().also { p.edit().putString("listen_widget_key", it).apply() }
        }

        fun refresh(context: Context) {
            val c = context.applicationContext
            val manager = AppWidgetManager.getInstance(c)
            val ids = runCatching { manager.getAppWidgetIds(ComponentName(c, ListenWidget::class.java)) }.getOrNull() ?: return
            if (ids.isEmpty()) return
            val bar = PlentyTheme.shownBarColor(c)
            val v = RemoteViews(c.packageName, R.layout.widget_listen)
            v.setInt(R.id.w_bg, "setColorFilter", bar)
            v.setInt(R.id.w_icon, "setColorFilter", PlentyTheme.accentColor(c))
            v.setOnClickPendingIntent(R.id.w_root, PendingIntent.getActivity(
                c, 5, Intent(c, ListenActivity::class.java).putExtra(ListenActivity.START, true).putExtra(ListenActivity.KEY, widgetKey(c))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            ))
            runCatching { manager.updateAppWidget(ids, v) }
        }
    }
}

/** Both widgets follow the app's colours and the player. */
@UnstableApi
object Widgets {
    fun refreshAll(c: Context) {
        NowPlayingWidget.refresh(c)
        ListenWidget.refresh(c)
    }
}
