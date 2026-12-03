package org.plentysoftware.music.player

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.Looper
import androidx.media3.common.util.UnstableApi
import org.plentysoftware.music.Http
import org.plentysoftware.music.Library
import org.plentysoftware.music.Track
import org.plentysoftware.music.arr
import org.plentysoftware.music.bool
import org.plentysoftware.music.connect.MusicConnect
import org.plentysoftware.music.obj
import org.plentysoftware.music.str
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.net.DatagramPacket
import java.net.InetAddress
import java.net.MulticastSocket
import java.net.SocketTimeoutException
import java.net.URL
import java.util.UUID
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors

/** A speaker the music can play on instead of the phone. */
data class Speaker(val id: String, val name: String, val kind: String, val detail: String, val url: String = "", val controlUrl: String = "")

/**
 * Playing on other speakers: Music Assistant's (every room, groups in sync, Chromecast, AirPlay and Sonos through it)
 * and DLNA/UPnP speakers and TVs found on the Wi-Fi. The song goes from your server straight to the speaker; this
 * phone is just the remote. Songs that only live on this phone can't be sent (the speaker can't reach them).
 */
@UnstableApi
object Remote {
    private val io = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private val listeners = CopyOnWriteArrayList<() -> Unit>()

    @Volatile var active: Speaker? = null
        private set
    @Volatile var playing = false
        private set
    @Volatile var volume = 50
        private set
    @Volatile var problem: String? = null
    private var queue: List<Track> = emptyList()
    private var index = 0

    fun onChange(l: () -> Unit) { listeners += l }
    fun removeListener(l: () -> Unit) { listeners -= l }
    private fun changed() = main.post { listeners.forEach { runCatching { it() } } }

    // --- finding speakers ---

    fun musicAssistantSpeakers(context: Context): List<Speaker> {
        val (url, token) = MusicConnect.musicAssistant(context) ?: return emptyList()
        val list = ma(url, token, "players/all").arr()
        return list.mapNotNull { it.obj() }.filter { it.bool("available") || !it.containsKey("available") }.map {
            val isGroup = it.str("type") == "group" || it.str("type") == "sync_group"
            Speaker(it.str("player_id"), it.str("display_name").ifEmpty { it.str("name") }, "ma",
                (if (isGroup) "Group · " else "") + "Music Assistant · " + it.str("state").ifEmpty { it.str("playback_state") }.ifEmpty { "idle" }, url, token)
        }
    }

    /** DLNA/UPnP renderers on the Wi-Fi (looked for for a few seconds). */
    fun dlnaSpeakers(context: Context): List<Speaker> {
        val wifi = context.applicationContext.getSystemService(WifiManager::class.java)
        val lock = wifi?.createMulticastLock("plenty-music-dlna")?.apply { setReferenceCounted(false); acquire() }
        val found = LinkedHashMap<String, Speaker>()
        try {
            MulticastSocket().use { s ->
                s.soTimeout = 1200
                val msg = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:schemas-upnp-org:service:AVTransport:1\r\n\r\n".toByteArray()
                val group = InetAddress.getByName("239.255.255.250")
                repeat(2) { s.send(DatagramPacket(msg, msg.size, group, 1900)) }
                val until = System.currentTimeMillis() + 3500
                val buf = ByteArray(4096)
                while (System.currentTimeMillis() < until) {
                    try {
                        val p = DatagramPacket(buf, buf.size)
                        s.receive(p)
                        val text = String(p.data, 0, p.length)
                        val loc = Regex("(?im)^location:\\s*(\\S+)").find(text)?.groupValues?.get(1) ?: continue
                        if (found.values.any { it.url == loc }) continue
                        describe(loc)?.let { found[it.id] = it }
                    } catch (_: SocketTimeoutException) {
                    }
                }
            }
        } catch (_: Exception) {
        } finally {
            lock?.release()
        }
        return found.values.toList()
    }

    private fun describe(location: String): Speaker? = try {
        // only speakers on this network: an answer pointing anywhere else is ignored
        val host = java.net.InetAddress.getByName(URL(location).host)
        if (!(host.isSiteLocalAddress || host.isLinkLocalAddress)) throw java.io.IOException("Not on this network")
        val xml = Http.request("GET", location, timeoutMs = 4000, maxBytes = 512 * 1024).text
        val name = Regex("<friendlyName>([^<]*)</friendlyName>").find(xml)?.groupValues?.get(1) ?: "Speaker"
        val udn = Regex("<UDN>([^<]*)</UDN>").find(xml)?.groupValues?.get(1) ?: location
        val service = Regex("<service>(?:(?!</service>).)*AVTransport(?:(?!</service>).)*</service>", RegexOption.DOT_MATCHES_ALL).find(xml)?.value ?: return null
        val control = Regex("<controlURL>([^<]*)</controlURL>").find(service)?.groupValues?.get(1) ?: return null
        val base = URL(location)
        val controlUrl = URL(base, control).toString()
        Speaker(udn, name, "dlna", "DLNA speaker", location, controlUrl)
    } catch (_: Exception) {
        null
    }

    // --- playing ---

    /** Moves the music to [speaker], from the song playing now. */
    fun start(context: Context, speaker: Speaker) {
        val q = MusicPlayer.queue
        val current = MusicPlayer.current
        if (q.isEmpty() || current == null) { problem = "Play something first, then move it to a speaker"; changed(); return }
        val playable = q.filter { canSend(context, it) }
        if (!canSend(context, current)) {
            problem = "${speaker.name} can't reach this song (it's on this phone, or in a network folder only this phone can open). Songs from Jellyfin, Emby or Navidrome can play there."
            changed()
            return
        }
        val pos = MusicPlayer.position()
        MusicPlayer.exo.pause()
        active = speaker
        queue = playable
        index = playable.indexOfFirst { it.key == current.key }.coerceAtLeast(0)
        problem = null
        changed()
        io.execute {
            try {
                when (speaker.kind) {
                    "ma" -> maPlay(context, speaker, queue.drop(index), pos)
                    "dlna" -> dlnaPlay(context, speaker, queue[index])
                }
                playing = true
            } catch (e: Exception) {
                problem = "${speaker.name}: ${Library.friendly(e)}"
                active = null
            }
            changed()
            if (speaker.kind == "dlna") watchDlna(context)
        }
    }

    /** Back to this phone, carrying on from the same song. */
    fun stop(context: Context) {
        val s = active ?: return
        active = null
        playing = false
        changed()
        io.execute { runCatching { command(s, "stop") } }
        val t = queue.getOrNull(index)
        if (t != null) {
            val i = MusicPlayer.queue.indexOfFirst { it.key == t.key }
            if (i >= 0) { MusicPlayer.exo.seekTo(i, 0); MusicPlayer.exo.play() }
        }
    }

    fun toggle() {
        val s = active ?: return
        playing = !playing
        changed()
        io.execute { runCatching { command(s, if (playing) "play" else "pause") } }
    }

    fun next(context: Context) {
        val s = active ?: return
        if (index >= queue.size - 1) return
        index++
        changed()
        io.execute {
            runCatching { if (s.kind == "ma") command(s, "next") else dlnaPlay(context, s, queue[index]) }
        }
    }

    fun setVolume(v: Int) {
        val s = active ?: return
        volume = v.coerceIn(0, 100)
        io.execute { runCatching { if (s.kind == "ma") ma(s.url, s.controlUrl, "players/cmd/volume_set", mapOf("player_id" to s.id, "volume_level" to volume)) else dlnaVolume(s, volume) } }
    }

    val currentTrack: Track? get() = if (active != null) queue.getOrNull(index) else null

    /** A speaker fetches the song itself: not from this phone, an SMB share, or a WebDAV folder that needs a sign-in. */
    private fun canSend(context: Context, t: Track): Boolean {
        val a = Library.get(context).account(t.sourceId) ?: return false
        return a.kind != "local" && a.kind != "smb" && !(a.kind == "webdav" && a.user.isNotEmpty())
    }

    private fun streamUrl(context: Context, t: Track): String {
        val info = Library.get(context).source(t)?.stream(t, null) ?: throw java.io.IOException("Its source was removed")
        return info.url
    }

    private fun command(s: Speaker, cmd: String) {
        when (s.kind) {
            "ma" -> ma(s.url, s.controlUrl, "players/cmd/$cmd", mapOf("player_id" to s.id))
            "dlna" -> soap(s, if (cmd == "play") "Play" else if (cmd == "pause") "Pause" else "Stop", if (cmd == "play") "<Speed>1</Speed>" else "")
        }
    }

    // Music Assistant's API: one POST per command, with a token made in Music Assistant (Settings › Users).
    private fun ma(url: String, token: String, command: String, args: Map<String, Any?> = emptyMap()): JsonElement {
        val body = buildJsonObject {
            put("command", command)
            put("message_id", UUID.randomUUID().toString())
            put("args", buildJsonObject {
                args.forEach { (k, v) ->
                    when (v) {
                        is Number -> put(k, v)
                        is Boolean -> put(k, v)
                        is List<*> -> put(k, buildJsonArray { v.forEach { add(kotlinx.serialization.json.JsonPrimitive(it.toString())) } })
                        null -> {}
                        else -> put(k, v.toString())
                    }
                }
            })
        }
        val r = Http.postJson(url.trimEnd('/') + "/api", body, mapOf("Authorization" to "Bearer $token")).json()
        return (r as? kotlinx.serialization.json.JsonObject)?.get("result") ?: r
    }

    private fun maPlay(context: Context, s: Speaker, tracks: List<Track>, startMs: Long) {
        val urls = tracks.take(200).map { streamUrl(context, it) }
        ma(s.url, s.controlUrl, "player_queues/play_media", mapOf("queue_id" to s.id, "media" to urls, "option" to "replace"))
        if (startMs > 5000) runCatching { ma(s.url, s.controlUrl, "player_queues/seek", mapOf("queue_id" to s.id, "position" to (startMs / 1000).toInt())) }
    }

    // DLNA / UPnP AVTransport
    private fun soap(s: Speaker, action: String, args: String = "", service: String = "AVTransport", control: String = s.controlUrl): String {
        val body = """<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:$action xmlns:u="urn:schemas-upnp-org:service:$service:1"><InstanceID>0</InstanceID>$args</u:$action></s:Body></s:Envelope>"""
        return Http.request("POST", control, mapOf("SOAPACTION" to "\"urn:schemas-upnp-org:service:$service:1#$action\""), body.toByteArray(), "text/xml; charset=\"utf-8\"", 8000).text
    }

    private fun esc(s: String) = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;")

    private fun dlnaPlay(context: Context, s: Speaker, t: Track) {
        val url = streamUrl(context, t)
        val meta = """<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/"><item id="1" parentID="0" restricted="1"><dc:title>${esc(t.title)}</dc:title><upnp:artist>${esc(t.artist)}</upnp:artist><upnp:album>${esc(t.album)}</upnp:album><upnp:class>object.item.audioItem.musicTrack</upnp:class><res protocolInfo="http-get:*:audio/mpeg:*">${esc(url)}</res></item></DIDL-Lite>"""
        soap(s, "SetAVTransportURI", "<CurrentURI>${esc(url)}</CurrentURI><CurrentURIMetaData>${esc(meta)}</CurrentURIMetaData>")
        soap(s, "Play", "<Speed>1</Speed>")
    }

    private fun dlnaVolume(s: Speaker, v: Int) {
        val control = s.controlUrl.replace("AVTransport", "RenderingControl")
        soap(s, "SetVolume", "<Channel>Master</Channel><DesiredVolume>$v</DesiredVolume>", "RenderingControl", control)
    }

    /** DLNA speakers play one song at a time: when one ends, send the next. */
    private fun watchDlna(context: Context) {
        var wasPlaying = false
        val check = object : Runnable {
            override fun run() {
                val s = active ?: return
                if (s.kind != "dlna") return
                io.execute {
                    val state = runCatching { Regex("<CurrentTransportState>([^<]*)</CurrentTransportState>").find(soap(s, "GetTransportInfo"))?.groupValues?.get(1) }.getOrNull()
                    if (state == "PLAYING") wasPlaying = true
                    if (state == "STOPPED" && wasPlaying && playing) {
                        wasPlaying = false
                        if (index < queue.size - 1) { index++; runCatching { dlnaPlay(context, s, queue[index]) }; changed() } else { playing = false; changed() }
                    }
                }
                main.postDelayed(this, 4000)
            }
        }
        main.postDelayed(check, 4000)
    }
}
