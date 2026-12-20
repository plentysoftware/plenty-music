//! Plenty Music's app logic, with no screens: what the Slint app (`crates/app`) and the shell's hooks (the media
//! session, background work, Bluetooth) use.
//!
//! - [`phone::Phone`]: everything the logic asks of the phone (the shell on Android, `fake` in tests).
//! - [`keep`]: what's kept. 0.20.4's files stay where they are and in their shapes (the engine writes them byte for
//!   byte), sign-ins stay locked with 0.20.4's own Keystore key; the settings, pins, this phone's state and the bin
//!   move to `files/rust/music-app.json`.
//! - [`takeover`]: 0.20.4's settings and state read once (the old files are only read).
//! - [`net`], [`sources`]: requests to the person's servers (home address first, then away), a source's whole library.
//! - [`player`]: the queue, now playing, the sleep timer, what goes to the media session, Android Auto's tree.
//! - [`views`]: what each main screen shows, in words.
//! - [`listen`]: naming a song with the chosen song finder; the list of finds.
//! - [`connect`]: Plenty Connect's round (finds, requests, Carry on, config).
//! - [`data`]: Export everything and Import.
//! - [`pages`]: Music's own Settings pages.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod connect;
pub mod data;
pub mod devices;
pub mod downloads;
pub mod jam;
pub mod keep;
pub mod listen;
pub mod net;
pub mod pages;
pub mod phone;
pub mod player;
pub mod playlists;
pub mod playon;
pub mod smb;
pub mod sources;
pub mod takeover;
pub mod views;
pub mod widgets;

#[cfg(test)]
pub mod fake;

/// The app colour (handover §3).
pub const BAR: u32 = 0x1D4ED8;
/// The accent.
pub const ACCENT: u32 = 0xFACC15;
/// The app's name in backups and the Keystore key.
pub const APP: &str = "music";
/// The app's ID.
pub const APP_ID: &str = "org.plentysoftware.music";
/// The version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A word: Music's own, else Plenty Core's.
pub fn w(key: &str) -> String {
    if music::words::has(key) {
        music::words::w(key)
    } else {
        plenty_ui::words::word(key).to_string()
    }
}

/// A word with its blanks filled.
pub fn fill(key: &str, args: &[&str]) -> String {
    music::words::fill_text(&w(key), args)
}

/// A counted word.
pub fn count(key: &str, n: i64) -> String {
    music::words::count(key, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_android() {
        let props = include_str!("../../../gradle.properties");
        let name = props
            .lines()
            .find_map(|l| l.strip_prefix("VERSION_NAME="))
            .unwrap()
            .trim();
        assert_eq!(VERSION, name);
    }

    #[test]
    fn settings_card_is_short_and_has_no_full_stop() {
        let app = pages::app();
        assert_eq!(app.name, "Music");
        let d = app.description;
        assert!(!d.trim_end().ends_with('.'), "{d}");
        assert!(!d.contains("Plenty "), "{d}");
    }
}
