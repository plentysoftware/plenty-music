package org.plentysoftware.music

import android.content.Context
import com.bumptech.glide.Glide
import com.bumptech.glide.Priority
import com.bumptech.glide.load.DataSource
import com.bumptech.glide.load.Options
import com.bumptech.glide.load.data.DataFetcher
import com.bumptech.glide.load.model.GlideUrl
import com.bumptech.glide.load.model.ModelLoader
import com.bumptech.glide.load.model.ModelLoaderFactory
import com.bumptech.glide.load.model.MultiModelLoaderFactory
import com.bumptech.glide.load.model.stream.HttpGlideUrlLoader
import java.io.InputStream

/**
 * Covers follow the same rule as songs ([Net.allowed]): plain http only to addresses at home. A cover's address can
 * carry a sign-in (Navidrome's and other Subsonic servers' do), so a cover from a plain http address away from home
 * isn't fetched; the coloured tile with the first letter shows instead. Checked on Glide's own threads, never the
 * main one.
 */
object CoverGuard {
    fun install(context: Context) {
        runCatching {
            Glide.get(context).registry.replace(GlideUrl::class.java, InputStream::class.java, Factory())
        }
    }

    private class Factory : ModelLoaderFactory<GlideUrl, InputStream> {
        override fun build(multiFactory: MultiModelLoaderFactory): ModelLoader<GlideUrl, InputStream> = Loader(HttpGlideUrlLoader())
        override fun teardown() {}
    }

    private class Loader(private val inner: ModelLoader<GlideUrl, InputStream>) : ModelLoader<GlideUrl, InputStream> {
        override fun buildLoadData(model: GlideUrl, width: Int, height: Int, options: Options): ModelLoader.LoadData<InputStream>? {
            val data = inner.buildLoadData(model, width, height, options) ?: return null
            return ModelLoader.LoadData(data.sourceKey, data.alternateKeys, Checked(model.toStringUrl(), data.fetcher))
        }

        override fun handles(model: GlideUrl) = inner.handles(model)
    }

    private class Checked(private val url: String, private val inner: DataFetcher<InputStream>) : DataFetcher<InputStream> {
        override fun loadData(priority: Priority, callback: DataFetcher.DataCallback<in InputStream>) {
            if (!Net.allowed(url)) {
                callback.onLoadFailed(java.io.IOException(Net.HTTP_AWAY))
                return
            }
            inner.loadData(priority, callback)
        }

        override fun cleanup() = inner.cleanup()
        override fun cancel() = inner.cancel()
        override fun getDataClass(): Class<InputStream> = inner.dataClass
        override fun getDataSource(): DataSource = inner.dataSource
    }
}
