# screens-rust-small-phone: success

- commit: c779777bc1a44407c6c72a411611d97d6421968e
- ref: rust
- run: https://github.com/plentysoftware/plenty-music/actions/runs/49951431113
- time: 2026-12-17T02:09:05Z

## Errors
```
```
## End of the log
```
> Task :app:mapDebugSourceSetPaths
> Task :shell:writeDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:checkDebugAarMetadata
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeDebugResources
> Task :shell:mapDebugSourceSetPaths

> Task :shell:processDebugManifest
/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:79:9-80:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:79 to replace other declarations but no other declaration present

> Task :shell:compileDebugLibraryResources

> Task :app:processDebugMainManifest
/home/runner/work/plenty-music/plenty-music/android/app/src/main/AndroidManifest.xml:25:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.
/home/runner/work/plenty-music/plenty-music/android/app/src/debug/AndroidManifest.xml Warning:
	uses-permission#android.permission.USE_FINGERPRINT was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present

> Task :app:processDebugManifest
> Task :app:mergeDebugJniLibFolders
> Task :app:processDebugManifestForPackage
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:processDebugResources
> Task :app:mergeDebugNativeLibs
> Task :app:dexBuilderDebug
> Task :app:mergeProjectDexDebug

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_music.so. Run with --info option to learn more.

> Task :app:mergeExtDexDebug
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :app:mergeLibDexDebug
> Task :app:packageDebug
> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
> Task :app:checkDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run-1797471393045.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-music/plenty-music/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 4m 1s
53 actionable tasks: 53 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
Screen: small-phone, 720x1280, text 1x

## light

- test data from tools/screens_seed.sh: added
- light: tab Library: opened Liked songs
- Settings > Plenty Connect: opened a new screen
- Settings > Plenty Connect > Scan the QR code: opened a dialog
- Settings > Plenty Connect > Paste a join link: changed something on the page
- Settings > Other ways to sync: opened a new screen
- Settings > Other ways to sync > Sync with another device, Off: opened a new screen
- Settings > Your data: opened a new screen
- Settings > Your data > Choose what to export: changed something on the page
- Settings > Your data > Choose what to import: changed something on the page
- Settings > Your data > Transfer between devices: changed something on the page
- Settings > Backups: opened a new screen
- Settings > Backups > Backup folder, Not chosen: opened another app (com.google.android.documentsui)
- Settings > Backups > How often, Off: changed something on the page
- Settings > Backups > Keep, The newest 7: changed something on the page
- Settings > Backups > Password for backups: changed something on the page
- Settings > Backups > Back up now, Never: changed something on the page
- Settings > Recycle bin: opened a new screen
- Settings > Recycle bin > Use the recycle bin: changed something on the page
- Settings > Music sources: opened a new screen
- Settings > Music sources > On this phone, 0 songs: changed something on the page
- Settings > Music sources > Add a source: opened a new screen
- Settings > Music sources > Merge duplicates: changed something on the page
- Settings > Music sources > Refresh every source now: changed something on the page
- Settings > Sound: changed something on the page
- Settings > Speakers and Music Assistant: opened a new screen
- Settings > Speakers and Music Assistant > Play on a speaker: changed something on the page
- Settings > Speakers and Music Assistant > Use your household's: changed something on the page
- Settings > Speakers and Music Assistant > Address: changed something on the page
- Settings > Speakers and Music Assistant > Token, Not set: changed something on the page
- Settings > Listen: opened a new screen
- Settings > Listen > Plenty Connect: opened a new screen
- Settings > Listen > Other ways to sync: opened a new screen
- Settings > Listen > Your data: opened a new screen
- Settings > Listen > Backups: opened a new screen
- Settings > Listen > Recycle bin: opened a new screen
- Settings > Listen > Music sources: opened a new screen
- Settings > Listen > Sound: changed something on the page
- Settings > Listen > Speakers and Music Assistant: opened a new screen

## dark (true black)

- test data from tools/screens_seed.sh: added
- dark (true black): tab Library: opened Liked songs
- Settings > Plenty Connect: opened a new screen
- Settings > Other ways to sync: opened a new screen
- Settings > Your data: opened a new screen
- Settings > Backups: opened a new screen
- Settings > Recycle bin: opened a new screen
- Settings > Music sources: opened a new screen
- Settings > Sound: changed something on the page
- Settings > Speakers and Music Assistant: opened a new screen
- Settings > Listen: opened a new screen

## The icon on the home screen

2 problems
```
