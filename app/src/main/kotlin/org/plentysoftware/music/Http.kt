package org.plentysoftware.music

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.longOrNull
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * Where plain http may go: only to addresses at home (a server on your Wi-Fi, a Tailscale address), never across the
 * internet, where sign-ins and stream keys could be read on the way ([PlentyNet.safeToConnect]: a name is looked up,
 * and every address it has must be at home). Answers are kept a minute, so each song doesn't look the name up again.
 * Call away from the main thread.
 */
object Net {
    const val HTTP_AWAY = "Plain http is only used for addresses at home. For away from home, use your server's https address."
    private val seen = java.util.concurrent.ConcurrentHashMap<String, Pair<Long, Boolean>>()

    fun allowed(url: String): Boolean {
        val u = url.trim()
        if (u.startsWith("https://", ignoreCase = true)) return true
        if (!u.startsWith("http://", ignoreCase = true)) return true // smb, content and files on the phone
        val host = runCatching { java.net.URI(u).host }.getOrNull()?.lowercase() ?: return false
        val now = System.currentTimeMillis()
        seen[host]?.let { (at, ok) -> if (now - at < 60_000) return ok }
        val ok = org.plentysoftware.PlentyNet.safeToConnect(u)
        seen[host] = now to ok
        return ok
    }
}

/** Small, dependable HTTP: JSON in and out, sensible timeouts, readable errors. */
object Http {
    val json = Json { ignoreUnknownKeys = true; isLenient = true; explicitNulls = false; encodeDefaults = true }

    class HttpException(val code: Int, message: String) : IOException(message)

    class Response(val code: Int, val body: ByteArray, val headers: Map<String, List<String>>) {
        val text get() = String(body, Charsets.UTF_8)
        fun json(): JsonElement = if (body.isEmpty()) JsonNull else json.parseToJsonElement(text)
    }

    fun enc(s: String): String = URLEncoder.encode(s, "UTF-8").replace("+", "%20")

    fun query(params: Map<String, Any?>): String = params.entries.filter { it.value != null }
        .joinToString("&") { "${enc(it.key)}=${enc(it.value.toString())}" }

    fun request(
        method: String,
        url: String,
        headers: Map<String, String> = emptyMap(),
        body: ByteArray? = null,
        contentType: String = "application/json",
        timeoutMs: Int = 20_000,
        maxBytes: Int = 64 * 1024 * 1024,
        hops: Int = 0,
    ): Response {
        if (!Net.allowed(url)) throw IOException(Net.HTTP_AWAY)
        if (method !in STANDARD) return other(method, url, headers, body, contentType, timeoutMs, maxBytes)
        val conn = URL(url).openConnection() as HttpURLConnection
        // plain http at home: a redirect is followed here, only once its address is checked too (Android would follow
        // it to anywhere with the sign-in on board)
        val plain = url.trim().startsWith("http://", ignoreCase = true)
        try {
            conn.requestMethod = method
            conn.connectTimeout = timeoutMs.coerceAtMost(15_000)
            conn.readTimeout = timeoutMs
            conn.instanceFollowRedirects = !plain
            conn.setRequestProperty("Accept", "application/json")
            conn.setRequestProperty("User-Agent", "PlentyMusic/${BuildConfig.VERSION_NAME} (https://github.com/plentysoftware/plenty-music)")
            headers.forEach { (k, v) -> conn.setRequestProperty(k, v) }
            if (body != null) {
                conn.doOutput = true
                conn.setRequestProperty("Content-Type", contentType)
                conn.outputStream.use { it.write(body) }
            } else if (method == "POST" || method == "PUT") {
                conn.doOutput = true
                conn.setFixedLengthStreamingMode(0)
            }
            val code = conn.responseCode
            if (plain && code in REDIRECTS) {
                val to = conn.getHeaderField("Location")?.let { runCatching { URL(URL(url), it).toString() }.getOrNull() }
                    ?: throw IOException("The server sent Plenty Music somewhere else without saying where")
                if (hops >= 5) throw IOException("The server kept sending Plenty Music somewhere else")
                if (!Net.allowed(to)) throw IOException(Net.HTTP_AWAY)
                // as Android does: a 303 (and a POST moved by 301 or 302) is fetched again with GET
                val get = code == 303 || (code in setOf(301, 302) && method == "POST")
                conn.disconnect()
                return request(if (get) "GET" else method, to, headers, if (get) null else body, contentType, timeoutMs, maxBytes, hops + 1)
            }
            val stream = if (code >= 400) conn.errorStream else conn.inputStream
            val out = ByteArrayOutputStream()
            stream?.use { input ->
                val buf = ByteArray(16 * 1024)
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    out.write(buf, 0, n)
                    if (out.size() > maxBytes) throw IOException("The answer was too big")
                }
            }
            val r = Response(code, out.toByteArray(), conn.headerFields.filterKeys { it != null })
            if (code >= 400) throw HttpException(code, errorText(code, r.text))
            return r
        } finally {
            conn.disconnect()
        }
    }

    private val STANDARD = setOf("GET", "POST", "PUT", "DELETE", "HEAD", "OPTIONS", "PATCH")
    private val REDIRECTS = setOf(301, 302, 303, 307, 308)

    /** Every address a redirect leads to is checked like the first ([Net.allowed]): plain http only at home. */
    private val okClient by lazy {
        okhttp3.OkHttpClient.Builder().followRedirects(true)
            .addNetworkInterceptor { chain ->
                val u = chain.request().url.toString()
                if (!Net.allowed(u)) throw IOException(Net.HTTP_AWAY)
                chain.proceed(chain.request())
            }.build()
    }

    /** Methods Android's HttpURLConnection won't send (WebDAV's PROPFIND), through OkHttp instead. */
    private fun other(method: String, url: String, headers: Map<String, String>, body: ByteArray?, contentType: String, timeoutMs: Int, maxBytes: Int): Response {
        val client = okClient.newBuilder()
            .connectTimeout(timeoutMs.coerceAtMost(15_000).toLong(), java.util.concurrent.TimeUnit.MILLISECONDS)
            .readTimeout(timeoutMs.toLong(), java.util.concurrent.TimeUnit.MILLISECONDS).build()
        val req = okhttp3.Request.Builder().url(url)
            .header("Accept", "application/json")
            .header("User-Agent", "PlentyMusic/${BuildConfig.VERSION_NAME} (https://github.com/plentysoftware/plenty-music)")
            .apply { headers.forEach { (k, v) -> header(k, v) } }
            .method(method, (body ?: ByteArray(0)).toRequestBody(contentType.toMediaTypeOrNull()))
            .build()
        client.newCall(req).execute().use { r ->
            val out = ByteArrayOutputStream()
            r.body?.byteStream()?.use { input ->
                val buf = ByteArray(16 * 1024)
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    out.write(buf, 0, n)
                    if (out.size() > maxBytes) throw IOException("The answer was too big")
                }
            }
            val res = Response(r.code, out.toByteArray(), r.headers.toMultimap())
            if (r.code >= 400) throw HttpException(r.code, errorText(r.code, res.text))
            return res
        }
    }

    fun get(url: String, headers: Map<String, String> = emptyMap(), timeoutMs: Int = 20_000) = request("GET", url, headers, timeoutMs = timeoutMs)

    fun postJson(url: String, body: JsonElement?, headers: Map<String, String> = emptyMap()) =
        request("POST", url, headers, body?.let { json.encodeToString(JsonElement.serializer(), it).toByteArray() })

    private fun errorText(code: Int, body: String): String = when (code) {
        401 -> "The user name or password wasn't accepted"
        403 -> "This account isn't allowed to do that"
        404 -> "Not found on the server"
        429 -> "Too many tries: wait a minute and try again"
        in 500..599 -> "The server had a problem ($code)"
        else -> body.take(200).ifBlank { "The server said no ($code)" }
    }
}

// Small helpers for reading JSON from servers that leave things out.
fun JsonElement?.obj(): JsonObject? = this as? JsonObject
fun JsonElement?.arr(): JsonArray = (this as? JsonArray) ?: JsonArray(emptyList())
fun JsonObject?.str(key: String): String = (this?.get(key) as? JsonPrimitive)?.let { if (it is JsonNull) "" else it.content } ?: ""
fun JsonObject?.long(key: String): Long = (this?.get(key) as? JsonPrimitive)?.let { it.longOrNull ?: it.doubleOrNull?.toLong() } ?: 0L
fun JsonObject?.int(key: String): Int = long(key).toInt()
fun JsonObject?.dbl(key: String): Double? = (this?.get(key) as? JsonPrimitive)?.doubleOrNull
fun JsonObject?.bool(key: String): Boolean = (this?.get(key) as? JsonPrimitive)?.let { it.booleanOrNull ?: (it.content == "true") } ?: false
fun JsonObject?.o(key: String): JsonObject? = this?.get(key) as? JsonObject
fun JsonObject?.a(key: String): JsonArray = (this?.get(key) as? JsonArray) ?: JsonArray(emptyList())

/** ISO-8601 dates ("2026-11-02T10:15:30.1234567Z") to milliseconds; 0 if it can't be read. */
fun isoToMs(s: String): Long {
    if (s.isBlank()) return 0
    return try {
        val trimmed = s.replace(Regex("\\.(\\d{3})\\d*"), ".$1").let { if (it.endsWith("Z") || it.contains('+')) it else it + "Z" }
        java.time.Instant.parse(trimmed.replace("+00:00", "Z")).toEpochMilli()
    } catch (_: Exception) {
        try {
            java.time.OffsetDateTime.parse(s).toInstant().toEpochMilli()
        } catch (_: Exception) {
            0
        }
    }
}
