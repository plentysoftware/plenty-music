# music-checks: success

- commit: 65b45a5288189b9729514fce619b38559307a8c7
- ref: main
- run: https://github.com/plentysoftware/plenty-music/actions/runs/50434454591
- time: 2026-12-19T03:09:52Z

## Errors
```
```
## End of the log
```

> Task :shell-smb:compileDebugKotlin NO-SOURCE
> Task :shell:bundleLibCompileToJarDebug
> Task :shell-smb:compileDebugJavaWithJavac
> Task :shell-smb:generateDebugAssets UP-TO-DATE
> Task :shell-smb:bundleLibCompileToJarDebug
> Task :shell-smb:mergeDebugAssets
> Task :app:compileDebugKotlin NO-SOURCE
> Task :app:compileDebugJavaWithJavac
> Task :app:mergeDebugAssets
> Task :app:compressDebugAssets
> Task :app:generateDebugGlobalSynthetics
> Task :app:compressDebugJavaRes NO-SOURCE
> Task :shell:compressDebugJavaRes NO-SOURCE
> Task :shell-smb:compressDebugJavaRes NO-SOURCE
> Task :app:mergeDebugJavaResource
> Task :app:desugarDebugFileDependencies
> Task :shell-smb:bundleLibRuntimeToDirDebug
> Task :app:checkDebugDuplicateClasses
> Task :shell:writeDebugAarMetadata
> Task :shell:bundleLibRuntimeToDirDebug
> Task :shell-smb:writeDebugAarMetadata
> Task :app:mapDebugSourceSetPaths
> Task :app:checkDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug

> Task :shell:processDebugManifest
/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:108:9-109:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:108 to replace other declarations but no other declaration present

> Task :shell-smb:extractDeepLinksDebug
> Task :shell-smb:processDebugManifest
> Task :app:mergeDebugResources

> Task :app:processDebugMainManifest
/home/runner/work/plenty-music/plenty-music/android/app/src/main/AndroidManifest.xml:25:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.
/home/runner/work/plenty-music/plenty-music/android/app/src/debug/AndroidManifest.xml Warning:
	uses-permission#android.permission.USE_FINGERPRINT was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present

> Task :app:processDebugManifest
> Task :shell:mapDebugSourceSetPaths
> Task :app:mergeLibDexDebug
> Task :app:processDebugManifestForPackage
> Task :shell-smb:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources
> Task :shell-smb:compileDebugLibraryResources
> Task :app:mergeDebugJniLibFolders
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :shell-smb:mergeDebugJniLibFolders
> Task :shell-smb:mergeDebugNativeLibs NO-SOURCE
> Task :app:validateSigningDebug
> Task :shell-smb:copyDebugJniLibsProjectOnly
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :app:mergeDebugNativeLibs

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_music.so. Run with --info option to learn more.

> Task :app:processDebugResources
> Task :app:dexBuilderDebug
> Task :app:mergeProjectDexDebug
> Task :app:mergeExtDexDebug
> Task :app:packageDebug
> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
> Task :app:checkDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run-1797648929534.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-music/plenty-music/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 6m 28s
70 actionable tasks: 70 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
# Music checks: org.plentysoftware.music.debug

- Widget NowPlayingWidget is offered on the home screen.
- Widget ListenWidget is offered on the home screen.
- Android Auto can find Plenty Music's library (MediaBrowserService).
- The WMA file was skipped, not listed.

## Formats

- WAV: plays.
- MP3: plays.
- FLAC: plays.
- AAC (M4A): plays.
- ALAC (M4A): plays.
- Ogg Vorbis: plays.
**Problem:** Opus: didn't play (player state PAUSED).
**Problem:** AC-3: 'Tone AC3' isn't in the library.
**Problem:** Matroska audio: 'Tone MKA' isn't in the library.

## Listen while music plays

**Problem:** Listen didn't stay open (on org.plentysoftware.music.MainActivity now).

## Offline mode

**Problem:** Library's Offline switch wasn't found.

## Pinning

- Pinned the album, and Home shows it.

- No Rust panics in the log.
5 problems
```
