//! The app's own export (Export everything, Transfer between devices, Backups: 0.20.4's `MusicData`):
//! `plenty-music-YYYY-MM-DD-HHmm.json`, `{"app":"music","version":1,"accounts":[…],"settings":{…},"finds":[…],"plays":[…]}`,
//! readable both ways (old files into the new app, new files into 0.20.4). Sign-ins are in it, opened.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::json::{self, Out};
use crate::listen::Found;
use crate::model::{self, Account};
use crate::plays::Play;
use crate::prefs::{self, Val};

/// What's in a Plenty Music file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bundle {
    /// The sources (never "On this phone"), sign-ins open.
    pub accounts: Vec<Account>,
    /// The settings, each as 0.20.4 writes it ("Boolean:true", "set:a\u{1f}b", secrets open).
    pub settings: BTreeMap<String, String>,
    /// Listen's finds.
    pub finds: Vec<Found>,
    /// The play log.
    pub plays: Vec<Play>,
}

/// One setting as Export everything writes it.
pub fn typed(v: &Val) -> String {
    match v {
        Val::Bool(b) => format!("Boolean:{b}"),
        Val::Int(i) => format!("Int:{i}"),
        Val::Long(i) => format!("Long:{i}"),
        Val::Float(f) => format!("Float:{}", json::float_number(*f)),
        Val::Text(t) => format!("String:{t}"),
        Val::Set(s) => format!(
            "set:{}",
            s.iter().cloned().collect::<Vec<_>>().join("\u{1f}")
        ),
    }
}

/// One setting from a file ("Boolean:true"), as its kind.
pub fn untyped(raw: &str) -> Val {
    let (kind, v) = raw.split_once(':').unwrap_or((raw, ""));
    match kind {
        "set" => Val::Set(
            v.split('\u{1f}')
                .filter(|x| !x.is_empty())
                .map(str::to_string)
                .collect(),
        ),
        "Boolean" => Val::Bool(v == "true"),
        "Int" => v.parse().map(Val::Int).unwrap_or(Val::Text(v.into())),
        "Long" => v.parse().map(Val::Long).unwrap_or(Val::Text(v.into())),
        "Float" => v.parse().map(Val::Float).unwrap_or(Val::Text(v.into())),
        _ => Val::Text(v.into()),
    }
}

/// The settings that go in the file: everything in Music's settings but this phone's own state and settings.
pub fn settings_for_export(all: &BTreeMap<String, Val>) -> BTreeMap<String, String> {
    all.iter()
        .filter(|(k, _)| !prefs::is_state(k) && !prefs::PHONE_ONLY.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), typed(v)))
        .collect()
}

impl Bundle {
    /// The file's text, as 0.20.4 writes it.
    pub fn to_text(&self) -> String {
        let mut settings = Map::new();
        for (k, v) in &self.settings {
            settings.insert(k.clone(), Value::String(v.clone()));
        }
        let arr = |v: Vec<json::Obj>| Value::Array(v.into_iter().map(Value::Object).collect());
        json::text(
            &Out::new()
                .s("app", "music")
                .i("version", 1)
                .v(
                    "accounts",
                    arr(self
                        .accounts
                        .iter()
                        .filter(|a| a.kind != "local")
                        .map(Account::to_json)
                        .collect()),
                )
                .v("settings", Value::Object(settings))
                .v(
                    "finds",
                    arr(self.finds.iter().map(Found::to_json).collect()),
                )
                .v("plays", arr(self.plays.iter().map(Play::to_json).collect()))
                .value(),
        )
    }

    /// Reads a file: Err with the words to show when it isn't a Plenty Music file.
    pub fn from_bytes(bytes: &[u8]) -> Result<Bundle, String> {
        let not = || {
            "That isn't a Plenty Music file. To bring in a playlist, use Import a playlist in Library.".to_string()
        };
        let text = std::str::from_utf8(bytes).map_err(|_| not())?;
        let v = json::parse(text).ok_or_else(not)?;
        let o = v.as_object().ok_or_else(not)?;
        let app = json::s(o, "app");
        if !(app.is_empty() || app == "music") {
            return Err(not());
        }
        let settings = json::o(o, "settings")
            .map(|s| {
                s.iter()
                    .filter_map(|(k, v)| v.as_str().map(|x| (k.clone(), x.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Bundle {
            accounts: json::objs(o, "accounts").map(Account::from_json).collect(),
            settings,
            finds: json::objs(o, "finds").map(Found::from_json).collect(),
            plays: json::objs(o, "plays").map(Play::from_json).collect(),
        })
    }
}

/// The file's name for a moment ("plenty-music-2026-12-16-0930.json").
pub fn file_name(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> String {
    format!("plenty-music-{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}.json")
}

/// What an import would add here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// Sources not already here (same kind, address and user), each with the id to use.
    pub accounts: Vec<Account>,
    /// Settings that pass every rule (never this phone's own, never a protected one turned on).
    pub settings: Vec<(String, Val)>,
}

/// Works out what a file adds: `have` is this phone's sources; `new_id` makes an id when the file's is taken.
pub fn plan(b: &Bundle, have: &[Account], mut new_id: impl FnMut() -> String) -> Plan {
    let mut accounts: Vec<Account> = Vec::new();
    for a in &b.accounts {
        if !model::KINDS.contains(&a.kind.as_str()) || a.kind == "local" {
            continue;
        }
        let dup = have
            .iter()
            .chain(accounts.iter())
            .any(|h| h.url == a.url && h.user == a.user && h.kind == a.kind);
        if dup {
            continue;
        }
        let taken =
            a.id.trim().is_empty() || have.iter().chain(accounts.iter()).any(|h| h.id == a.id);
        let mut a = a.clone();
        if taken {
            a.id = new_id();
        }
        accounts.push(a);
    }
    let settings = b
        .settings
        .iter()
        .filter_map(|(k, raw)| prefs::check_incoming(k, &untyped(raw)).map(|v| (k.clone(), v)))
        .collect();
    Plan { accounts, settings }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_both_ways() {
        for v in [
            Val::Bool(true),
            Val::Int(3),
            Val::Long(5),
            Val::Text("a:b".into()),
            Val::Set(["x".to_string(), "y".to_string()].into_iter().collect()),
        ] {
            assert_eq!(untyped(&typed(&v)), v);
        }
        assert_eq!(
            typed(&Val::Set(
                ["b".to_string(), "a".to_string()].into_iter().collect()
            )),
            "set:a\u{1f}b"
        );
    }

    #[test]
    fn a_0204_file_reads_and_writes_the_same() {
        let text = r#"{"app":"music","version":1,"accounts":[{"id":"x","kind":"jellyfin","name":"Home","url":"http://h","user":"d","token":"t","userId":"u","password":"","awayUrl":"","path":"","enabled":true,"serverName":""}],"settings":{"carry_on":"Boolean:true","crossfade":"Int:4","wifi_quality":"String:320"},"finds":[],"plays":[]}"#;
        let b = Bundle::from_bytes(text.as_bytes()).unwrap();
        assert_eq!(b.to_text(), text);
        assert!(Bundle::from_bytes(b"#EXTM3U")
            .unwrap_err()
            .contains("Import a playlist"));
    }

    #[test]
    fn import_rules() {
        let mut b = Bundle::default();
        b.accounts.push(Account {
            id: "x".into(),
            kind: "jellyfin".into(),
            url: "http://h".into(),
            user: "d".into(),
            ..Account::default()
        });
        b.accounts.push(Account {
            id: "y".into(),
            kind: "ftp".into(),
            ..Account::default()
        });
        b.accounts.push(Account {
            id: "x".into(),
            kind: "subsonic".into(),
            url: "http://n".into(),
            ..Account::default()
        });
        b.settings.insert("carry_on".into(), "Boolean:true".into());
        b.settings
            .insert("report_plays".into(), "Boolean:false".into());
        b.settings
            .insert("downloaded_only".into(), "Boolean:true".into());
        b.settings.insert("refresh_x".into(), "Long:5".into());
        b.settings
            .insert("audd_token".into(), "String:secret".into());
        let have = vec![Account {
            id: "x".into(),
            kind: "webdav".into(),
            ..Account::default()
        }];
        let mut n = 0;
        let p = plan(&b, &have, || {
            n += 1;
            format!("new{n}")
        });
        assert_eq!(p.accounts.len(), 2);
        assert_eq!(p.accounts[0].id, "new1");
        assert_eq!(p.accounts[1].id, "new2");
        let keys: Vec<&str> = p.settings.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["audd_token", "report_plays"]);
        assert_eq!(
            file_name(2026, 12, 16, 9, 5),
            "plenty-music-2026-12-16-0905.json"
        );
    }
}
