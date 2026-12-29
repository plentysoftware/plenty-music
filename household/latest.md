# household: success

- commit: 9f3ac089abc4e78ab7273c883e9cb00f610c4fff
- ref: main
- run: https://github.com/plentysoftware/plenty-music/actions/runs/52526785733
- time: 2026-12-29T13:30:37Z

## Errors
```
```
## End of the log
```

> Task :shell:compileDebugJavaWithJavac
Note: Some input files use or override a deprecated API.
Note: Recompile with -Xlint:deprecation for details.

> Task :app:generateDebugAssets UP-TO-DATE
> Task :shell:generateDebugAssets UP-TO-DATE
> Task :shell:mergeDebugAssets
> Task :shell:bundleLibCompileToJarDebug
> Task :app:mergeDebugAssets
> Task :app:compileDebugKotlin NO-SOURCE
> Task :app:compileDebugJavaWithJavac
> Task :app:compressDebugAssets
> Task :app:generateDebugGlobalSynthetics
> Task :app:compressDebugJavaRes NO-SOURCE
> Task :shell:compressDebugJavaRes NO-SOURCE
> Task :app:mergeDebugJavaResource
> Task :app:desugarDebugFileDependencies
> Task :app:checkDebugDuplicateClasses
> Task :shell:bundleLibRuntimeToDirDebug
> Task :app:mergeExtDexDebug
> Task :shell:writeDebugAarMetadata
> Task :app:mergeLibDexDebug
> Task :app:checkDebugAarMetadata
> Task :app:mapDebugSourceSetPaths
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeDebugResources
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-music/plenty-music/.household/plenty-connect/app/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:139:9-140:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:139 to replace other declarations but no other declaration present

> Task :app:mergeDebugJniLibFolders

> Task :app:processDebugMainManifest
/home/runner/work/plenty-music/plenty-music/.household/plenty-connect/app/android/app/src/main/AndroidManifest.xml:7:86-119 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.

> Task :app:processDebugManifest
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:processDebugManifestForPackage
> Task :app:mergeDebugNativeLibs

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_connect.so. Run with --info option to learn more.

> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :shell:checkDebugAarMetadata
> Task :shell:stripDebugDebugSymbols NO-SOURCE
> Task :shell:copyDebugJniLibsProjectAndLocalJars
> Task :app:processDebugResources
> Task :shell:extractDebugAnnotations
> Task :app:dexBuilderDebug
> Task :shell:extractDeepLinksForAarDebug
> Task :shell:mergeDebugGeneratedProguardFiles
> Task :shell:mergeDebugConsumerProguardFiles
> Task :shell:prepareDebugArtProfile
> Task :app:mergeProjectDexDebug
> Task :shell:prepareLintJarForPublish
> Task :shell:mergeDebugJavaResource
> Task :shell:syncDebugLibJars
> Task :shell:bundleDebugAar
> Task :shell:assembleDebug

> Task :app:packageDebug
There are no .so files available to package in the APK for armeabi-v7a.
There are no .so files available to package in the APK for arm64-v8a.

> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1798550112935.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-music/plenty-music/.household/plenty-connect/app/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 21s
63 actionable tasks: 63 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
- screenshots allowed in org.plentysoftware.music.debug before its first start (run-as)
Screen: normal, 1080x2400, text 1x (set up by the workflow)

## Plenty Connect app first

- screenshots allowed in org.plentysoftware.connect.debug before its first start (run-as)

## light

- light: tab Library: opened Liked songs
- Settings > Plenty Connect: opened a new screen
- Settings > Plenty Connect > Sync now: changed something on the page
- Settings > Plenty Connect > Sync in the background, Every 15 minutes: opened a new screen
- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Every 15 minutes: changed something on the page
- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Every 30 minutes: changed something on the page
- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Sync now, Synced: changed something on the page
- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Encrypted link, On: changed something on the page
- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Songs you found with Listen, and music requests: changed something on the page
- Settings > Plenty Connect > Sync in the background, Every 15 minutes > What's playing, so another device of yours can carry on: changed something on the page

## Scenarios (checked on the server)

- first install, after the Plenty Connect app: {"devices": [["s1:ncrKXryT8u3TWPriMYgNSMtX3IyWlCp5Uh3ZUrfy9PuhYAMfa3T_TaTO7DZK94z4Rbinkm9H", "dev_2VJ4V0uf.", "on", null]], "records": {}}
- screenshots allowed in org.plentysoftware.music.debug before its first start (run-as)
- uninstalled and installed again: {"devices": [["s1:ncrKXryT8u3TWPriMYgNSMtX3IyWlCp5Uh3ZUrfy9PuhYAMfa3T_TaTO7DZK94z4Rbinkm9H", "dev_2VJ4V0uf.", "removed", "dev_aZTrZLmqd56c"], ["s1:ncrKXryT8u3TWPriMYgNSMtX3IyWlCp5Uh3ZUrfy9PuhYAMfa3T_TaTO7DZK94z4Rbinkm9H", "dev_aZTrZLmq.", "on", null]], "records": {}}
- left and joined again: {"devices": [["s1:ncrKXryT8u3TWPriMYgNSMtX3IyWlCp5Uh3ZUrfy9PuhYAMfa3T_TaTO7DZK94z4Rbinkm9H", "dev_2VJ4V0uf.", "removed", "dev_aZTrZLmqd56c"], ["s1:ncrKXryT8u3TWPriMYgNSMtX3IyWlCp5Uh3ZUrfy9PuhYAMfa3T_TaTO7DZK94z4Rbinkm9H", "dev_aZTrZLmq.", "on", null], ["s1:ncrKXryT8u3TWPriMYgNSMtX3IyWlCp5Uh3ZUrfy9PuhYAMfa3T_TaTO7DZK94z4Rbinkm9H", "dev_-y7wkhlj.", "on", null]], "records": {}}
2 problems
```
