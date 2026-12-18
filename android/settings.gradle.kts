// Plenty Music's Android wrapper: no code of its own beyond the old component names. Android's NativeActivity starts
// the Rust library (built by `cargo ndk` into ../crates/app/jniLibs); plenty-shell's classes do the rest.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "plenty-music"
include(":app")
include(":shell")
project(":shell").projectDir = file("../plenty-core/crates/plenty-shell/android")
// Plenty Core's SMB client (network folders)
include(":shell-smb")
project(":shell-smb").projectDir = file("../plenty-core/crates/plenty-shell/android-smb")
