package org.plentysoftware.music

/**
 * Which kinds of audio file the phone plays itself, and which need a server to convert them first.
 *
 * The phone plays: MP3, AAC/M4A (and ALAC inside M4A), FLAC, Ogg Vorbis, Opus, WAV, Matroska/WebM audio, AMR,
 * AC-3, E-AC-3, DTS and TrueHD (the last ones through the FFmpeg decoder). Formats with no player for their file
 * type on Android (WMA, APE, WavPack, AIFF, DSD and a few more) play through Jellyfin, Emby or Navidrome, which
 * convert them on the fly without losing quality (to FLAC).
 */
object Formats {
    val PHONE = setOf(
        "mp3", "mp2", "m4a", "m4b", "mp4", "aac", "adts", "flac", "ogg", "oga", "opus", "wav", "mka", "webm", "weba",
        "amr", "3gp", "ac3", "eac3", "ec3", "ts",
    )
    val SERVER_ONLY = setOf("wma", "asf", "ape", "wv", "aiff", "aif", "aifc", "dsf", "dff", "tta", "mpc", "caf", "alac", "dts", "tak", "shn", "mid", "midi")
    val ALL = PHONE + SERVER_ONLY

    fun ext(path: String) = path.substringAfterLast('/').substringAfterLast('.', "").lowercase()

    /** A server's container name ("flac", "m4a", "ape"...) or a file name. Unknown means try it. */
    fun phonePlays(containerOrPath: String): Boolean {
        val c = (if ('.' in containerOrPath || '/' in containerOrPath) ext(containerOrPath) else containerOrPath.lowercase())
            .split(',').first().trim()
        return c.isEmpty() || c !in SERVER_ONLY
    }

    /** Shown in Settings › Music sources and Help. */
    const val SUMMARY = "Plays MP3, AAC, ALAC, FLAC, Ogg, Opus, WAV, WebM, AMR, AC-3, E-AC-3, DTS and TrueHD. WMA, APE, WavPack, " +
        "AIFF, DSD (DSF, DFF), TTA, Musepack and TAK play from Jellyfin, Emby and Navidrome, which convert them without losing quality."
}
