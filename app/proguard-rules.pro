-keep class org.plentysoftware.music.** { *; }
# SMB (smbj) and its optional parts
-dontwarn org.slf4j.**
-dontwarn org.bouncycastle.**
-dontwarn javax.el.**
-dontwarn org.ietf.jgss.**
-dontwarn net.engio.mbassy.**
-keep class com.hierynomus.** { *; }
-keep class net.engio.mbassy.** { *; }
# The FFmpeg audio decoder is found by name at run time
-keep class androidx.media3.decoder.ffmpeg.** { *; }
