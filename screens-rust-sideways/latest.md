# screens-rust-sideways: success

- commit: 746ffd21fb681894c64dbbd3e9a6e9daacfce50a
- ref: rust
- run: https://github.com/plentysoftware/plenty-music/actions/runs/50074631090
- time: 2026-12-17T14:50:07Z

## Errors
```
```
## End of the log
```
> Task :app:mapDebugSourceSetPaths
> Task :app:checkDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeDebugResources
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:79:9-80:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:79 to replace other declarations but no other declaration present

> Task :app:mergeDebugJniLibFolders

> Task :app:processDebugMainManifest
/home/runner/work/plenty-music/plenty-music/android/app/src/main/AndroidManifest.xml:25:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.
/home/runner/work/plenty-music/plenty-music/android/app/src/debug/AndroidManifest.xml Warning:
	uses-permission#android.permission.USE_FINGERPRINT was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present

> Task :app:processDebugManifest
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:processDebugManifestForPackage
> Task :app:mergeDebugNativeLibs
> Task :app:processDebugResources

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_music.so. Run with --info option to learn more.

> Task :app:dexBuilderDebug
> Task :app:mergeProjectDexDebug
> Task :app:mergeExtDexDebug
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :app:mergeLibDexDebug
> Task :app:packageDebug
> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
> Task :app:checkDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run-1797517350176.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-music/plenty-music/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 5m 27s
53 actionable tasks: 53 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
Screen: sideways, 2400x1080, text 1x

## light

- test data from tools/screens_seed.sh: added
- Settings > Plenty Connect: opened a new screen
- Settings > Plenty Connect > Scan the QR code: opened a dialog
- Settings > Plenty Connect > Paste a join link: changed something on the page
- Settings > Other ways to sync: opened a new screen
- Settings > Other ways to sync > Sync with another device, Off: opened a new screen
- Settings > Your data: opened a new screen
- Settings > Your data > Choose what to export: changed something on the page
- Settings > Music sources: opened a new screen
- Settings > Music sources > On this phone, 0 songs: changed something on the page
- Settings > Music sources > Add a source: opened a new screen
- Settings > Music sources > Merge duplicates: changed something on the page
- Settings > Music sources > Refresh every source now: changed something on the page
- Settings > Listen: opened a new screen
- Settings > Listen > More: changed something on the page
- Settings > Listen > Tap to listen: changed something on the page
- Settings > Add a music source: opened a new screen
- Settings > Add a music source > Jellyfin: **nothing happened**
- Settings > Add a music source > Emby: changed something on the page
- Settings > Add a music source > Navidrome / Subsonic: changed something on the page
- Settings > Add a music source > WebDAV folder: changed something on the page
- Settings > Add a music source > Network folder (SMB): changed something on the page
- Settings > Add a music source > Save: changed something on the page
- Settings > Add a music source > On this phone: changed something on the page
- Settings > Use the songs on this phone: changed something on the page
- Settings > Home: changed something on the page
- Settings > Search: changed something on the page
- Settings > Library: opened a new screen
- Settings > Library > Sort: changed something on the page
- Settings > Library > Listen: opened a new screen
- Settings > Library > More: changed something on the page
- Settings > Library > Settings: opened a new screen
- Settings > Library > Playlists: **nothing happened**
- Settings > Library > Downloads: changed something on the page
- Settings > Library > Albums: changed something on the page
- Settings > Library > Artists: changed something on the page
- Settings > Library > Songs: changed something on the page
- Settings > Library > Genres: changed something on the page
- Settings > Library > Home: opened a new screen

## dark (true black)

- test data from tools/screens_seed.sh: added
- Settings > Plenty Connect: opened a new screen
- Settings > Other ways to sync: opened a new screen
- Settings > Your data: opened a new screen
- Settings > Music sources: opened a new screen
- Settings > Listen: opened a new screen
- Settings > Add a music source: opened a new screen
- Settings > Use the songs on this phone: changed something on the page
- Settings > Home: changed something on the page
- Settings > Search: changed something on the page
- Settings > Library: opened a new screen
- Settings > Discover: opened a new screen

## The icon on the home screen

4 problems
```
