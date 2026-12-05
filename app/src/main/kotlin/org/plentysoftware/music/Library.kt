package org.plentysoftware.music

import android.content.Context
import org.plentysoftware.music.sources.Source
import kotlinx.serialization.builtins.ListSerializer
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors

/**
 * Every source's library, kept on the phone and merged into one. The phone's copy is what the screens show (fast,
 * and still there with no connection); it's refreshed from each source in the background.
 */
class Library private constructor(private val context: Context) {
    private val dir = File(context.filesDir, "library").apply { mkdirs() }
    private val accountsFile = File(context.filesDir, "accounts.json")
    private val snapshots = ConcurrentHashMap<String, LibrarySnapshot>()
    private val listeners = CopyOnWriteArrayList<() -> Unit>()
    private val worker = Executors.newFixedThreadPool(2)
    private val refreshing = ConcurrentHashMap<String, String>()
    @Volatile private var mergedCache: Merged? = null

    @Volatile
    var accounts: List<Account> = load()
        private set

    /** What each source is doing right now ("Songs (1200)"), for the Music sources page. */
    fun status(id: String): String? = refreshing[id]
    val isRefreshing get() = refreshing.isNotEmpty()

    fun onChange(l: () -> Unit) { listeners += l }
    fun removeListener(l: () -> Unit) { listeners -= l }
    private fun changed() {
        mergedCache = null
        listeners.forEach { runCatching { it() } }
    }

    private fun load(): List<Account> = try {
        val stored = Http.json.decodeFromString(ListSerializer(Account.serializer()), accountsFile.readText())
        val list = stored.map { Secrets.open(it) }
        // sign-ins saved before they were locked: lock them now
        if (stored.any { (it.token.isNotEmpty() && !Secrets.isLocked(it.token)) || (it.password.isNotEmpty() && !Secrets.isLocked(it.password)) }) write(list)
        list
    } catch (_: Exception) {
        emptyList()
    }

    private fun save() = write(accounts)

    @Synchronized
    private fun write(list: List<Account>) {
        val tmp = File(accountsFile.path + ".tmp")
        tmp.writeText(Http.json.encodeToString(ListSerializer(Account.serializer()), list.map { Secrets.lock(it) }))
        tmp.renameTo(accountsFile)
    }

    fun account(id: String) = accounts.firstOrNull { it.id == id }
    fun source(id: String): Source? = account(id)?.let { Source.open(context, it) }
    fun source(track: Track) = source(track.sourceId)

    fun addOrUpdate(a: Account) {
        accounts = accounts.filter { it.id != a.id } + a
        save()
        changed()
    }

    fun remove(id: String) {
        accounts = accounts.filter { it.id != id }
        snapshots.remove(id)
        byId.remove(id)
        File(dir, "$id.json").delete()
        save()
        Downloads.get(context).forgetSource(id)
        changed()
    }

    /** Moves a source up the list: the first source wins when the same song is in two. */
    fun move(id: String, up: Boolean) {
        val list = accounts.toMutableList()
        val i = list.indexOfFirst { it.id == id }
        val j = if (up) i - 1 else i + 1
        if (i < 0 || j !in list.indices) return
        list[i] = list[j].also { list[j] = list[i] }
        accounts = list
        save()
        changed()
    }

    fun ensureLocal() {
        if (accounts.none { it.kind == "local" }) addOrUpdate(Account("local", "local", "On this phone"))
    }

    fun snapshotOf(id: String): LibrarySnapshot {
        snapshots[id]?.let { return it }
        val f = File(dir, "$id.json")
        val s: LibrarySnapshot = try {
            Http.json.decodeFromString(LibrarySnapshot.serializer(), f.readText())
        } catch (_: Exception) {
            LibrarySnapshot(id)
        }
        snapshots[id] = s
        return s
    }

    private fun enabled() = accounts.filter { it.enabled }

    /** Refreshes one source (or every source) in the background. */
    fun refresh(id: String? = null, done: ((String?) -> Unit)? = null) {
        val list = if (id == null) enabled() else accounts.filter { it.id == id }
        if (list.isEmpty()) { done?.invoke(null); return }
        var problems = mutableListOf<String>()
        val left = java.util.concurrent.atomic.AtomicInteger(list.size)
        for (a in list) {
            if (refreshing.containsKey(a.id)) { if (left.decrementAndGet() == 0) done?.invoke(null); continue }
            refreshing[a.id] = "Starting"
            changed()
            worker.execute {
                try {
                    val snap = Source.open(context, a).snapshot { refreshing[a.id] = it; listeners.forEach { l -> runCatching { l() } } }
                    val f = File(dir, "${a.id}.json")
                    val tmp = File(dir, "${a.id}.json.tmp")
                    tmp.writeText(Http.json.encodeToString(LibrarySnapshot.serializer(), snap))
                    tmp.renameTo(f)
                    snapshots[a.id] = snap
                    MusicPrefs(context).setLastRefresh(a.id, System.currentTimeMillis())
                    MusicPrefs(context).setProblem(a.id, null)
                } catch (e: Exception) {
                    val msg = friendly(e)
                    MusicPrefs(context).setProblem(a.id, msg)
                    synchronized(problems) { problems += "${a.name}: $msg" }
                } finally {
                    refreshing.remove(a.id)
                    changed()
                    if (left.decrementAndGet() == 0) done?.invoke(problems.firstOrNull())
                }
            }
        }
    }

    /** Refreshes anything not refreshed for a while (opening the app does this). */
    fun refreshIfOld(maxAgeMs: Long = 6 * 3600_000L) {
        val prefs = MusicPrefs(context)
        if (prefs.offline) return
        enabled().filter { System.currentTimeMillis() - prefs.lastRefresh(it.id) > maxAgeMs || snapshotOf(it.id).at == 0L }
            .forEach { refresh(it.id) }
    }

    // --- one library from every source ---

    class Merged(
        val tracks: List<Track>,
        val albums: List<Album>,
        val artists: List<Artist>,
        val playlists: List<Playlist>,
    )

    /** Offline mode is on: only downloaded songs and songs on this phone are shown and played. */
    val offline get() = MusicPrefs(context).offline

    /** Can play with no connection: on this phone, or downloaded. */
    fun playableOffline(t: Track) = t.sourceId == "local" || Downloads.get(context).isDownloaded(t.key)

    fun setOffline(on: Boolean) {
        MusicPrefs(context).offline = on
        changed()
    }

    /** Everything from the chosen sources ([only] = one source id, or null for all). In offline mode, only what plays offline. */
    fun merged(only: String? = null): Merged {
        if (offline) return offlineOnly(mergedAll(only))
        return mergedAll(only)
    }

    private fun offlineOnly(m: Merged): Merged {
        val tracks = m.tracks.filter { playableOffline(it) }
        val albumKeys = tracks.map { it.sourceId + "|" + it.albumId }.toHashSet()
        val albumNames = tracks.map { Match.key(it.albumArtist.ifEmpty { it.artist }, it.album) }.toHashSet()
        val artistNames = tracks.flatMap { listOf(Match.norm(it.artist), Match.norm(it.albumArtist), Match.mainArtist(it.artist)) }.toHashSet()
        return Merged(
            tracks,
            m.albums.filter { it.key in albumKeys || Match.key(it.artist, it.title) in albumNames },
            m.artists.filter { Match.norm(it.name) in artistNames },
            // playlists live on the servers
            emptyList(),
        )
    }

    private fun mergedAll(only: String? = null): Merged {
        if (only == null) mergedCache?.let { return it }
        val list = enabled().filter { only == null || it.id == only }
        val snaps = list.map { snapshotOf(it.id) }
        val merge = only == null && MusicPrefs(context).mergeDuplicates
        val tracks = if (merge) dedupeTracks(snaps.flatMap { it.tracks }) else snaps.flatMap { it.tracks }
        val albums = if (merge) dedupeBy(snaps.flatMap { it.albums }) { Match.key(it.artist, it.title) } else snaps.flatMap { it.albums }
        val artists = if (merge) dedupeBy(snaps.flatMap { it.artists }) { Match.norm(it.name) } else snaps.flatMap { it.artists }
        val m = Merged(tracks, albums.sortedBy { Match.sortKey(it.title) }, artists.sortedBy { Match.sortKey(it.name) }, snaps.flatMap { it.playlists }.sortedBy { it.name.lowercase() })
        if (only == null) mergedCache = m
        return m
    }

    /** The same song in two sources: the first source in the list wins (that's the "preferred source"). */
    private fun dedupeTracks(all: List<Track>): List<Track> {
        val seen = HashSet<String>()
        return all.filter { seen.add(Match.key(it.artist, it.title) + "|" + Match.norm(it.album) + "|" + (it.durationMs / 5000)) }
    }

    private fun <T> dedupeBy(all: List<T>, key: (T) -> String): List<T> {
        val seen = HashSet<String>()
        return all.filter { seen.add(key(it)) }
    }

    fun liked(only: String? = null) = merged(only).tracks.filter { it.liked }

    /** Each source's songs by id, made once per copy of its library (finding a song is asked for a lot). */
    private val byId = ConcurrentHashMap<String, Pair<LibrarySnapshot, Map<String, Track>>>()

    fun track(key: String): Track? {
        val (src, id) = key.split('|', limit = 2).let { it[0] to it.getOrElse(1) { "" } }
        val snap = snapshotOf(src)
        val cached = byId[src]
        val index = if (cached != null && cached.first === snap) cached.second else snap.tracks.associateBy { it.id }.also { byId[src] = snap to it }
        return index[id]
    }

    /** Quick search of the phone's copy (instant, works offline). */
    fun search(query: String, only: String? = null): SearchResults {
        val q = Match.norm(query)
        if (q.isEmpty()) return SearchResults()
        val words = q.split(' ').filter { it.isNotEmpty() }
        fun hit(vararg fields: String): Boolean {
            val hay = fields.joinToString(" ") { Match.norm(it) }
            return words.all { hay.contains(it) }
        }
        val m = merged(only)
        return SearchResults(
            tracks = m.tracks.filter { hit(it.title, it.artist, it.album) }.sortedByDescending { if (Match.norm(it.title).startsWith(q)) 1 else 0 }.take(100),
            albums = m.albums.filter { hit(it.title, it.artist) }.take(40),
            artists = m.artists.filter { hit(it.name) }.take(40),
            playlists = m.playlists.filter { hit(it.name) }.take(40),
        )
    }

    /** Updates one song everywhere the phone keeps it (after a like, for example). */
    fun updateTrack(t: Track) {
        val s = snapshotOf(t.sourceId)
        snapshots[t.sourceId] = s.copy(tracks = s.tracks.map { if (it.id == t.id) it.copy(liked = t.liked, playCount = t.playCount) else it })
        changed()
        worker.execute { persist(t.sourceId) }
    }

    fun updatePlaylists(sourceId: String, playlists: List<Playlist>) {
        val s = snapshotOf(sourceId)
        snapshots[sourceId] = s.copy(playlists = playlists)
        changed()
        worker.execute { persist(sourceId) }
    }

    private fun persist(id: String) {
        val s = snapshots[id] ?: return
        val tmp = File(dir, "$id.json.tmp")
        tmp.writeText(Http.json.encodeToString(LibrarySnapshot.serializer(), s))
        tmp.renameTo(File(dir, "$id.json"))
    }

    fun run(block: () -> Unit) = worker.execute(block)

    companion object {
        @Volatile private var instance: Library? = null
        fun get(context: Context) = instance ?: synchronized(this) { instance ?: Library(context.applicationContext).also { instance = it } }

        fun friendly(e: Throwable): String = when (e) {
            is Http.HttpException -> e.message ?: "The server said no"
            is java.net.UnknownHostException -> "Can't find the server: check the address"
            is java.net.ConnectException, is java.net.SocketTimeoutException -> "Can't reach the server right now"
            is javax.net.ssl.SSLException -> "The server's secure connection couldn't be checked"
            is UnsupportedOperationException -> "This source can't do that"
            is SecurityException -> "Plenty Music isn't allowed to see the music on this phone. Allow Music and audio for it in Android's settings."
            is java.io.FileNotFoundException -> "That file isn't there any more"
            else -> e.message?.take(160) ?: "Something went wrong"
        }
    }
}
