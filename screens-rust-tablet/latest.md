# screens-rust-tablet: success

- commit: c779777bc1a44407c6c72a411611d97d6421968e
- ref: rust
- run: https://github.com/plentysoftware/plenty-music/actions/runs/49951431113
- time: 2026-12-17T02:04:13Z

## Errors
```
```
## End of the log
```
> Task :shell:generateDebugRFile
> Task :app:generateDebugRFile
> Task :app:mergeDebugAssets
> Task :shell:compileDebugKotlin NO-SOURCE

> Task :shell:compileDebugJavaWithJavac
Note: Some input files use or override a deprecated API.
Note: Recompile with -Xlint:deprecation for details.

> Task :app:compressDebugAssets
> Task :shell:bundleLibCompileToJarDebug
> Task :app:generateDebugGlobalSynthetics
> Task :app:compileDebugKotlin NO-SOURCE
> Task :app:compileDebugJavaWithJavac
> Task :app:compressDebugJavaRes NO-SOURCE
> Task :shell:compressDebugJavaRes NO-SOURCE
> Task :app:mergeDebugJavaResource
> Task :app:desugarDebugFileDependencies
> Task :app:checkDebugDuplicateClasses
> Task :shell:bundleLibRuntimeToDirDebug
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
Screen: tablet, 1600x2560, text 1x

## light

- test data from tools/screens_seed.sh: added
- Settings > Plenty Connect: opened a new screen
- Settings > Plenty Connect > Scan the QR code: opened a dialog
- Settings > Plenty Connect > Paste a join link: changed something on the page
- Settings > Other ways to sync: opened a new screen
- Settings > Other ways to sync > Sync with another device, Off: opened a new screen
- Settings > Your data: opened a new screen
- Settings > Your data > Choose what to export: changed something on the page
- Settings > Your data > Choose what to import: changed something on the page
- Settings > Your data > Transfer between devices: changed something on the page
- Settings > Your data > What's stored: changed something on the page

## dark (true black)

- test data from tools/screens_seed.sh: added
- Settings > Plenty Connect: opened a new screen
- Settings > Other ways to sync: opened a new screen
- Settings > Your data: opened a new screen
- Settings > Backups: opened a new screen
- Settings > Recycle bin: opened a new screen
- Settings > Music sources: opened a new screen
- Settings > Home and Library: opened a new screen
- Settings > Streaming and downloads: opened a new screen
- Settings > Sound: opened a new screen
- Settings > Speakers and Music Assistant: opened a new screen
- Settings > In the car: opened a new screen
- Settings > Listen: opened a new screen
- Settings > Requests: opened a new screen
- Settings > Notifications: **nothing happened**
- Settings > Permissions: opened another app (com.android.chrome)
- Settings > Make it yours: opened a new screen
- Settings > About: opened another app (com.android.chrome)
- Settings > Plenty Software: opened another app (com.android.chrome)

## The icon on the home screen

3 problems
```
