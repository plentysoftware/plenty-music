package org.plentysoftware.music.listen

import android.util.Base64
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.zip.CRC32
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.ln
import kotlin.math.sin

/**
 * The audio fingerprint Shazam reads, made on the phone from 16 kHz mono sound. A Kotlin version of the
 * fingerprinting in SongRec (GPL-3.0, Marin M.) as used by Audile (GPL-3.0, Aleksey Saenko): same steps, same
 * numbers, so the result is the same. Only this fingerprint is sent, never the recording.
 */
object ShazamSignature {
    private const val N = 2048
    private const val BINS = 1025

    /** numpy.hanning(2050)[1:-1]: the Hanning window without its two zero ends. */
    private val WINDOW = DoubleArray(N) { 0.5 * (1 - cos(2 * PI * (it + 1) / (N + 1))) }

    data class Peak(val pass: Int, val magnitude: Int, val bin: Int)

    class Signature(val sampleRate: Int, val samples: Int, val bands: Array<MutableList<Peak>>)

    fun fromPcm16Mono16k(samples: ShortArray): String = encodeUri(generate(samples))

    fun generate(samples: ShortArray): Signature {
        val g = Generator(samples.size)
        var i = 0
        while (i + 128 <= samples.size) {
            g.feed(samples, i)
            i += 128
        }
        return g.sig
    }

    private class Generator(count: Int) {
        val sig = Signature(16000, count, Array(4) { mutableListOf() })
        private val ring = ShortArray(N)
        private var ringIndex = 0
        private val fftOutputs = Array(256) { FloatArray(BINS) }
        private var fftIndex = 0
        private val spread = Array(256) { FloatArray(BINS) }
        private var spreadIndex = 0
        private var spreadDone = 0
        private val re = DoubleArray(N)
        private val im = DoubleArray(N)

        fun feed(samples: ShortArray, from: Int) {
            doFft(samples, from)
            doSpreading()
            spreadDone++
            if (spreadDone >= 46) doPeaks()
        }

        private fun doFft(samples: ShortArray, from: Int) {
            System.arraycopy(samples, from, ring, ringIndex, 128)
            ringIndex = (ringIndex + 128) and 2047
            for (k in 0 until N) {
                re[k] = ring[(k + ringIndex) and 2047].toFloat() * WINDOW[k].toFloat().toDouble()
                im[k] = 0.0
            }
            Fft.transform(re, im)
            val out = fftOutputs[fftIndex]
            for (k in 0 until BINS) {
                val v = ((re[k] * re[k] + im[k] * im[k]) / (1 shl 17)).toFloat()
                out[k] = if (v > 0.0000000001f) v else 0.0000000001f
            }
            fftIndex = (fftIndex + 1) and 255
        }

        private fun doSpreading() {
            val real = fftOutputs[(fftIndex - 1) and 255]
            val s = spread[spreadIndex]
            System.arraycopy(real, 0, s, 0, BINS)
            for (p in 0..1022) s[p] = maxOf(s[p], s[p + 1], s[p + 2])
            val copy = s.copyOf()
            for (p in 0..1024) {
                for (former in intArrayOf(1, 3, 6)) {
                    val f = spread[(spreadIndex - former) and 255]
                    if (copy[p] > f[p]) f[p] = copy[p]
                }
            }
            spreadIndex = (spreadIndex + 1) and 255
        }

        private fun mag(v: Float): Float = maxOf(ln(v.toDouble()).toFloat(), 1f / 64f) * 1477.3f + 6144f

        private fun doPeaks() {
            val m46 = fftOutputs[(fftIndex - 46) and 255]
            val m49 = spread[(spreadIndex - 49) and 255]
            for (bin in 10..1014) {
                val v = m46[bin]
                if (v < 1f / 64f || v < m49[bin - 1]) continue
                var maxNeighbour = 0f
                for (off in intArrayOf(-10, -7, -4, -3, 1, 2, 5, 8)) maxNeighbour = maxOf(maxNeighbour, m49[bin + off])
                if (v <= maxNeighbour) continue
                var maxOther = maxNeighbour
                for (off in intArrayOf(-53, -45, 165, 172, 179, 186, 193, 200, 214, 221, 228, 235, 242, 249)) {
                    maxOther = maxOf(maxOther, spread[(spreadIndex + off) and 255][bin - 1])
                }
                if (v <= maxOther) continue
                val pass = spreadDone - 46
                val peak = mag(v)
                val before = mag(m46[bin - 1])
                val after = mag(m46[bin + 1])
                val var1 = peak * 2f - before - after
                if (var1 <= 0f) continue
                val var2 = (after - before) * 32f / var1
                val corrected = (bin * 64 + var2.toInt()) and 0xFFFF
                val hz = corrected * (16000f / 2f / 1024f / 64f)
                val band = when (hz.toInt()) {
                    in 250..519 -> 0
                    in 520..1449 -> 1
                    in 1450..3499 -> 2
                    in 3500..5500 -> 3
                    else -> -1
                }
                if (band < 0) continue
                sig.bands[band] += Peak(pass, peak.toInt() and 0xFFFF, corrected)
            }
        }
    }

    fun encode(sig: Signature): ByteArray {
        val body = ByteArrayOutputStream()
        fun u32(out: ByteArrayOutputStream, v: Long) = out.write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(v.toInt()).array())
        fun u16(out: ByteArrayOutputStream, v: Int) = out.write(ByteBuffer.allocate(2).order(ByteOrder.LITTLE_ENDIAN).putShort(v.toShort()).array())
        val rateId = when (sig.sampleRate) { 8000 -> 1; 11025 -> 2; 16000 -> 3; 32000 -> 4; 44100 -> 5; 48000 -> 6; else -> 3 }
        u32(body, 0xcafe2580L)
        u32(body, 0) // crc32, filled in below
        u32(body, 0) // size minus header, filled in below
        u32(body, 0x94119c00L)
        u32(body, 0); u32(body, 0); u32(body, 0)
        u32(body, rateId.toLong() shl 27)
        u32(body, 0); u32(body, 0)
        u32(body, sig.samples + (sig.sampleRate * 0.24f).toLong())
        u32(body, ((15 shl 19) + 0x40000).toLong())
        u32(body, 0x40000000L)
        u32(body, 0) // size minus header again
        for ((band, peaks) in sig.bands.withIndex()) {
            if (peaks.isEmpty()) continue
            val pb = ByteArrayOutputStream()
            var pass = 0
            for (p in peaks) {
                if (p.pass - pass >= 255) {
                    pb.write(0xff)
                    u32(pb, p.pass.toLong())
                    pass = p.pass
                }
                pb.write(p.pass - pass)
                u16(pb, p.magnitude)
                u16(pb, p.bin)
                pass = p.pass
            }
            val bytes = pb.toByteArray()
            u32(body, 0x60030040L + band)
            u32(body, bytes.size.toLong())
            body.write(bytes)
            repeat((4 - bytes.size % 4) % 4) { body.write(0) }
        }
        val all = body.toByteArray()
        val bb = ByteBuffer.wrap(all).order(ByteOrder.LITTLE_ENDIAN)
        bb.putInt(8, all.size - 48)
        bb.putInt(48 + 4, all.size - 48)
        val crc = CRC32().apply { update(all, 8, all.size - 8) }.value
        bb.putInt(4, crc.toInt())
        return all
    }

    fun encodeUri(sig: Signature) = "data:audio/vnd.shazam.sig;base64," + Base64.encodeToString(encode(sig), Base64.NO_WRAP)
}

/** An in-place radix-2 FFT (forward, not scaled), enough for the 2048-point fingerprint. */
object Fft {
    fun transform(re: DoubleArray, im: DoubleArray) {
        val n = re.size
        var j = 0
        for (i in 1 until n) {
            var bit = n shr 1
            while (j and bit != 0) { j = j xor bit; bit = bit shr 1 }
            j = j xor bit
            if (i < j) {
                var t = re[i]; re[i] = re[j]; re[j] = t
                t = im[i]; im[i] = im[j]; im[j] = t
            }
        }
        var len = 2
        while (len <= n) {
            val ang = -2 * PI / len
            val wr = cos(ang)
            val wi = sin(ang)
            var i = 0
            while (i < n) {
                var cr = 1.0
                var ci = 0.0
                for (k in 0 until len / 2) {
                    val ur = re[i + k]; val ui = im[i + k]
                    val vr = re[i + k + len / 2] * cr - im[i + k + len / 2] * ci
                    val vi = re[i + k + len / 2] * ci + im[i + k + len / 2] * cr
                    re[i + k] = ur + vr; im[i + k] = ui + vi
                    re[i + k + len / 2] = ur - vr; im[i + k + len / 2] = ui - vi
                    val ncr = cr * wr - ci * wi
                    ci = cr * wi + ci * wr
                    cr = ncr
                }
                i += len
            }
            len = len shl 1
        }
    }
}
