package org.plentysoftware.music.player

import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.UnstableApi
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.sin

/**
 * A 10-band equaliser and volume levelling, done inside the app so it sounds the same on every phone (Android's
 * own equaliser has 5 bands on most phones, and different ones on each). Peaking filters at the usual ten
 * frequencies, then a soft limiter so boosts never crackle.
 */
object Eq {
    val FREQUENCIES = floatArrayOf(32f, 64f, 125f, 250f, 500f, 1000f, 2000f, 4000f, 8000f, 16000f)
    val LABELS = listOf("32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k")

    val PRESETS: LinkedHashMap<String, FloatArray> = linkedMapOf(
        "Flat" to FloatArray(10),
        "Bass boost" to floatArrayOf(6f, 5f, 4f, 2f, 0f, 0f, 0f, 0f, 0f, 0f),
        "Vocal" to floatArrayOf(-2f, -1f, 0f, 2f, 4f, 4f, 3f, 1f, 0f, -1f),
        "Car" to floatArrayOf(4f, 3f, 1f, 0f, -1f, 0f, 1f, 2f, 3f, 3f),
        "Treble" to floatArrayOf(0f, 0f, 0f, 0f, 0f, 1f, 2f, 4f, 5f, 6f),
        "Loudness" to floatArrayOf(5f, 4f, 2f, 0f, -1f, 0f, 0f, 1f, 3f, 4f),
        "Podcast" to floatArrayOf(-4f, -3f, -1f, 1f, 3f, 4f, 3f, 1f, -1f, -3f),
        "Custom" to FloatArray(10),
    )

    /** Biquad peaking filter coefficients (RBJ cookbook), normalised so a0 = 1. */
    fun peaking(sampleRate: Int, freq: Float, gainDb: Float, q: Double = 1.1): DoubleArray {
        val a = 10.0.pow(gainDb / 40.0)
        val w0 = 2 * PI * freq.coerceAtMost(sampleRate / 2f * 0.95f) / sampleRate
        val alpha = sin(w0) / (2 * q)
        val b0 = 1 + alpha * a
        val b1 = -2 * cos(w0)
        val b2 = 1 - alpha * a
        val a0 = 1 + alpha / a
        val a1 = -2 * cos(w0)
        val a2 = 1 - alpha / a
        return doubleArrayOf(b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0)
    }

    /** Soft limiter: below 0.9 untouched, above it eased towards 1 so peaks never clip harshly. */
    fun limit(x: Double): Double {
        val ax = kotlin.math.abs(x)
        if (ax <= 0.9) return x
        val over = ax - 0.9
        val y = 0.9 + 0.1 * (over / (over + 0.1))
        return if (x < 0) -y else y
    }
}

/**
 * The audio processor ExoPlayer runs every song through: pre-gain (volume levelling), then the ten bands.
 * Settings can change while music plays; they're picked up on the next buffer.
 */
@UnstableApi
class EqProcessor : BaseAudioProcessor() {
    @Volatile private var gains = FloatArray(10)
    @Volatile private var enabled = false
    @Volatile private var preGainDb = 0f
    @Volatile private var dirty = true

    private var channels = 2
    private var rate = 44100
    private var float = false
    private var coeffs = Array(10) { DoubleArray(5) }
    // per band, per channel: x1, x2, y1, y2
    private var state = Array(10) { Array(8) { DoubleArray(4) } }

    fun set(enabled: Boolean, gains: FloatArray) {
        this.enabled = enabled
        this.gains = gains.copyOf()
        dirty = true
    }

    fun setPreGain(db: Float) {
        preGainDb = db.coerceIn(-15f, 12f)
    }

    override fun onConfigure(inputAudioFormat: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat {
        if (inputAudioFormat.encoding != C.ENCODING_PCM_16BIT && inputAudioFormat.encoding != C.ENCODING_PCM_FLOAT) {
            return AudioProcessor.AudioFormat.NOT_SET
        }
        channels = inputAudioFormat.channelCount
        rate = inputAudioFormat.sampleRate
        float = inputAudioFormat.encoding == C.ENCODING_PCM_FLOAT
        dirty = true
        return inputAudioFormat
    }

    private fun rebuild() {
        for (b in 0 until 10) coeffs[b] = Eq.peaking(rate, Eq.FREQUENCIES[b], gains[b])
        dirty = false
    }

    override fun queueInput(inputBuffer: ByteBuffer) {
        val remaining = inputBuffer.remaining()
        if (remaining == 0) return
        val out = replaceOutputBuffer(remaining)
        out.order(ByteOrder.nativeOrder())
        inputBuffer.order(ByteOrder.nativeOrder())
        if (dirty) rebuild()
        val active = enabled && gains.any { it != 0f }
        val pre = 10.0.pow(preGainDb / 20.0)
        val ch = channels.coerceIn(1, 8)
        val bytesPer = if (float) 4 else 2
        val frames = remaining / (bytesPer * ch)
        val c = coeffs
        val g = gains
        for (f in 0 until frames) {
            for (k in 0 until ch) {
                var x = if (float) inputBuffer.float.toDouble() else inputBuffer.short / 32768.0
                x *= pre
                if (active) {
                    for (b in 0 until 10) {
                        if (g[b] == 0f) continue
                        val s = state[b][k]
                        val cb = c[b]
                        val y = cb[0] * x + cb[1] * s[0] + cb[2] * s[1] - cb[3] * s[2] - cb[4] * s[3]
                        s[1] = s[0]; s[0] = x; s[3] = s[2]; s[2] = y
                        x = y
                    }
                }
                x = Eq.limit(x)
                if (float) out.putFloat(x.toFloat()) else out.putShort((x * 32767.0).toInt().coerceIn(-32768, 32767).toShort())
            }
        }
        // anything left over (a partial frame) passes through
        while (inputBuffer.hasRemaining()) out.put(inputBuffer.get())
        out.flip()
    }

    override fun onFlush() {
        state = Array(10) { Array(8) { DoubleArray(4) } }
    }

    override fun onReset() {
        onFlush()
    }
}
