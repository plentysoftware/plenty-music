# household-rust-release: failure

- commit: eb3373bc67070a2efb2ce202a3af4144d2fe518a
- ref: rust
- run: https://github.com/plentysoftware/plenty-music/actions/runs/50373561804
- time: 2026-12-18T19:45:25Z

## Errors
```
/home/runner/work/plenty-music/plenty-music/android/app/src/main/java/org/plentysoftware/music/WakePickActivity.java:4: error: cannot access MediaBrowserServiceCompat
public class WakePickActivity extends org.plentysoftware.shell.PlentyPlaying.WakePick {}
       ^
  class file for androidx.media.MediaBrowserServiceCompat not found
1 error
--
FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:compileReleaseJavaWithJavac' (registered by plugin 'com.android.internal.application').
> Compilation failed; see the compiler output below.
  /home/runner/work/plenty-music/plenty-music/android/app/src/main/java/org/plentysoftware/music/WakePickActivity.java:4: error: cannot access MediaBrowserServiceCompat
  public class WakePickActivity extends org.plentysoftware.shell.PlentyPlaying.WakePick {}
         ^
    class file for androidx.media.MediaBrowserServiceCompat not found
  1 error
```
## End of the log
```
   Compiling jiff v0.2.46
warning: i-slint-backend-android-activity@1.20.0: ANDROID_BUILD_TOOLS_VERSION environment variable is not set, using '37.0.0'.
   Compiling plenty-sync v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-sync)
   Compiling plenty-store v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-store)
   Compiling plenty-backup v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-backup)
   Compiling slint-build v1.20.0 (/home/runner/work/plenty-music/slint/api/rs/build)
   Compiling quick-xml v0.37.5
   Compiling music v0.22.0 (/home/runner/work/plenty-music/plenty-music/crates/music)
   Compiling plenty-music v0.22.0 (/home/runner/work/plenty-music/plenty-music/crates/app)
   Compiling plenty-shell v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-shell)
   Compiling plenty-player v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-player)
   Compiling slint-macros v1.20.0 (/home/runner/work/plenty-music/slint/api/rs/macros)
   Compiling music-logic v0.22.0 (/home/runner/work/plenty-music/plenty-music/crates/logic)
   Compiling slint v1.20.0 (/home/runner/work/plenty-music/slint/api/rs/slint)
warning: plenty-music@0.22.0: The property 'rotation-angle' has been deprecated: Please use 'transform-rotation' instead
warning: plenty-music@0.22.0:     --> /home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-ui/ui/plenty.slint:6304:175
warning: plenty-music@0.22.0:      |
warning: plenty-music@0.22.0: 6304 | ...px; height: 16px; y: (parent.height - self.height) / 2; rotation-angle: 90deg; accessible-role: none; }
warning: plenty-music@0.22.0:      |                                                            ^^^^^^^^^^^^^^
warning: plenty-music@0.22.0:      |
warning: plenty-music@0.22.0: The property 'viewport-height' has been deprecated: Please use 'content-height' instead
warning: plenty-music@0.22.0:     --> /home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-ui/ui/plenty.slint:6377:13
warning: plenty-music@0.22.0:      |
warning: plenty-music@0.22.0: 6377 |             viewport-height: rows.preferred-height;
warning: plenty-music@0.22.0:      |             ^^^^^^^^^^^^^^^
    Finished `release` profile [optimized] target(s) in 4m 05s
     Copying libraries to /home/runner/work/plenty-music/plenty-music/crates/app/jniLibs

> Task :app:preBuild
> Task :app:preReleaseBuild
> Task :app:mergeReleaseJniLibFolders
> Task :shell:preBuild UP-TO-DATE
> Task :shell:preReleaseBuild UP-TO-DATE
> Task :shell:mergeReleaseJniLibFolders
> Task :shell:mergeReleaseNativeLibs NO-SOURCE
> Task :shell-smb:preBuild UP-TO-DATE
> Task :shell-smb:preReleaseBuild UP-TO-DATE
> Task :shell:copyReleaseJniLibsProjectOnly
> Task :shell-smb:mergeReleaseJniLibFolders
> Task :shell-smb:mergeReleaseNativeLibs NO-SOURCE
> Task :shell-smb:copyReleaseJniLibsProjectOnly
> Task :shell:generateReleaseResources
> Task :app:mergeReleaseNativeLibs
> Task :shell:packageReleaseResources
> Task :shell:processReleaseNavigationResources

> Task :app:stripReleaseDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_music.so. Run with --info option to learn more.

> Task :shell-smb:generateReleaseResources
> Task :shell:javaPreCompileRelease
> Task :app:extractReleaseNativeSymbolTables
> Task :shell-smb:packageReleaseResources
> Task :app:mergeReleaseNativeDebugMetadata NO-SOURCE
> Task :shell-smb:processReleaseNavigationResources
> Task :shell-smb:javaPreCompileRelease
> Task :shell-smb:parseReleaseLocalResources
> Task :shell:parseReleaseLocalResources
> Task :app:generateReleaseResources
> Task :app:checkReleaseDuplicateClasses
> Task :shell:generateReleaseRFile
> Task :shell-smb:generateReleaseRFile
> Task :app:packageReleaseResources
> Task :shell:compileReleaseKotlin NO-SOURCE

> Task :shell:compileReleaseJavaWithJavac
Note: Some input files use or override a deprecated API.
Note: Recompile with -Xlint:deprecation for details.

> Task :shell:mergeReleaseGeneratedProguardFiles
> Task :shell:exportReleaseConsumerProguardFiles
> Task :shell-smb:compileReleaseKotlin NO-SOURCE
> Task :shell-smb:compileReleaseJavaWithJavac
> Task :shell-smb:mergeReleaseGeneratedProguardFiles
> Task :shell-smb:exportReleaseConsumerProguardFiles
> Task :app:processReleaseNavigationResources
> Task :app:javaPreCompileRelease
> Task :shell:prepareReleaseArtProfile
> Task :shell-smb:prepareReleaseArtProfile
> Task :app:parseReleaseLocalResources
> Task :shell-smb:bundleLibCompileToJarRelease
> Task :shell:bundleLibCompileToJarRelease
> Task :app:mergeReleaseArtProfile
> Task :app:generateReleaseRFile
> Task :shell:writeReleaseAarMetadata
> Task :app:compileReleaseKotlin NO-SOURCE

> Task :app:compileReleaseJavaWithJavac FAILED
/home/runner/work/plenty-music/plenty-music/android/app/src/main/java/org/plentysoftware/music/WakePickActivity.java:4: error: cannot access MediaBrowserServiceCompat
public class WakePickActivity extends org.plentysoftware.shell.PlentyPlaying.WakePick {}
       ^
  class file for androidx.media.MediaBrowserServiceCompat not found
1 error
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_2-1797622787161.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-music/plenty-music/android/build/reports/problems/problems-report.html

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:compileReleaseJavaWithJavac' (registered by plugin 'com.android.internal.application').
> Compilation failed; see the compiler output below.
  /home/runner/work/plenty-music/plenty-music/android/app/src/main/java/org/plentysoftware/music/WakePickActivity.java:4: error: cannot access MediaBrowserServiceCompat
  public class WakePickActivity extends org.plentysoftware.shell.PlentyPlaying.WakePick {}
         ^
    class file for androidx.media.MediaBrowserServiceCompat not found
  1 error

* Try:
> Check your code and dependencies to fix the compilation error(s)
> Run with --scan to get full insights from a Build Scan (powered by Develocity).

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD FAILED in 5m 11s
41 actionable tasks: 41 executed
```
