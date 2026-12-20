//! Sync with another device (0.20.4's `MusicPhoneSync`): the collections `musicsources`, `musicpins` and `settings`,
//! end to end between the person's own paired devices. Sources go with their sign-ins; "On this phone" never goes;
//! the same server and user on both is one source. Each speaker's sound rides in the settings record as
//! `musicSpeakers`. And Android Auto's browse ids (handover §8.7), which must stay as they are.

use serde_json::{Map, Value};

use crate::json::{self, Obj};
use crate::model::{self, Account};
use crate::prefs::{self, Pin};

/// Sources.
pub const SOURCES: &str = "musicsources";
/// Pins.
pub const PINS: &str = "musicpins";
/// Settings.
pub const SETTINGS: &str = "settings";
/// The one pins record's id.
pub const PINS_ID: &str = "pins";

/// A source as it goes to the other device: everything, sign-in included (opened from this phone's lock).
pub fn source_data(a: &Account) -> Obj {
    a.to_json()
}

/// A source from the other device (as `id` here, or its own id), or None if it isn't one this phone can use.
pub fn source_from(data: &Obj, id: &str) -> Option<Account> {
    let mut a = Account::from_json(data);
    if !model::KINDS.contains(&a.kind.as_str()) || a.kind == "local" {
        return None;
    }
    if a.address().is_empty()
        || a.url.chars().count() > 2000
        || a.away_url.chars().count() > 2000
        || a.name.chars().count() > 200
    {
        return None;
    }
    if !id.trim().is_empty() {
        a.id = id.to_string();
    }
    Some(a)
}

/// The same server and user on both devices.
pub fn same_source(a: &Account, b: &Account) -> bool {
    let t = |s: &str| s.trim_end_matches('/').to_lowercase();
    a.kind == b.kind
        && a.user.to_lowercase() == b.user.to_lowercase()
        && ((!a.url.trim().is_empty() && t(&a.url) == t(&b.url))
            || (!a.away_url.trim().is_empty() && t(&a.away_url) == t(&b.away_url)))
}

/// Merges a source that came in with this phone's own copy: a sign-in that didn't come keeps this phone's.
pub fn merge_source(incoming: Account, here: Option<&Account>, id: String) -> Account {
    let keep = |new: String, old: Option<&String>| {
        if new.is_empty() {
            old.cloned().unwrap_or_default()
        } else {
            new
        }
    };
    Account {
        id,
        token: keep(incoming.token.clone(), here.map(|h| &h.token)),
        password: keep(incoming.password.clone(), here.map(|h| &h.password)),
        user_id: keep(incoming.user_id.clone(), here.map(|h| &h.user_id)),
        ..incoming
    }
}

/// The pins record.
pub fn pins_record(pins: &[Pin]) -> Obj {
    let mut o = Map::new();
    o.insert(
        "pins".into(),
        Value::Array(pins.iter().map(|p| Value::Object(p.to_json())).collect()),
    );
    o
}

/// Pins from the record (None when it isn't one).
pub fn pins_from_record(o: &Obj) -> Option<Vec<Pin>> {
    match o.get("pins") {
        Some(Value::Array(a)) => Some(prefs::pins_from(&json::text(&Value::Array(a.clone())))),
        _ => None,
    }
}

/// Adds each speaker's sound to the settings record (`musicSpeakers`, sorted by key).
pub fn with_speakers(mut settings: Obj, eq: &[(String, String)]) -> Obj {
    if eq.is_empty() {
        return settings;
    }
    let mut sorted: Vec<&(String, String)> = eq.iter().collect();
    sorted.sort();
    let mut m = Map::new();
    for (k, v) in sorted {
        m.insert(k.clone(), Value::String(v.clone()));
    }
    settings.insert("musicSpeakers".into(), Value::Object(m));
    settings
}

/// Each speaker's sound from the other device: only checked values, at most 200.
pub fn speakers_from(o: &Obj) -> Vec<(String, String)> {
    json::o(o, "musicSpeakers")
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .filter(|(k, v)| {
                    prefs::setting_allowed(k)
                        && prefs::PER_OUTPUT.iter().any(|p| k.starts_with(p))
                        && prefs::speaker_value_ok(k, v)
                })
                .take(200)
                .collect()
        })
        .unwrap_or_default()
}

// ------------------------------------------------------------------ Android Auto

/// A place in Android Auto's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoId {
    /// The top.
    Root,
    /// Home.
    Home,
    /// Playlists.
    Playlists,
    /// Albums.
    Albums,
    /// Artists.
    Artists,
    /// Downloads.
    Downloads,
    /// Liked songs.
    Liked,
    /// Recently played.
    Recent,
    /// Shuffle everything.
    Mix,
    /// A pin: kind, source, id.
    Pin(String, String, String),
    /// An album (its key).
    Album(String),
    /// An artist (its key).
    Artist(String),
    /// A playlist (its key).
    Playlist(String),
}

/// The tree's root id.
pub const AUTO_ROOT: &str = "root";

impl AutoId {
    /// Reads an id.
    pub fn parse(id: &str) -> Option<AutoId> {
        Some(match id {
            AUTO_ROOT => AutoId::Root,
            "home" => AutoId::Home,
            "playlists" => AutoId::Playlists,
            "albums" => AutoId::Albums,
            "artists" => AutoId::Artists,
            "downloads" => AutoId::Downloads,
            "liked" => AutoId::Liked,
            "recent" => AutoId::Recent,
            "mix" => AutoId::Mix,
            _ => {
                if let Some(r) = id.strip_prefix("pin:") {
                    let mut p = r.splitn(3, ':');
                    AutoId::Pin(
                        p.next()?.into(),
                        p.next().unwrap_or("").into(),
                        p.next().unwrap_or("").into(),
                    )
                } else if let Some(k) = id.strip_prefix("al:") {
                    AutoId::Album(k.into())
                } else if let Some(k) = id.strip_prefix("ar:") {
                    AutoId::Artist(k.into())
                } else {
                    let k = id.strip_prefix("pl:")?;
                    AutoId::Playlist(k.into())
                }
            }
        })
    }
    /// The id.
    pub fn id(&self) -> String {
        match self {
            AutoId::Root => AUTO_ROOT.into(),
            AutoId::Home => "home".into(),
            AutoId::Playlists => "playlists".into(),
            AutoId::Albums => "albums".into(),
            AutoId::Artists => "artists".into(),
            AutoId::Downloads => "downloads".into(),
            AutoId::Liked => "liked".into(),
            AutoId::Recent => "recent".into(),
            AutoId::Mix => "mix".into(),
            AutoId::Pin(k, s, i) => format!("pin:{k}:{s}:{i}"),
            AutoId::Album(k) => format!("al:{k}"),
            AutoId::Artist(k) => format!("ar:{k}"),
            AutoId::Playlist(k) => format!("pl:{k}"),
        }
    }
    /// Where the queue came from, for Now playing.
    pub fn from_label(&self) -> &'static str {
        match self {
            AutoId::Liked => "Liked songs",
            AutoId::Recent => "Recently played",
            AutoId::Mix => "Everything",
            AutoId::Downloads => "Downloads",
            AutoId::Album(_) => "Album",
            AutoId::Playlist(_) => "Playlist",
            _ => "",
        }
    }
}

/// The top of the tree: Home, Playlists (not offline), Albums, Artists, Downloads.
pub fn auto_top(offline: bool) -> Vec<(AutoId, &'static str)> {
    let mut v = vec![(AutoId::Home, "Home")];
    if !offline {
        v.push((AutoId::Playlists, "Playlists"));
    }
    v.extend([
        (AutoId::Albums, "Albums"),
        (AutoId::Artists, "Artists"),
        (AutoId::Downloads, "Downloads"),
    ]);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_go_with_their_sign_in() {
        let a = Account {
            id: "id1".into(),
            kind: "jellyfin".into(),
            name: "Home".into(),
            url: "https://jf.example.com".into(),
            user: "declan".into(),
            token: "t0k".into(),
            user_id: "u1".into(),
            enabled: true,
            ..Account::default()
        };
        let d = source_data(&a);
        assert_eq!(source_from(&d, "").unwrap(), a);
        assert_eq!(source_from(&d, "here").unwrap().id, "here");
        assert!(source_from(&source_data(&Account::local()), "").is_none());
        assert!(source_from(
            &source_data(&Account {
                kind: "ftp".into(),
                ..a.clone()
            }),
            ""
        )
        .is_none());
    }

    #[test]
    fn the_same_server_is_one_source() {
        let a = Account {
            kind: "jellyfin".into(),
            url: "https://jf.example.com/".into(),
            user: "Declan".into(),
            ..Account::default()
        };
        assert!(same_source(
            &a,
            &Account {
                url: "https://JF.example.com".into(),
                user: "declan".into(),
                ..a.clone()
            }
        ));
        assert!(!same_source(
            &a,
            &Account {
                user: "emily".into(),
                ..a.clone()
            }
        ));
        assert!(!same_source(
            &a,
            &Account {
                kind: "emby".into(),
                ..a.clone()
            }
        ));
        // two sources with only an away address each are the same only when those addresses are
        let away = |u: &str| Account {
            url: String::new(),
            away_url: u.into(),
            ..a.clone()
        };
        assert!(same_source(
            &away("https://music.example.com"),
            &away("https://music.example.com/")
        ));
        assert!(!same_source(
            &away("https://music.example.com"),
            &away("https://other.example.com")
        ));
        let here = Account {
            token: "mine".into(),
            ..a.clone()
        };
        assert_eq!(
            merge_source(a.clone(), Some(&here), "z".into()).token,
            "mine"
        );
    }

    #[test]
    fn speakers_checked() {
        let s = with_speakers(
            Map::new(),
            &[
                ("eq_preset_Car".into(), "Car".into()),
                ("eq_custom_Car".into(), "99".into()),
            ],
        );
        assert_eq!(
            speakers_from(&s),
            vec![("eq_preset_Car".to_string(), "Car".to_string())]
        );
    }

    #[test]
    fn auto_ids_stay() {
        for id in [
            "home",
            "playlists",
            "albums",
            "artists",
            "downloads",
            "liked",
            "recent",
            "mix",
            "pin:album:src:id",
            "al:a|1",
            "ar:a|2",
            "pl:a|3",
            "root",
        ] {
            assert_eq!(AutoId::parse(id).unwrap().id(), id);
        }
        assert_eq!(
            AutoId::parse("pin:liked::").unwrap(),
            AutoId::Pin("liked".into(), "".into(), "".into())
        );
        assert!(AutoId::parse("nope").is_none());
        assert_eq!(auto_top(true).len(), 4);
    }
}
