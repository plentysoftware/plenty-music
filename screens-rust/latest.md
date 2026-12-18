# screens-rust: failure

- commit: eb3373bc67070a2efb2ce202a3af4144d2fe518a
- ref: rust
- run: https://github.com/plentysoftware/plenty-music/actions/runs/50373561167
- time: 2026-12-18T19:41:54Z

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
Execution failed for task ':app:compileDebugJavaWithJavac' (registered by plugin 'com.android.internal.application').
> Compilation failed; see the compiler output below.
  /home/runner/work/plenty-music/plenty-music/android/app/src/main/java/org/plentysoftware/music/WakePickActivity.java:4: error: cannot access MediaBrowserServiceCompat
  public class WakePickActivity extends org.plentysoftware.shell.PlentyPlaying.WakePick {}
         ^
    class file for androidx.media.MediaBrowserServiceCompat not found
  1 error
```
## End of the log
```
   Compiling ecb v0.2.1
   Compiling cbc v0.2.1
   Compiling md-5 v0.11.0
   Compiling weezl v0.2.1
   Compiling rangemap v1.9.0
   Compiling lopdf v0.48.0
   Compiling ureq v3.6.0
   Compiling i-slint-renderer-skia v1.20.0 (/home/runner/work/plenty-music/slint/internal/renderers/skia)
   Compiling accesskit_android v0.9.1 (/home/runner/work/plenty-music/plenty-music/plenty-core/vendor/accesskit_android-0.9.1)
   Compiling plenty-audio v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-audio)
   Compiling age v0.13.0
   Compiling plenty-pdf v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-pdf)
   Compiling i-slint-backend-android-activity v1.20.0 (/home/runner/work/plenty-music/slint/internal/backends/android-activity)
   Compiling i-slint-backend-selector v1.20.0 (/home/runner/work/plenty-music/slint/internal/backends/selector)
   Compiling plenty-protocol v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-protocol)
   Compiling plenty-photo v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-photo)
   Compiling plenty-privacy v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-privacy)
   Compiling plenty-ui v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-ui)
   Compiling plenty-sync v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-sync)
warning: i-slint-backend-android-activity@1.20.0: ANDROID_BUILD_TOOLS_VERSION environment variable is not set, using '37.0.0'.
   Compiling plenty-store v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-store)
   Compiling slint-build v1.20.0 (/home/runner/work/plenty-music/slint/api/rs/build)
   Compiling plenty-backup v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-backup)
   Compiling music v0.22.0 (/home/runner/work/plenty-music/plenty-music/crates/music)
   Compiling plenty-music v0.22.0 (/home/runner/work/plenty-music/plenty-music/crates/app)
   Compiling plenty-shell v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-shell)
   Compiling plenty-player v0.33.0 (/home/runner/work/plenty-music/plenty-music/plenty-core/crates/plenty-player)
   Compiling slint-macros v1.20.0 (/home/runner/work/plenty-music/slint/api/rs/macros)
   Compiling slint v1.20.0 (/home/runner/work/plenty-music/slint/api/rs/slint)
   Compiling music-logic v0.22.0 (/home/runner/work/plenty-music/plenty-music/crates/logic)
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
    Finished `release` profile [optimized] target(s) in 1m 48s
     Copying libraries to /home/runner/work/plenty-music/plenty-music/crates/app/jniLibs
To honour the JVM settings for this build a single-use Daemon process will be forked. For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/gradle_daemon.html#sec:disabling_the_daemon in the Gradle documentation.
Daemon will be stopped at the end of the build 
> Task :app:preBuild UP-TO-DATE
> Task :app:preDebugBuild UP-TO-DATE
> Task :app:mergeDebugNativeDebugMetadata NO-SOURCE
> Task :app:generateDebugResources
> Task :app:packageDebugResources
> Task :shell:preBuild UP-TO-DATE
> Task :shell:preDebugBuild UP-TO-DATE
> Task :shell:processDebugNavigationResources
> Task :shell-smb:preBuild UP-TO-DATE
> Task :shell-smb:preDebugBuild UP-TO-DATE
> Task :shell-smb:processDebugNavigationResources
> Task :app:processDebugNavigationResources
> Task :shell:generateDebugResources
> Task :shell:packageDebugResources
> Task :shell-smb:generateDebugResources
> Task :shell:javaPreCompileDebug
> Task :app:parseDebugLocalResources
> Task :shell:parseDebugLocalResources
> Task :shell-smb:packageDebugResources
> Task :shell-smb:javaPreCompileDebug
> Task :shell-smb:parseDebugLocalResources
> Task :app:javaPreCompileDebug
> Task :app:generateDebugAssets UP-TO-DATE
> Task :shell:generateDebugAssets UP-TO-DATE
> Task :app:generateDebugRFile
> Task :shell:generateDebugRFile
> Task :shell-smb:generateDebugRFile
> Task :shell:mergeDebugAssets
> Task :shell:compileDebugKotlin NO-SOURCE

> Task :shell:compileDebugJavaWithJavac
Note: Some input files use or override a deprecated API.
Note: Recompile with -Xlint:deprecation for details.

> Task :shell-smb:compileDebugKotlin NO-SOURCE
> Task :shell:bundleLibCompileToJarDebug
> Task :shell-smb:compileDebugJavaWithJavac
> Task :shell-smb:generateDebugAssets UP-TO-DATE
> Task :shell-smb:bundleLibCompileToJarDebug
> Task :shell-smb:mergeDebugAssets
> Task :app:compileDebugKotlin NO-SOURCE

> Task :app:compileDebugJavaWithJavac FAILED
/home/runner/work/plenty-music/plenty-music/android/app/src/main/java/org/plentysoftware/music/WakePickActivity.java:4: error: cannot access MediaBrowserServiceCompat
public class WakePickActivity extends org.plentysoftware.shell.PlentyPlaying.WakePick {}
       ^
  class file for androidx.media.MediaBrowserServiceCompat not found
1 error
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1797622886061.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-music/plenty-music/android/build/reports/problems/problems-report.html

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:compileDebugJavaWithJavac' (registered by plugin 'com.android.internal.application').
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

BUILD FAILED in 18s
25 actionable tasks: 25 executed
```
