package org.plentysoftware.music

import org.fossify.commons.extensions.toast
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.net.wifi.WifiManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.media3.common.util.UnstableApi
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter
import org.plentysoftware.music.player.MusicPlayer
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import java.io.BufferedReader
import java.io.InputStreamReader
import java.net.Inet4Address
import java.net.NetworkInterface
import java.net.ServerSocket
import java.net.Socket
import java.net.URLDecoder
import java.security.SecureRandom
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors

/**
 * Jam: friends add songs to the queue from their own phones. This phone shares a small web page on the Wi-Fi (no app
 * needed, no account); the QR code holds its address and a one-time key, so only people who can see the screen join.
 */
@UnstableApi
object Jam {
    private var server: ServerSocket? = null
    /** A few guests at a time is plenty; more connections wait their turn (so nobody can swamp the phone). */
    private val pool = java.util.concurrent.ThreadPoolExecutor(8, 8, 30, java.util.concurrent.TimeUnit.SECONDS,
        java.util.concurrent.LinkedBlockingQueue(32), java.util.concurrent.ThreadPoolExecutor.AbortPolicy()).apply { allowCoreThreadTimeOut(true) }
    private val acceptor = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    @Volatile var key: String = ""
        private set
    @Volatile var address: String? = null
        private set
    val guests = ConcurrentHashMap<String, Int>()
    /** Song key -> guest name, for "added by". */
    val addedBy = ConcurrentHashMap<String, String>()
    @Volatile var onChange: (() -> Unit)? = null

    val running get() = server != null

    fun start(context: Context): Boolean {
        if (running) return true
        val ip = wifiIp(context) ?: return false
        key = ByteArray(9).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }
        // only on the Wi-Fi: not on mobile data or any other network the phone is on
        val bind = java.net.InetAddress.getByName(ip)
        val s = try { ServerSocket(8686, 32, bind) } catch (_: Exception) { ServerSocket(0, 32, bind) }
        server = s
        address = "http://$ip:${s.localPort}/?k=$key"
        guests.clear()
        lastActivity = System.currentTimeMillis()
        main.removeCallbacks(watchdog)
        main.postDelayed(watchdog, CHECK_MS)
        acceptor.execute {
            while (!s.isClosed) {
                val c = try { s.accept() } catch (_: Exception) { break }
                try { pool.execute { handle(context.applicationContext, c) } } catch (_: Exception) { runCatching { c.close() } }
            }
        }
        return true
    }

    /** The last time a guest did anything (or the music was playing). */
    @Volatile private var lastActivity = 0L
    private const val CHECK_MS = 5 * 60_000L
    /** A Jam nobody uses ends by itself: no guests and no music for 30 minutes. */
    private const val IDLE_MS = 30 * 60_000L

    private val watchdog: Runnable = object : Runnable {
        override fun run() {
            if (!running) return
            if (MusicPlayer.isPlaying) lastActivity = System.currentTimeMillis()
            if (System.currentTimeMillis() - lastActivity > IDLE_MS) { stop(); onChange?.invoke(); return }
            main.postDelayed(this, CHECK_MS)
        }
    }

    fun stop() {
        main.removeCallbacks(watchdog)
        runCatching { server?.close() }
        server = null
        address = null
        guests.clear()
        addedBy.clear()
    }

    private fun wifiIp(context: Context): String? {
        try {
            for (ni in NetworkInterface.getNetworkInterfaces()) {
                if (!ni.isUp || ni.isLoopback) continue
                if (!(ni.name.startsWith("wlan") || ni.name.startsWith("ap") || ni.name.startsWith("swlan") || ni.name.startsWith("eth"))) continue
                ni.inetAddresses.toList().firstOrNull { it is Inet4Address && it.isSiteLocalAddress }?.let { return it.hostAddress }
            }
        } catch (_: Exception) {
        }
        @Suppress("DEPRECATION")
        val ip = context.applicationContext.getSystemService(WifiManager::class.java)?.connectionInfo?.ipAddress ?: 0
        return if (ip == 0) null else "${ip and 0xff}.${ip shr 8 and 0xff}.${ip shr 16 and 0xff}.${ip shr 24 and 0xff}"
    }

    private fun handle(context: Context, c: Socket) {
        lastActivity = System.currentTimeMillis()
        c.use { sock ->
            sock.soTimeout = 10_000
            val r = BufferedReader(InputStreamReader(sock.getInputStream(), Charsets.UTF_8))
            val first = line(r) ?: return
            val parts = first.split(' ')
            if (parts.size < 2) return
            val method = parts[0]
            val target = parts[1]
            var len = 0
            var headers = 0
            while (true) {
                val h = line(r) ?: break
                if (h.isEmpty()) break
                if (++headers > 60) return
                if (h.lowercase().startsWith("content-length:")) len = h.substringAfter(':').trim().toIntOrNull() ?: 0
            }
            if (len > 20_000) return send(sock, 413, "text/plain", "Too much")
            val body = if (len > 0) {
                val buf = CharArray(len)
                var got = 0
                while (got < len) { val n = r.read(buf, got, len - got); if (n < 0) break; got += n }
                String(buf, 0, got)
            } else ""
            val path = target.substringBefore('?')
            val q = params(target.substringAfter('?', ""))
            val form = params(body)
            val given = q["k"] ?: form["k"] ?: ""
            if (key.isEmpty() || !java.security.MessageDigest.isEqual(given.toByteArray(), key.toByteArray())) return send(sock, 403, "text/plain", "This Jam has ended, or the link is old. Scan the code again.")
            val prefs = MusicPrefs(context)
            when {
                path == "/" && method == "GET" -> send(sock, 200, "text/html; charset=utf-8", PAGE.replace("__KEY__", key))
                path == "/search" -> {
                    val res = Library.get(context).search(q["q"] ?: "")
                    val arr = buildJsonArray {
                        res.tracks.take(40).forEach { t -> add(buildJsonObject { put("key", t.key); put("title", t.title); put("artist", t.artist); put("album", t.album) }) }
                    }
                    send(sock, 200, "application/json", arr.toString())
                }
                path == "/queue" -> {
                    val now = MusicPlayer.current
                    // the player belongs to the main thread: ask it there
                    val next = java.util.concurrent.FutureTask { MusicPlayer.upNext().take(20) }.also { main.post(it) }
                        .let { runCatching { it.get(3, java.util.concurrent.TimeUnit.SECONDS) }.getOrDefault(emptyList()) }
                    val o = buildJsonObject {
                        put("now", now?.let { "${it.title} · ${it.artist}" } ?: "")
                        put("canSkip", prefs.jamGuestsSkip)
                        put("next", buildJsonArray {
                            next.forEach { (_, t) -> add(buildJsonObject { put("title", t.title); put("artist", t.artist); put("by", addedBy[t.key] ?: "") }) }
                        })
                    }
                    send(sock, 200, "application/json", o.toString())
                }
                path == "/add" && method == "POST" -> {
                    val guest = (form["name"] ?: "A friend").take(24).ifBlank { "A friend" }
                    val count = guests[guest] ?: 0
                    if (count >= prefs.jamMaxEach) return send(sock, 429, "text/plain", "You've added ${prefs.jamMaxEach} songs: wait for one to play.")
                    val t = Library.get(context).track(form["key"] ?: "") ?: return send(sock, 404, "text/plain", "That song isn't there any more")
                    guests[guest] = count + 1
                    addedBy[t.key] = guest
                    main.post {
                        if (MusicPlayer.queue.isEmpty()) MusicPlayer.play(context, listOf(t), 0, "Jam") else MusicPlayer.addToQueue(context, listOf(t))
                        onChange?.invoke()
                    }
                    send(sock, 200, "text/plain", "Added ${t.title}")
                }
                path == "/skip" && method == "POST" -> {
                    if (!prefs.jamGuestsSkip) return send(sock, 403, "text/plain", "The host turned skipping off")
                    main.post { MusicPlayer.next() }
                    send(sock, 200, "text/plain", "Skipped")
                }
                else -> send(sock, 404, "text/plain", "Not found")
            }
        }
    }

    /** One line of the request, at most 4 KB (a line that never ends is cut off there and the guest is turned away). */
    private fun line(r: BufferedReader): String? {
        val sb = StringBuilder()
        while (true) {
            val c = r.read()
            if (c < 0) return if (sb.isEmpty()) null else sb.toString()
            if (c == '\n'.code) return sb.toString().trimEnd('\r')
            sb.append(c.toChar())
            if (sb.length > 4096) return null
        }
    }

    private fun params(s: String): Map<String, String> = s.split('&').filter { '=' in it }.mapNotNull {
        runCatching { URLDecoder.decode(it.substringBefore('='), "UTF-8") to URLDecoder.decode(it.substringAfter('='), "UTF-8") }.getOrNull()
    }.toMap()

    /** A guest's song has played: they can add another. */
    fun played(t: Track) {
        val g = addedBy.remove(t.key) ?: return
        guests[g] = ((guests[g] ?: 1) - 1).coerceAtLeast(0)
    }

    private fun send(s: Socket, code: Int, type: String, body: String) {
        val bytes = body.toByteArray()
        val status = when (code) { 200 -> "OK"; 403 -> "Forbidden"; 404 -> "Not Found"; 413 -> "Payload Too Large"; 429 -> "Too Many Requests"; else -> "OK" }
        val out = s.getOutputStream()
        out.write("HTTP/1.1 $code $status\r\nContent-Type: $type\r\nContent-Length: ${bytes.size}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n".toByteArray())
        out.write(bytes)
        out.flush()
    }

    fun qr(text: String, size: Int): Bitmap {
        val m = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, size, size)
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.RGB_565)
        for (x in 0 until size) for (y in 0 until size) bmp.setPixel(x, y, if (m[x, y]) Color.BLACK else Color.WHITE)
        return bmp
    }

    private val PAGE = """<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Jam · Plenty Music</title><style>
body{margin:0;font-family:system-ui,sans-serif;background:#0A0F1F;color:#fff}
header{background:#1D4ED8;padding:20px 16px;border-radius:0 0 24px 24px}h1{margin:0;font-size:24px}
main{padding:16px}input,button{font:inherit}input{width:100%;box-sizing:border-box;padding:14px;border-radius:14px;border:0;margin:8px 0}
.row{display:flex;align-items:center;gap:10px;padding:10px 0;border-bottom:1px solid #ffffff1a}.row div{flex:1;min-width:0}
.t{font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.a{opacity:.75;font-size:14px}
button{background:#FACC15;color:#0A0F1F;border:0;border-radius:20px;padding:10px 14px;font-weight:700;min-height:44px}
.now{background:#ffffff14;border-radius:16px;padding:12px;margin-bottom:8px}#msg{min-height:22px;color:#FACC15}
</style></head><body><header><h1>Jam</h1><div>Add songs to the queue</div></header><main>
<label for="name">Your name</label><input id="name" placeholder="So people know who picked it" maxlength="24">
<div class="now"><div class="a">Playing now</div><div id="now" class="t">…</div><button id="skip" hidden>Skip</button></div>
<label for="q">Find a song</label><input id="q" placeholder="Song or artist" autocomplete="off"><div id="msg" role="status"></div>
<div id="results"></div><h3>Up next</h3><div id="next"></div></main><script>
const K='__KEY__',n=document.getElementById('name');n.value=localStorage.getItem('jamname')||'';n.onchange=()=>localStorage.setItem('jamname',n.value);
const esc=s=>s.replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
async function queue(){try{const r=await(await fetch('/queue?k='+K)).json();document.getElementById('now').textContent=r.now||'Nothing yet';
document.getElementById('skip').hidden=!r.canSkip;document.getElementById('next').innerHTML=r.next.map(t=>'<div class="row"><div><div class="t">'+esc(t.title)+'</div><div class="a">'+esc(t.artist)+(t.by?' · added by '+esc(t.by):'')+'</div></div></div>').join('')||'<div class="a">Nothing queued</div>'}catch(e){}}
let timer;document.getElementById('q').oninput=e=>{clearTimeout(timer);timer=setTimeout(async()=>{const q=e.target.value.trim();if(!q){results.innerHTML='';return}
const r=await(await fetch('/search?k='+K+'&q='+encodeURIComponent(q))).json();results.innerHTML=r.map((t,i)=>'<div class="row"><div><div class="t">'+esc(t.title)+'</div><div class="a">'+esc(t.artist)+'</div></div><button data-k="'+esc(t.key)+'">Add</button></div>').join('')||'<div class="a">Not in the library</div>'},300)};
results.onclick=async e=>{const k=e.target.dataset&&e.target.dataset.k;if(!k)return;const b=new URLSearchParams({k:K,key:k,name:n.value||'A friend'});
const r=await fetch('/add',{method:'POST',body:b});msg.textContent=await r.text();queue()};
document.getElementById('skip').onclick=async()=>{const r=await fetch('/skip',{method:'POST',body:new URLSearchParams({k:K})});msg.textContent=await r.text();setTimeout(queue,800)};
queue();setInterval(queue,5000);
</script></body></html>"""
}

/** The host's Jam screen: the code to scan, the rules, and who added what. */
@UnstableApi
class JamActivity : MusicBase() {
    private lateinit var top: PlentyTopBar
    private lateinit var content: LinearLayout
    private val changed: () -> Unit = { runOnUiThread { if (!isDestroyed) draw() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        top.showBack { leave() }
        top.setTitle("Jam")
        onBackPressedDispatcher.addCallback(this, object : androidx.activity.OnBackPressedCallback(true) { override fun handleOnBackPressed() = leave() })
        root.addView(top)
        content = vbox().apply { setPadding(dp(16), dp(12), dp(16), dp(24)) }
        root.addView(ScrollView(this).apply { addView(content); setBackgroundColor(page) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        Jam.onChange = changed
        MusicPlayer.onChange(changed)
        if (!Jam.start(this)) toast("Connect to Wi-Fi first: guests join on the same Wi-Fi")
    }

    /** Leaving the Jam screen asks whether to keep it going (before, it kept running unseen). */
    private fun leave() {
        if (!Jam.running) { finish(); return }
        org.plentysoftware.ui.PlentyDialogs.show(this, "Keep the Jam going?",
            "Guests can keep adding songs while you use other apps. It ends by itself after 30 minutes with no guests and no music.",
            "Keep it going", { finish() }, "End the Jam", { Jam.stop(); finish() })
    }

    override fun onDestroy() {
        MusicPlayer.removeListener(changed)
        Jam.onChange = null
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
        draw()
    }

    private fun draw() {
        content.removeAllViews()
        val prefs = MusicPrefs(this)
        val addr = Jam.address
        val box = hbox().apply { background = PlentyUi.rounded(this@JamActivity, bar, 24); setPadding(dp(16), dp(16), dp(16), dp(16)) }
        if (addr != null) box.addView(ImageView(this).apply {
            setImageBitmap(Jam.qr(addr, 360)); contentDescription = "Code for guests to scan"
            background = PlentyUi.rounded(this@JamActivity, Color.WHITE, 14); setPadding(dp(8), dp(8), dp(8), dp(8))
        }, LinearLayout.LayoutParams(dp(132), dp(132)))
        val w = vbox().apply { setPadding(dp(14), 0, 0, 0) }
        w.addView(text(if (addr != null) "Scan to join" else "Connect to Wi-Fi", 1.25f, PlentyTheme.onColor(bar), bold = true))
        w.addView(text(if (addr != null) "Guests on this Wi-Fi add songs from their own phone. No app needed." else "Guests join on the same Wi-Fi as this phone.", 0.88f, PlentyTheme.onColor(bar), lines = 4))
        if (Jam.guests.isNotEmpty()) w.addView(text("${fmtCount(Jam.guests.size, "person", "people")} in", 0.85f, PlentyTheme.accentColor(this), bold = true))
        box.addView(w, weight())
        content.addView(box, matchW())
        val rules = hbox().apply { setPadding(0, dp(12), 0, 0) }
        rules.addView(button(if (prefs.jamGuestsSkip) "Guests can skip" else "Guests can't skip", null, main = false) { prefs.jamGuestsSkip = !prefs.jamGuestsSkip; draw() }, weight())
        rules.addView(button("Max ${prefs.jamMaxEach} each", null, main = false) { prefs.jamMaxEach = if (prefs.jamMaxEach >= 10) 1 else prefs.jamMaxEach + 1; draw() }, weight().apply { marginStart = dp(8) })
        content.addView(rules, matchW())
        content.addView(section("Up next"))
        val next = MusicPlayer.upNext()
        if (next.isEmpty()) content.addView(note("Nothing queued yet."))
        next.take(30).forEach { (_, t) ->
            val row = hbox().apply { setPadding(dp(2), dp(6), dp(2), dp(6)) }
            row.addView(cover(t.sourceId, t.cover, t.album.ifEmpty { t.title }, 44, 10))
            val tw = vbox().apply { setPadding(dp(12), 0, 0, 0) }
            tw.addView(text(t.title, 1f, bold = true))
            tw.addView(text(t.artist, 0.84f, muted))
            row.addView(tw, weight())
            Jam.addedBy[t.key]?.let { g -> row.addView(text(PlentyUi.initials(g), 0.8f, PlentyTheme.onColor(accent), bold = true).apply { gravity = Gravity.CENTER; background = PlentyUi.rounded(this@JamActivity, accent, 15) }, LinearLayout.LayoutParams(dp(30), dp(30))) }
            content.addView(row)
        }
        content.addView(button("End the Jam", null, main = false) { Jam.stop(); finish() }, wrap().apply { topMargin = dp(18) })
    }
}
