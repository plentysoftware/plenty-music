package org.plentysoftware.music.player

import android.app.PendingIntent
import android.content.Intent
import android.os.Bundle
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaLibraryService.LibraryParams
import androidx.media3.session.MediaLibraryService.MediaLibrarySession
import androidx.media3.session.MediaSession
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.ListeningExecutorService
import com.google.common.util.concurrent.MoreExecutors
import org.plentysoftware.music.MainActivity
import java.util.concurrent.Executors

/**
 * Keeps the music going with the screen off: the notification, lock screen, headphone buttons and Bluetooth.
 * It's also the library Android Auto (and other trusted car and system screens) browse: see [AutoLibrary].
 */
@UnstableApi
class PlaybackService : MediaLibraryService() {
    private var session: MediaLibrarySession? = null
    private val io: ListeningExecutorService = MoreExecutors.listeningDecorator(Executors.newFixedThreadPool(2))

    override fun onCreate() {
        super.onCreate()
        MusicPlayer.init(this)
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java).putExtra(MainActivity.OPEN_PLAYER, true),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        session = MediaLibrarySession.Builder(this, MusicPlayer.exo, Callback()).setSessionActivity(open).build()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaLibrarySession? = session

    override fun onTaskRemoved(rootIntent: Intent?) {
        // swiping the app away while nothing plays stops everything; while music plays it keeps going
        val p = session?.player
        if (p == null || !p.playWhenReady || p.mediaItemCount == 0) {
            MusicPlayer.stopAndReport()
            stopSelf()
        }
    }

    override fun onDestroy() {
        session?.release()
        session = null
        io.shutdown()
        super.onDestroy()
    }

    private inner class Callback : MediaLibrarySession.Callback {
        private val lib get() = AutoLibrary(this@PlaybackService)

        /**
         * Anyone can control playback (that's how Bluetooth and the notification work), but only Plenty Music,
         * Android Auto, the system and other trusted controllers can browse the library.
         */
        override fun onConnect(session: MediaSession, controller: MediaSession.ControllerInfo): MediaSession.ConnectionResult {
            val trusted = controller.packageName == packageName || controller.isTrusted ||
                session.isAutoCompanionController(controller) || session.isAutomotiveController(controller) ||
                session.isMediaNotificationController(controller) || controller.packageName in AutoLibrary.TRUSTED
            val commands = if (trusted) MediaSession.ConnectionResult.DEFAULT_SESSION_AND_LIBRARY_COMMANDS else MediaSession.ConnectionResult.DEFAULT_SESSION_COMMANDS
            return MediaSession.ConnectionResult.AcceptedResultBuilder(session).setAvailableSessionCommands(commands).build()
        }

        override fun onGetLibraryRoot(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, params: LibraryParams?): ListenableFuture<LibraryResult<MediaItem>> =
            Futures.immediateFuture(LibraryResult.ofItem(AutoLibrary.root(), AutoLibrary.rootParams()))

        override fun onGetChildren(
            session: MediaLibrarySession, browser: MediaSession.ControllerInfo, parentId: String, page: Int, pageSize: Int, params: LibraryParams?,
        ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = io.submit<LibraryResult<ImmutableList<MediaItem>>> {
            val all = runCatching { lib.children(parentId) }.getOrDefault(emptyList())
            val from = (page * pageSize).coerceAtMost(all.size)
            LibraryResult.ofItemList(ImmutableList.copyOf(all.subList(from, (from + pageSize).coerceAtMost(all.size))), params)
        }

        override fun onGetItem(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, mediaId: String): ListenableFuture<LibraryResult<MediaItem>> =
            io.submit<LibraryResult<MediaItem>> {
                lib.item(mediaId)?.let { LibraryResult.ofItem(it, null) } ?: LibraryResult.ofError(LibraryResult.RESULT_ERROR_BAD_VALUE)
            }

        override fun onSearch(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, query: String, params: LibraryParams?): ListenableFuture<LibraryResult<Void>> {
            io.execute { session.notifySearchResultChanged(browser, query, lib.search(query).size, params) }
            return Futures.immediateFuture(LibraryResult.ofVoid())
        }

        override fun onGetSearchResult(
            session: MediaLibrarySession, browser: MediaSession.ControllerInfo, query: String, page: Int, pageSize: Int, params: LibraryParams?,
        ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = io.submit<LibraryResult<ImmutableList<MediaItem>>> {
            val all = lib.search(query)
            val from = (page * pageSize).coerceAtMost(all.size)
            LibraryResult.ofItemList(ImmutableList.copyOf(all.subList(from, (from + pageSize).coerceAtMost(all.size))), params)
        }

        /** Something was picked in the car: play it with the rest of its album, playlist or list around it. */
        override fun onSetMediaItems(
            mediaSession: MediaSession, controller: MediaSession.ControllerInfo, mediaItems: MutableList<MediaItem>, startIndex: Int, startPositionMs: Long,
        ): ListenableFuture<MediaSession.MediaItemsWithStartPosition> = io.submit<MediaSession.MediaItemsWithStartPosition> {
            val picked = AutoLibrary.Playable.resolve(lib, mediaItems, startIndex)
            // the player's own list of songs follows on the main thread (the queue screen, plays, Jam)
            android.os.Handler(mainLooper).post { MusicPlayer.adopt(picked.tracks, picked.from) }
            MediaSession.MediaItemsWithStartPosition(picked.tracks.map { MusicPlayer.item(it) }, picked.start, if (picked.start == startIndex) startPositionMs else 0)
        }

        override fun onAddMediaItems(mediaSession: MediaSession, controller: MediaSession.ControllerInfo, mediaItems: MutableList<MediaItem>): ListenableFuture<MutableList<MediaItem>> =
            io.submit<MutableList<MediaItem>> {
                val tracks = mediaItems.flatMap { lib.tracksFor(it.mediaId) }
                android.os.Handler(mainLooper).post { MusicPlayer.adoptAdded(tracks) }
                tracks.map { MusicPlayer.item(it) }.toMutableList()
            }
    }
}

/** Shown in Android Auto: what Plenty Music's library looks like in the car. */
@UnstableApi
class AutoLibrary(private val context: android.content.Context) {
    val lib = org.plentysoftware.music.Library.get(context)

    companion object {
        const val ROOT = "root"
        /** Google's car apps and Assistant (asking "play … on Plenty Music"). */
        val TRUSTED = setOf("com.google.android.projection.gearhead", "com.google.android.carassistant", "com.google.android.googlequicksearchbox", "com.android.systemui")
        private const val STYLE_BROWSABLE = "android.media.browse.CONTENT_STYLE_BROWSABLE_HINT"
        private const val STYLE_PLAYABLE = "android.media.browse.CONTENT_STYLE_PLAYABLE_HINT"
        private const val STYLE_SUPPORTED = "android.media.browse.CONTENT_STYLE_SUPPORTED"
        private const val LIST = 1
        private const val GRID = 2

        fun root(): MediaItem = folder(ROOT, "Plenty Music")
        fun rootParams() = MediaLibraryService.LibraryParams.Builder().setExtras(Bundle().apply {
            putBoolean(STYLE_SUPPORTED, true); putInt(STYLE_BROWSABLE, GRID); putInt(STYLE_PLAYABLE, LIST)
        }).build()

        fun folder(id: String, title: String, sub: String? = null, art: String? = null, grid: Boolean = false, playable: Boolean = false): MediaItem =
            MediaItem.Builder().setMediaId(id).setMediaMetadata(
                MediaMetadata.Builder().setTitle(title).setSubtitle(sub).setIsBrowsable(true).setIsPlayable(playable)
                    .setArtworkUri(art?.let { android.net.Uri.parse(it) })
                    .setMediaType(MediaMetadata.MEDIA_TYPE_FOLDER_MIXED)
                    .setExtras(Bundle().apply { putInt(STYLE_BROWSABLE, if (grid) GRID else LIST); putInt(STYLE_PLAYABLE, LIST) })
                    .build(),
            ).build()
    }

    private val m get() = lib.merged()
    private fun art(sourceId: String, cover: String?) = lib.source(sourceId)?.coverUrl(cover, 300) ?: cover

    /** A song inside a list: "parent§song key", so picking it plays the whole list from there. */
    private fun song(parent: String, t: org.plentysoftware.music.Track): MediaItem {
        val base = MusicPlayer.item(t)
        return base.buildUpon().setMediaId("$parent§${t.key}").setMediaMetadata(
            base.mediaMetadata.buildUpon().setArtworkUri(art(t.sourceId, t.cover)?.let { android.net.Uri.parse(it) }).setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC).build(),
        ).build()
    }

    fun children(parentId: String): List<MediaItem> = when {
        parentId == ROOT -> listOfNotNull(
            folder("home", "Home"),
            folder("playlists", "Playlists").takeIf { !lib.offline },
            folder("albums", "Albums", grid = true),
            folder("artists", "Artists"),
            folder("downloads", "Downloads"),
        )
        parentId == "home" -> {
            val pins = org.plentysoftware.music.Pins.all(context).filter { org.plentysoftware.music.Pins.usable(context, it) && (!lib.offline || it.kind != "playlist") }
            pins.map { p -> folder("pin:${p.kind}:${p.sourceId}:${p.id}", p.name, "Pinned", art(p.sourceId, p.cover), playable = true) } +
                listOf(folder("liked", "Liked songs", playable = true), folder("recent", "Recently played", playable = true), folder("mix", "Shuffle everything", playable = true))
        }
        parentId == "playlists" -> listOf(folder("liked", "Liked songs", playable = true)) +
            m.playlists.map { folder("pl:${it.key}", it.name, "${it.trackCount} songs", art(it.sourceId, it.cover), playable = true) }
        parentId == "albums" -> m.albums.take(1000).map { folder("al:${it.key}", it.title, it.artist, art(it.sourceId, it.cover), playable = true) }
        parentId == "artists" -> m.artists.take(1000).map { folder("ar:${it.key}", it.name, null, art(it.sourceId, it.image), grid = true) }
        parentId.startsWith("ar:") -> {
            val key = parentId.removePrefix("ar:")
            val ar = m.artists.firstOrNull { it.key == key } ?: return emptyList()
            val albums = runCatching { if (lib.offline) error("offline") else lib.source(ar.sourceId)?.artistAlbums(ar) }.getOrNull()
                ?: m.albums.filter { org.plentysoftware.music.Match.mainArtist(it.artist) == org.plentysoftware.music.Match.mainArtist(ar.name) }
            albums.map { folder("al:${it.key}", it.title, it.year.takeIf { y -> y > 0 }?.toString(), art(it.sourceId, it.cover), playable = true) }
        }
        else -> tracksFor(parentId).map { song(parentId, it) }
    }

    /** The songs behind any id: a list (album, playlist...) or a single song. */
    fun tracksFor(id: String): List<org.plentysoftware.music.Track> {
        if ('§' in id) return listOfNotNull(lib.track(id.substringAfter('§')))
        val list: List<org.plentysoftware.music.Track> = when {
            id == "liked" -> lib.liked().sortedByDescending { it.added }
            id == "recent" -> org.plentysoftware.music.PlayLog.get(context).since(System.currentTimeMillis() - 30L * 86_400_000).asReversed().distinctBy { it.key }.mapNotNull { lib.track(it.key) }.take(100)
            id == "mix" -> m.tracks.shuffled().take(300)
            id == "downloads" -> org.plentysoftware.music.Downloads.get(context).all().mapNotNull { lib.track(it.key) }
            id.startsWith("al:") -> album(id.removePrefix("al:"))
            id.startsWith("pl:") -> playlist(id.removePrefix("pl:"))
            id.startsWith("pin:") -> {
                val (kind, src, pid) = id.removePrefix("pin:").split(':', limit = 3).let { Triple(it[0], it.getOrElse(1) { "" }, it.getOrElse(2) { "" }) }
                when (kind) {
                    "liked" -> lib.liked()
                    "album" -> album("$src|$pid")
                    "playlist" -> playlist("$src|$pid")
                    "artist" -> m.tracks.filter { it.sourceId == src && it.artistId == pid }.shuffled()
                    else -> emptyList()
                }
            }
            else -> listOfNotNull(lib.track(id))
        }
        return if (lib.offline) list.filter { lib.playableOffline(it) } else list
    }

    fun album(key: String): List<org.plentysoftware.music.Track> {
        val (src, id) = key.split('|', limit = 2).let { it[0] to it.getOrElse(1) { "" } }
        val here = lib.snapshotOf(src).tracks.filter { it.albumId == id }
        val tracks = here.ifEmpty {
            if (lib.offline) emptyList() else runCatching { lib.source(src)?.albumTracks(org.plentysoftware.music.Album(src, id, "")) }.getOrNull().orEmpty()
        }
        return tracks.sortedWith(compareBy({ it.disc }, { it.trackNo }, { org.plentysoftware.music.Match.sortKey(it.title) }))
    }

    private fun playlist(key: String): List<org.plentysoftware.music.Track> {
        if (lib.offline) return emptyList()
        val (src, id) = key.split('|', limit = 2).let { it[0] to it.getOrElse(1) { "" } }
        val p = lib.snapshotOf(src).playlists.firstOrNull { it.id == id } ?: org.plentysoftware.music.Playlist(src, id, "")
        return runCatching { lib.source(src)?.playlistTracks(p) }.getOrNull().orEmpty()
    }

    fun item(id: String): MediaItem? = when {
        id == ROOT -> root()
        '§' in id -> lib.track(id.substringAfter('§'))?.let { song(id.substringBefore('§'), it) }
        else -> children(ROOT).firstOrNull { it.mediaId == id } ?: lib.track(id)?.let { song("", it) }
    }

    /** "Play … on Plenty Music": songs, then whole albums and artists. */
    fun search(query: String): List<MediaItem> {
        val r = lib.search(query)
        return r.tracks.take(30).map { song("search:$query", it) } +
            r.albums.take(10).map { folder("al:${it.key}", it.title, it.artist, art(it.sourceId, it.cover), playable = true) } +
            r.artists.take(5).map { folder("ar:${it.key}", it.name, "Artist", art(it.sourceId, it.image)) }
    }

    /** What to play when the car (or a voice request) picks something. */
    class Playable(val tracks: List<org.plentysoftware.music.Track>, val start: Int, val from: String) {
        companion object {
            fun resolve(lib: AutoLibrary, items: List<MediaItem>, startIndex: Int): Playable {
                // one song picked from a list: play that list, starting at the song
                if (items.size == 1) {
                    val id = items[0].mediaId
                    val query = items[0].requestMetadata.searchQuery
                    if (id.isEmpty() && !query.isNullOrBlank()) {
                        val r = lib.lib.search(query)
                        val tracks = r.tracks.ifEmpty { r.albums.firstOrNull()?.let { lib.album(it.key) }.orEmpty() }
                        return Playable(tracks.take(200), 0, "Asked for · $query")
                    }
                    if ('§' in id) {
                        val parent = id.substringBefore('§')
                        val key = id.substringAfter('§')
                        val list = if (parent.startsWith("search:") || parent.isEmpty()) emptyList() else lib.tracksFor(parent)
                        val at = list.indexOfFirst { it.key == key }
                        if (at >= 0) return Playable(list, at, fromLabel(parent))
                        return Playable(listOfNotNull(lib.lib.track(key)), 0, "Android Auto")
                    }
                    return Playable(lib.tracksFor(id), 0, fromLabel(id))
                }
                val tracks = items.flatMap { lib.tracksFor(it.mediaId) }
                return Playable(tracks, startIndex.coerceIn(0, (tracks.size - 1).coerceAtLeast(0)), "Android Auto")
            }

            private fun fromLabel(id: String) = when {
                id == "liked" -> "Liked songs"
                id == "recent" -> "Recently played"
                id == "mix" -> "Everything"
                id == "downloads" -> "Downloads"
                id.startsWith("al:") -> "Album"
                id.startsWith("pl:") -> "Playlist"
                else -> "Android Auto"
            }
        }
    }
}
