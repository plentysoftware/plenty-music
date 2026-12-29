# household-release: success

- commit: 9f3ac089abc4e78ab7273c883e9cb00f610c4fff
- ref: main
- run: https://github.com/plentysoftware/plenty-music/actions/runs/52526785733
- time: 2026-12-29T13:31:35Z

## Errors
```
```
## End of the log
```
> Task :app:mergeReleaseArtProfile
> Task :app:compileReleaseKotlin NO-SOURCE
> Task :app:compileReleaseJavaWithJavac
> Task :shell:writeReleaseAarMetadata
> Task :app:mapReleaseSourceSetPaths
> Task :app:checkReleaseAarMetadata
> Task :app:compileReleaseNavigationResources
> Task :app:createReleaseCompatibleScreenManifests
> Task :app:extractDeepLinksRelease
> Task :shell:extractDeepLinksRelease
> Task :app:mergeReleaseResources
> Task :shell:mapReleaseSourceSetPaths

> Task :shell:processReleaseManifest
/home/runner/work/plenty-music/plenty-music/.household/plenty-connect/app/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:139:9-140:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:139 to replace other declarations but no other declaration present

> Task :shell:compileReleaseLibraryResources

> Task :app:processReleaseMainManifest
/home/runner/work/plenty-music/plenty-music/.household/plenty-connect/app/android/app/src/main/AndroidManifest.xml:7:86-119 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.

> Task :app:processReleaseManifest
> Task :app:processReleaseManifestForPackage
> Task :shell:bundleLibRuntimeToJarRelease
> Task :app:extractProguardFiles
> Task :app:compressReleaseJavaRes NO-SOURCE
> Task :shell:compressReleaseJavaRes NO-SOURCE
> Task :app:mergeReleaseJavaResource
> Task :app:mergeReleaseStartupProfile
> Task :app:generateReleaseAssets UP-TO-DATE
> Task :shell:generateReleaseAssets UP-TO-DATE
> Task :shell:mergeReleaseAssets
> Task :app:mergeReleaseAssets
> Task :app:compressReleaseAssets
> Task :app:extractReleaseVersionControlInfo
> Task :shell:createFullJarRelease
> Task :shell:extractProguardFiles
> Task :app:processReleaseResources
> Task :shell:generateReleaseLintModel
> Task :app:mergeReleaseGeneratedProguardFiles
> Task :shell:prepareLintJarForPublish
> Task :app:generateReleaseLintVitalReportModel
> Task :shell:checkReleaseAarMetadata
> Task :shell:extractDeepLinksForAarRelease
> Task :shell:extractReleaseAnnotations
> Task :shell:mergeReleaseConsumerProguardFiles
> Task :shell:mergeReleaseJavaResource
> Task :shell:syncReleaseLibJars
> Task :app:expandReleaseArtProfileWildcards
> Task :shell:bundleReleaseLocalLintAar
> Task :shell:lintVitalAnalyzeRelease
> Task :shell:writeReleaseLintModelMetadata
> Task :app:lintVitalAnalyzeRelease
> Task :shell:generateReleaseLintVitalModel
> Task :app:lintVitalReportRelease
> Task :app:lintVitalRelease
> Task :app:collectReleaseDependencies
> Task :app:sdkReleaseDependencyData
> Task :app:writeReleaseAppMetadata
> Task :app:writeReleaseSigningConfigVersions
> Task :shell:stripReleaseDebugSymbols NO-SOURCE
> Task :shell:copyReleaseJniLibsProjectAndLocalJars
> Task :shell:bundleReleaseAar
> Task :shell:mergeReleaseResources
> Task :shell:verifyReleaseResources
> Task :shell:assembleRelease
> Task :app:minifyReleaseWithR8
> Task :app:convertShrunkResourcesToBinaryRelease
> Task :app:compileReleaseArtProfile
> Task :app:optimizeReleaseResources

> Task :app:packageRelease
There are no .so files available to package in the APK for armeabi-v7a.
There are no .so files available to package in the APK for arm64-v8a.

> Task :app:createReleaseApkListingFileRedirect
> Task :app:assembleRelease
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1798550165036.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-music/plenty-music/.household/plenty-connect/app/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 51s
83 actionable tasks: 83 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
- screenshots allowed in org.plentysoftware.music before its first start (su)
Screen: normal, 1080x2400, text 1x (set up by the workflow)

## Plenty Connect app first

- screenshots allowed in org.plentysoftware.connect before its first start (su)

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

- first install, after the Plenty Connect app: {"devices": [["s1:U8M7DV8f8dVNHpoXqrABob0cku0BBVZdirZ5olfOYs0DrgjwPNzkrpeRzlHrWp7GSmIq2Fk3", "dev_tXAEIi_b.", "on", null]], "records": {}}
- screenshots allowed in org.plentysoftware.music before its first start (su)
- uninstalled and installed again: {"devices": [["s1:U8M7DV8f8dVNHpoXqrABob0cku0BBVZdirZ5olfOYs0DrgjwPNzkrpeRzlHrWp7GSmIq2Fk3", "dev_tXAEIi_b.", "removed", "dev_qWQuASG9XBX1"], ["s1:U8M7DV8f8dVNHpoXqrABob0cku0BBVZdirZ5olfOYs0DrgjwPNzkrpeRzlHrWp7GSmIq2Fk3", "dev_qWQuASG9.", "on", null]], "records": {}}
- left and joined again: {"devices": [["s1:U8M7DV8f8dVNHpoXqrABob0cku0BBVZdirZ5olfOYs0DrgjwPNzkrpeRzlHrWp7GSmIq2Fk3", "dev_tXAEIi_b.", "removed", "dev_qWQuASG9XBX1"], ["s1:U8M7DV8f8dVNHpoXqrABob0cku0BBVZdirZ5olfOYs0DrgjwPNzkrpeRzlHrWp7GSmIq2Fk3", "dev_qWQuASG9.", "on", null], ["s1:U8M7DV8f8dVNHpoXqrABob0cku0BBVZdirZ5olfOYs0DrgjwPNzkrpeRzlHrWp7GSmIq2Fk3", "dev_Z4hujIkk.", "on", null]], "records": {}}
2 problems
```
