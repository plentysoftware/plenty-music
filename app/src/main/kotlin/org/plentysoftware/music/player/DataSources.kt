package org.plentysoftware.music.player

import android.content.Context
import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.datasource.TransferListener
import org.plentysoftware.music.Library
import org.plentysoftware.music.sources.FolderSource
import java.io.InputStream
import java.util.concurrent.ConcurrentHashMap

/** Headers each stream needs (a server's sign-in), looked up by address when the player opens it. */
object StreamHeaders {
    private val map = ConcurrentHashMap<String, Map<String, String>>()
    fun put(url: String, headers: Map<String, String>) {
        if (headers.isNotEmpty()) map[url] = headers
    }
    fun get(url: String) = map[url] ?: emptyMap()
}

/** Plays from the internet, the phone, and SMB shares (smb://<source id>/<path>). */
@UnstableApi
class MusicDataSourceFactory(private val context: Context) : DataSource.Factory {
    private val http = DefaultHttpDataSource.Factory()
        .setUserAgent("PlentyMusic")
        .setConnectTimeoutMs(15_000)
        .setReadTimeoutMs(30_000)
        .setAllowCrossProtocolRedirects(true)
    private val resolving = ResolvingDataSource.Factory(http) { spec ->
        val h = StreamHeaders.get(spec.uri.toString())
        if (h.isEmpty()) spec else spec.withAdditionalHeaders(h)
    }
    private val default = DefaultDataSource.Factory(context, resolving)

    override fun createDataSource(): DataSource = RoutingDataSource(context, default.createDataSource())
}

@UnstableApi
private class RoutingDataSource(private val context: Context, private val normal: DataSource) : DataSource {
    private var current: DataSource? = null
    private val listeners = mutableListOf<TransferListener>()

    override fun addTransferListener(transferListener: TransferListener) {
        listeners += transferListener
        normal.addTransferListener(transferListener)
    }

    override fun open(dataSpec: DataSpec): Long {
        // a stream's address carries its sign-in key: plain http only at home
        if (dataSpec.uri.scheme == "http" && !org.plentysoftware.music.Net.allowed(dataSpec.uri.toString())) throw java.io.IOException(org.plentysoftware.music.Net.HTTP_AWAY)
        val ds = if (dataSpec.uri.scheme == "smb") SmbDataSource(context).also { s -> listeners.forEach { s.addTransferListener(it) } } else normal
        current = ds
        return ds.open(dataSpec)
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int) = current?.read(buffer, offset, length) ?: C.RESULT_END_OF_INPUT
    override fun getUri(): Uri? = current?.uri
    override fun getResponseHeaders(): Map<String, List<String>> = current?.responseHeaders ?: emptyMap()
    override fun close() {
        try { current?.close() } finally { current = null }
    }
}

/** Reads a song straight from an SMB share, skipping forward when the player seeks. */
@UnstableApi
class SmbDataSource(private val context: Context) : BaseDataSource(true) {
    private var input: InputStream? = null
    private var uri: Uri? = null
    private var left = 0L

    override fun open(dataSpec: DataSpec): Long {
        uri = dataSpec.uri
        transferInitializing(dataSpec)
        val sourceId = dataSpec.uri.host ?: throw java.io.IOException("No source")
        val path = Uri.decode(dataSpec.uri.encodedPath ?: "").trimStart('/')
        val account = Library.get(context).account(sourceId) ?: throw java.io.IOException("That music folder was removed")
        val (stream, size) = FolderSource(context, account).openSmb(path)
        var skip = dataSpec.position
        while (skip > 0) {
            val n = stream.skip(skip)
            if (n <= 0) break
            skip -= n
        }
        input = stream
        left = if (dataSpec.length != C.LENGTH_UNSET.toLong()) dataSpec.length else size - dataSpec.position
        transferStarted(dataSpec)
        return left
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (left == 0L) return C.RESULT_END_OF_INPUT
        val n = input?.read(buffer, offset, minOf(length.toLong(), left).toInt()) ?: -1
        if (n < 0) return C.RESULT_END_OF_INPUT
        left -= n
        bytesTransferred(n)
        return n
    }

    override fun getUri(): Uri? = uri

    override fun close() {
        try {
            input?.close()
        } finally {
            input = null
            if (uri != null) transferEnded()
            uri = null
        }
    }
}
