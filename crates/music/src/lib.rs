//! Plenty Music's engine (design handover 1.0.0): everything that's facts and rules, with no phone and no network.
//! The app logic (`crates/logic`) keeps things in Plenty Core's store and sends the requests made here.
//!
//! - [`json`], [`model`]: 0.20.4's shapes, read leniently and written byte for byte.
//! - [`prefs`]: every setting with its default and rule, secrets, this phone's own, protected switches, Home, pins.
//! - [`takeover`]: everything 0.20.4 left, read once.
//! - [`sources`]: Jellyfin, Emby, Subsonic/Navidrome and WebDAV as requests and answers.
//! - [`library`], [`matching`], [`formats`]: one library from every source, the same song once, what plays.
//! - [`plays`], [`downloads`], [`queue`]: the play log and story, downloads and smart downloads, the queue.
//! - [`listen`], [`fingerprint`]: Listen's finds, song finders and our own fingerprint.
//! - [`playlists`]: playlist files in and out.
//! - [`carry`], [`connect`]: Carry on, lyrics, share links; Plenty Connect's music parts.
//! - [`export`], [`devices`]: the app's own file; Sync with another device and Android Auto's ids.
//! - [`playon`], [`jam`]: Play on (Music Assistant, DLNA) and Jam's guests, as requests and answers.
//! - [`words`]: Music's words.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod carry;
pub mod connect;
pub mod devices;
pub mod downloads;
pub mod export;
pub mod fingerprint;
pub mod formats;
pub mod jam;
pub mod json;
pub mod library;
pub mod listen;
pub mod matching;
pub mod model;
pub mod playlists;
pub mod playon;
pub mod plays;
pub mod prefs;
pub mod queue;
pub mod sources;
pub mod takeover;
pub mod words;
