# music-checks-rust: cancelled

- commit: 4b39878b2b597f21d8f8d0b771bd7559a86f5d8d
- ref: rust
- run: https://github.com/plentysoftware/plenty-music/actions/runs/49677068592
- time: 2026-12-15T23:54:20Z

## Errors
```
```
## End of the log
```
   Compiling jiff-core v0.1.8
   Compiling jiff-tzdb v0.1.10
   Compiling plenty-ui v0.21.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-ui)
   Compiling jiff v0.2.46
   Compiling plenty-sync v0.21.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-sync)
   Compiling plenty-store v0.21.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-store)
   Compiling slint-build v1.20.0 (/home/runner/work/_temp/slint/api/rs/build)
   Compiling unicode-normalization v0.1.26
   Compiling quick-xml v0.37.5
   Compiling typed-path v0.13.0
warning: i-slint-backend-android-activity@1.20.0: ANDROID_BUILD_TOOLS_VERSION environment variable is not set, using '37.0.0'.
   Compiling zip v9.9.0
   Compiling music v0.21.0 (/home/runner/work/plenty-music/plenty-music/crates/music)
   Compiling plenty-music v0.21.0 (/home/runner/work/plenty-music/plenty-music/crates/app)
   Compiling plenty-shell v0.21.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-shell)
   Compiling plenty-player v0.21.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-player)
   Compiling slint-macros v1.20.0 (/home/runner/work/_temp/slint/api/rs/macros)
   Compiling slint v1.20.0 (/home/runner/work/_temp/slint/api/rs/slint)
   Compiling music-logic v0.21.0 (/home/runner/work/plenty-music/plenty-music/crates/logic)
   Compiling plenty-backup v0.21.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-backup)
    Finished `release` profile [optimized] target(s) in 3m 12s
     Copying libraries to /home/runner/work/plenty-music/plenty-music/crates/app/jniLibs

> Task :app:preBuild
> Task :app:preDebugBuild
> Task :app:mergeDebugNativeDebugMetadata NO-SOURCE
> Task :app:generateDebugResources
> Task :app:packageDebugResources
> Task :shell:preBuild UP-TO-DATE
> Task :shell:preDebugBuild UP-TO-DATE
> Task :shell:processDebugNavigationResources
> Task :app:processDebugNavigationResources
> Task :shell:generateDebugResources
> Task :shell:packageDebugResources
> Task :shell:javaPreCompileDebug
> Task :shell:parseDebugLocalResources
> Task :app:generateDebugAssets UP-TO-DATE
> Task :app:parseDebugLocalResources
> Task :app:javaPreCompileDebug
> Task :shell:generateDebugAssets UP-TO-DATE
> Task :shell:mergeDebugAssets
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
> Task :shell:writeDebugAarMetadata
> Task :app:mapDebugSourceSetPaths
> Task :app:checkDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeDebugResources
> Task :shell:mapDebugSourceSetPaths

> Task :shell:processDebugManifest
/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:79:9-80:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:79 to replace other declarations but no other declaration present

> Task :app:mergeLibDexDebug
> Task :shell:compileDebugLibraryResources

> Task :app:processDebugMainManifest
/home/runner/work/plenty-music/plenty-music/android/app/src/main/AndroidManifest.xml:25:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.
/home/runner/work/plenty-music/plenty-music/android/app/src/debug/AndroidManifest.xml Warning:
	uses-permission#android.permission.USE_FINGERPRINT was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present

> Task :app:processDebugManifest
> Task :app:mergeDebugJniLibFolders
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:mergeExtDexDebug
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :app:processDebugManifestForPackage
> Task :app:mergeDebugNativeLibs

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_music.so. Run with --info option to learn more.

> Task :app:processDebugResources
> Task :app:dexBuilderDebug
> Task :app:mergeProjectDexDebug
> Task :app:packageDebug
> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
> Task :app:checkDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run-1797378426587.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-music/plenty-music/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 4m 39s
53 actionable tasks: 53 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
```
