//! Plenty Music's own settings (0.20.4's `MusicPrefs`): every key with its kind and default, which are secrets, which
//! are this phone's own, which privacy switches a file can only turn off, the rules for text values, each speaker's
//! sound, Home's sections and the pins.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{self, Obj, Out};

/// 0.20.4's settings file (`shared_prefs/music.xml`).
pub const FILE: &str = "music";
/// This phone's own state (`shared_prefs/music_state.xml`): never moves.
pub const STATE_FILE: &str = "music_state";

/// A setting's value, as Android keeps it.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    /// `<boolean>`
    Bool(bool),
    /// `<int>`
    Int(i64),
    /// `<long>`
    Long(i64),
    /// `<float>`
    Float(f64),
    /// `<string>`
    Text(String),
    /// `<set>`
    Set(BTreeSet<String>),
}

impl Val {
    /// The Kotlin's class name for it, as Export everything writes it (`Boolean:true`).
    pub fn kind_name(&self) -> &'static str {
        match self {
            Val::Bool(_) => "Boolean",
            Val::Int(_) => "Int",
            Val::Long(_) => "Long",
            Val::Float(_) => "Float",
            Val::Text(_) => "String",
            Val::Set(_) => "set",
        }
    }
    /// True or false, if it is one.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Val::Bool(b) => Some(*b),
            _ => None,
        }
    }
    /// Text, if it is.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Val::Text(t) => Some(t),
            _ => None,
        }
    }
    /// A whole number, if it is.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Val::Int(i) | Val::Long(i) => Some(*i),
            _ => None,
        }
    }
    /// The set, if it is one.
    pub fn as_set(&self) -> Option<&BTreeSet<String>> {
        match self {
            Val::Set(s) => Some(s),
            _ => None,
        }
    }
    fn same_kind(&self, other: &Val) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

fn set(v: &[&str]) -> Val {
    Val::Set(v.iter().map(|s| s.to_string()).collect())
}

/// Every setting a person can change, with its default (`MusicPrefs.DEFAULTS`), in 0.20.4's order.
pub fn defaults() -> Vec<(&'static str, Val)> {
    use Val::*;
    vec![
        ("merge", Bool(true)),
        ("home_source", Text(String::new())),
        ("library_tab", Text("playlists".into())),
        ("library_sort", Text("name".into())),
        ("downloaded_only", Bool(false)),
        ("wifi_quality", Text("original".into())),
        ("mobile_quality", Text("192".into())),
        ("download_quality", Text("original".into())),
        ("gapless", Bool(true)),
        ("crossfade", Int(0)),
        ("crossfade_albums", Bool(false)),
        ("levelling", Text("album".into())),
        ("eq_on", Bool(true)),
        ("outputs", set(&[])),
        ("resume_headphones", Bool(false)),
        ("smart_on", Bool(false)),
        ("smart_liked", Bool(true)),
        ("smart_most", Bool(true)),
        ("smart_new", Bool(false)),
        ("smart_playlists", set(&[])),
        ("smart_limit", Text("2g".into())),
        ("smart_wifi", Bool(true)),
        ("smart_charging", Bool(false)),
        ("downloads_wifi", Bool(false)),
        ("recognizer", Text("shazam".into())),
        ("acr_host", Text(String::new())),
        ("listen_history", Bool(true)),
        ("listen_offline", Bool(true)),
        ("offer_requests", Bool(true)),
        (
            "link_services",
            set(&["appleMusic", "spotify", "youtubeMusic"]),
        ),
        ("ma_connect", Bool(true)),
        ("car_auto", Bool(true)),
        ("car_devices", set(&[])),
        ("jam_skip", Bool(false)),
        ("jam_max", Int(3)),
        ("show_lyrics", Bool(false)),
        ("lyrics_screen_on", Bool(true)),
        ("album_colours", Bool(true)),
        ("report_plays", Bool(true)),
        ("carry_on", Bool(true)),
        ("home_sections", Text(String::new())),
        ("start_tab", Text("home".into())),
        ("library_top", Bool(true)),
        // the rewrite's: the downloads notification (handover §6.5)
        ("notif_downloads", Bool(true)),
    ]
}

/// A setting's default, if it's one of Music's.
pub fn default_of(key: &str) -> Option<Val> {
    defaults()
        .into_iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

/// The settings that are keys or tokens: locked on the phone, never in a settings file.
pub const SECRETS: [&str; 5] = [
    "audd_token",
    "acr_key",
    "acr_secret",
    "odesli_key",
    "ma_token",
];
/// This phone's own: never sent anywhere, never taken from a file.
pub const PHONE_ONLY: [&str; 3] = ["outputs", "downloaded_only", "recent_searches"];
/// Privacy switches a file can only turn off: (key, its safe value).
pub const PROTECTED: [(&str, bool); 3] = [
    ("carry_on", false),
    ("report_plays", false),
    ("listen_history", false),
];
/// Settings each speaker or car keeps (any name after the prefix).
pub const PER_OUTPUT: [&str; 2] = ["eq_preset_", "eq_custom_"];
/// Keys read on takeover, then dropped (handover §4 #32): nothing uses them.
pub const DROPPED: [&str; 3] = ["album_colours", "listen_location", "jam_internet"];
/// This phone's own state keys (`music_state`), and the prefixes.
pub const STATE_KEYS: [&str; 4] = [
    "carry_device",
    "listen_widget_key",
    "server_features",
    "server_features_at",
];
const STATE_PREFIXES: [&str; 3] = ["problem_", "refresh_", "skipped_"];

/// Whether `key` is this phone's own state (before 0.20.0 it sat in the settings file).
pub fn is_state(key: &str) -> bool {
    STATE_KEYS.contains(&key) || STATE_PREFIXES.iter().any(|p| key.starts_with(p))
}

/// Whether a file may set `key` to `value`: a protected switch only to its safe value.
pub fn file_may_set(key: &str, value: &Val) -> bool {
    match PROTECTED.iter().find(|(k, _)| *k == key) {
        Some((_, safe)) => value == &Val::Bool(*safe),
        None => true,
    }
}

const QUALITY: [&str; 5] = ["original", "320", "192", "128", "96"];

/// The rules for Music's own text settings (`MusicPrefs.TEXT_RULES`); None: no rule of its own.
pub fn text_rule(key: &str, v: &str) -> Option<bool> {
    let word =
        |v: &str| v.chars().count() <= 40 && v.chars().all(|c| c.is_alphanumeric() || c == '_');
    Some(match key {
        "wifi_quality" | "mobile_quality" | "download_quality" => QUALITY.contains(&v),
        "levelling" => ["album", "track", "off"].contains(&v),
        "smart_limit" => ["25", "50", "100", "250", "1g", "2g", "5g", "10g"].contains(&v),
        "recognizer" => ["shazam", "audd", "acrcloud"].contains(&v),
        "library_tab" | "library_sort" => word(v),
        "start_tab" => ["home", "search", "library", "discover"].contains(&v),
        "home_sections" => {
            v.chars().count() <= 400 && v.chars().all(|c| c.is_alphanumeric() || ",:_".contains(c))
        }
        "acr_host" => {
            v.chars().count() <= 200 && v.chars().all(|c| c.is_alphanumeric() || ".-".contains(c))
        }
        _ => return None,
    })
}

/// A whole number setting's allowed range (the rewrite's `crossfade` 0 to 12, Jam's 1 to 10).
pub fn int_ok(key: &str, v: i64) -> bool {
    match key {
        "crossfade" => (0..=12).contains(&v),
        "jam_max" => (1..=10).contains(&v),
        _ => true,
    }
}

/// The equaliser's presets (0.20.4's `Eq.PRESETS`), in order.
pub const PRESETS: [(&str, [f32; 10]); 8] = [
    ("Flat", [0.0; 10]),
    (
        "Bass boost",
        [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    (
        "Vocal",
        [-2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0],
    ),
    ("Car", [4.0, 3.0, 1.0, 0.0, -1.0, 0.0, 1.0, 2.0, 3.0, 3.0]),
    ("Treble", [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 4.0, 5.0, 6.0]),
    (
        "Loudness",
        [5.0, 4.0, 2.0, 0.0, -1.0, 0.0, 0.0, 1.0, 3.0, 4.0],
    ),
    (
        "Podcast",
        [-4.0, -3.0, -1.0, 1.0, 3.0, 4.0, 3.0, 1.0, -1.0, -3.0],
    ),
    ("Custom", [0.0; 10]),
];

/// The equaliser's bands, Hz.
pub const BANDS: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// A preset's levels (Flat for a name that isn't one).
pub fn preset(name: &str) -> [f32; 10] {
    PRESETS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, g)| *g)
        .unwrap_or([0.0; 10])
}

/// A speaker's custom levels from `eq_custom_<output>` ("1,2,…" ten of them; else all 0, as 0.20.4).
pub fn custom_levels(text: &str) -> [f32; 10] {
    let v: Vec<f32> = text
        .split(',')
        .filter_map(|p| p.trim().parse().ok())
        .collect();
    let mut out = [0.0; 10];
    if v.len() == 10 {
        for (o, x) in out.iter_mut().zip(v) {
            *o = x;
        }
    }
    out
}

/// Ten levels as 0.20.4 writes them ("3.0,0.0,…": Kotlin's Float).
pub fn custom_text(g: &[f32; 10]) -> String {
    g.iter()
        .map(|x| json::float_number(f64::from(*x)).to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// A speaker's or car's own sound a file may bring: a preset's name, or ten levels from −12 to 12.
pub fn speaker_value_ok(key: &str, v: &str) -> bool {
    if key.starts_with("eq_preset_") {
        PRESETS.iter().any(|(n, _)| *n == v)
    } else if key.starts_with("eq_custom_") {
        let p: Vec<&str> = v.split(',').collect();
        p.len() == 10
            && p.iter().all(|x| {
                x.trim()
                    .parse::<f32>()
                    .map(|f| (-12.0..=12.0).contains(&f))
                    .unwrap_or(false)
            })
    } else {
        false
    }
}

/// A setting a Plenty Music file may bring in: Music's own, a key, the pins or a speaker's sound.
pub fn setting_allowed(key: &str) -> bool {
    !is_state(key)
        && !PHONE_ONLY.contains(&key)
        && (default_of(key).is_some()
            || SECRETS.contains(&key)
            || key == "pins"
            || PER_OUTPUT
                .iter()
                .any(|p| key.starts_with(p) && key.chars().count() <= 200))
}

/// Whether a text value may come in from a file for `key`.
pub fn text_allowed(key: &str, v: &str) -> bool {
    if v.chars().count() > 20_000
        || v.chars()
            .any(|c| (c as u32) < 0x20 && c != '\n' && c != '\t')
    {
        return false;
    }
    if let Some(ok) = text_rule(key, v) {
        return ok;
    }
    if key == "pins" {
        return json::parse(v).map(|x| x.is_array()).unwrap_or(false);
    }
    if PER_OUTPUT.iter().any(|p| key.starts_with(p)) {
        return speaker_value_ok(key, v);
    }
    v.chars().count() <= 4000
}

/// Checks one value from a file (a settings file, Move, Export everything, another phone): Some(the value to keep)
/// when it may come in here.
pub fn check_incoming(key: &str, v: &Val) -> Option<Val> {
    if !setting_allowed(key) {
        return None;
    }
    let kind = default_of(key);
    if let Some(k) = &kind {
        if !k.same_kind(v) && !matches!((k, v), (Val::Int(_), Val::Long(_))) {
            return None;
        }
    }
    match v {
        Val::Bool(_) => file_may_set(key, v).then(|| v.clone()),
        Val::Int(i) | Val::Long(i) => int_ok(key, *i).then(|| v.clone()),
        Val::Float(f) => f.is_finite().then(|| v.clone()),
        Val::Text(t) => text_allowed(key, t).then(|| v.clone()),
        Val::Set(s) => Some(Val::Set(
            s.iter()
                .filter(|x| !x.is_empty() && x.chars().count() <= 400)
                .take(1000)
                .cloned()
                .collect(),
        )),
    }
}

/// Settings as a map, looked up with their defaults.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prefs(pub BTreeMap<String, Val>);

impl Prefs {
    /// A value, or its default.
    pub fn get(&self, key: &str) -> Option<Val> {
        self.0.get(key).cloned().or_else(|| default_of(key))
    }
    /// A switch.
    pub fn on(&self, key: &str) -> bool {
        self.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
    }
    /// Text ("" when none).
    pub fn text(&self, key: &str) -> String {
        self.get(key)
            .and_then(|v| v.as_text().map(str::to_string))
            .unwrap_or_default()
    }
    /// A whole number (0 when none).
    pub fn int(&self, key: &str) -> i64 {
        self.get(key).and_then(|v| v.as_int()).unwrap_or(0)
    }
    /// A set (empty when none).
    pub fn set(&self, key: &str) -> BTreeSet<String> {
        self.get(key)
            .and_then(|v| v.as_set().cloned())
            .unwrap_or_default()
    }
    /// Sets a value.
    pub fn put(&mut self, key: &str, v: Val) {
        self.0.insert(key.to_string(), v);
    }
    /// A speaker's preset.
    pub fn eq_preset(&self, output: &str) -> String {
        let p = self.text(&format!("eq_preset_{output}"));
        if p.is_empty() {
            "Flat".into()
        } else {
            p
        }
    }
    /// A speaker's levels: its preset's, or its custom ones.
    pub fn eq_levels(&self, output: &str) -> [f32; 10] {
        let p = self.eq_preset(output);
        if p == "Custom" {
            custom_levels(&self.text(&format!("eq_custom_{output}")))
        } else {
            preset(&p)
        }
    }
}

// ------------------------------------------------------------------ Home

/// Home's sections (`HomeLayout.SECTIONS`): id, name, its short line, in the starting order.
pub const SECTIONS: [(&str, &str, &str); 6] = [
    (
        "pinned",
        "Pinned",
        "Albums, artists and playlists you pinned",
    ),
    (
        "jump",
        "Jump back in",
        "Liked songs and albums you played lately",
    ),
    (
        "mixes",
        "Mixes for you",
        "Shuffled mixes made from your own library",
    ),
    ("added", "Recently added", "New albums in your library"),
    ("played", "Recently played", "The songs you played last"),
    (
        "carry",
        "Carry on",
        "Pick up where you left off on another phone or tablet",
    ),
];

/// Home's sections in the person's order, each with whether it shows; new ones join at the end, on.
pub fn home_sections(saved: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for e in saved.split(',') {
        let mut p = e.split(':');
        let id = p.next().unwrap_or("");
        let on = p.next() != Some("0");
        if SECTIONS.iter().any(|(s, _, _)| *s == id) && !out.iter().any(|(o, _)| o == id) {
            out.push((id.to_string(), on));
        }
    }
    for (s, _, _) in SECTIONS {
        if !out.iter().any(|(o, _)| o == s) {
            out.push((s.to_string(), true));
        }
    }
    out
}

/// `home_sections` as 0.20.4 writes it ("pinned:1,jump:0,…").
pub fn home_sections_text(list: &[(String, bool)]) -> String {
    list.iter()
        .map(|(id, on)| format!("{id}:{}", if *on { 1 } else { 0 }))
        .collect::<Vec<_>>()
        .join(",")
}

/// Moves one item up or down a list (nothing when it can't).
pub fn move_in<T>(list: &mut [T], i: usize, up: bool) {
    let j = if up { i.checked_sub(1) } else { Some(i + 1) };
    if let Some(j) = j {
        if i < list.len() && j < list.len() {
            list.swap(i, j);
        }
    }
}

// ------------------------------------------------------------------ pins

/// The most pins there are.
pub const MAX_PINS: usize = 12;

/// Something pinned to Home and Library (`Pin`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    /// album, artist, playlist or liked.
    pub kind: String,
    /// Its source.
    pub source_id: String,
    /// Its id there.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its cover.
    pub cover: Option<String>,
}

impl Pin {
    /// `kind|sourceId|id`.
    pub fn key(&self) -> String {
        format!("{}|{}|{}", self.kind, self.source_id, self.id)
    }
    /// As 0.20.4 writes it.
    pub fn to_json(&self) -> Obj {
        Out::new()
            .s("kind", &self.kind)
            .s("sourceId", &self.source_id)
            .s("id", &self.id)
            .s("name", &self.name)
            .opt_s("cover", &self.cover)
            .done()
    }
    /// From JSON.
    pub fn from_json(o: &Obj) -> Pin {
        Pin {
            kind: json::s(o, "kind"),
            source_id: json::s(o, "sourceId"),
            id: json::s(o, "id"),
            name: json::s(o, "name"),
            cover: json::opt_s(o, "cover"),
        }
    }
}

/// The pins in `pins` (only known kinds and short names, at most 12, as `Pins.replace`).
pub fn pins_from(text: &str) -> Vec<Pin> {
    json::list(text)
        .iter()
        .map(Pin::from_json)
        .filter(|p| {
            ["album", "artist", "playlist", "liked"].contains(&p.kind.as_str())
                && p.name.chars().count() <= 300
        })
        .take(MAX_PINS)
        .collect()
}

/// `pins` as 0.20.4 writes it.
pub fn pins_text(list: &[Pin]) -> String {
    json::list_text(list.iter().take(MAX_PINS).map(Pin::to_json))
}

/// Pins or unpins: false when there's no room (pins go in at the front, as 0.20.4).
pub fn toggle_pin(list: &mut Vec<Pin>, p: Pin) -> bool {
    if let Some(i) = list.iter().position(|x| x.key() == p.key()) {
        list.remove(i);
        return true;
    }
    if list.len() >= MAX_PINS {
        return false;
    }
    list.insert(0, p);
    true
}

/// Tabs (`HomeLayout.TABS`).
pub const TABS: [(&str, &str); 4] = [
    ("home", "Home"),
    ("search", "Search"),
    ("library", "Library"),
    ("discover", "Discover"),
];

/// The most recent searches kept (handover §6.4).
pub const MAX_SEARCHES: usize = 8;

/// Adds a search to the recent ones: newest first, no repeats, at most 8.
pub fn add_search(list: &mut Vec<String>, q: &str) {
    let q = q.trim();
    if q.is_empty() {
        return;
    }
    list.retain(|x| !x.eq_ignore_ascii_case(q));
    list.insert(0, q.to_string());
    list.truncate(MAX_SEARCHES);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_passes_its_rules() {
        for (k, v) in defaults() {
            if let Val::Text(t) = &v {
                assert!(text_rule(k, t).unwrap_or(true), "{k}");
            }
        }
    }

    #[test]
    fn secrets_never_have_a_default() {
        for s in SECRETS {
            assert!(default_of(s).is_none());
        }
    }

    #[test]
    fn bad_text_is_refused() {
        assert!(check_incoming("wifi_quality", &Val::Text("999".into())).is_none());
        assert!(check_incoming("acr_host", &Val::Text("a b".into())).is_none());
        assert!(check_incoming("start_tab", &Val::Text("library".into())).is_some());
    }

    #[test]
    fn state_and_phone_only_never_move() {
        assert!(check_incoming("refresh_abc", &Val::Long(1)).is_none());
        assert!(check_incoming("carry_device", &Val::Text("x".into())).is_none());
        assert!(check_incoming("downloaded_only", &Val::Bool(true)).is_none());
        assert!(check_incoming("outputs", &Val::Set(BTreeSet::new())).is_none());
    }

    #[test]
    fn protected_only_turned_off() {
        assert!(check_incoming("carry_on", &Val::Bool(true)).is_none());
        assert_eq!(
            check_incoming("carry_on", &Val::Bool(false)),
            Some(Val::Bool(false))
        );
        assert!(check_incoming("merge", &Val::Bool(false)).is_some());
    }

    #[test]
    fn speakers_sound_is_checked() {
        assert!(speaker_value_ok("eq_preset_Car", "Bass boost"));
        assert!(!speaker_value_ok("eq_preset_Car", "Loud"));
        assert!(speaker_value_ok("eq_custom_x", "1,2,3,4,5,6,7,8,9,-12"));
        assert!(!speaker_value_ok("eq_custom_x", "1,2,3"));
        assert!(!speaker_value_ok("eq_custom_x", "13,2,3,4,5,6,7,8,9,0"));
        assert_eq!(
            custom_text(&custom_levels("3,0,0,0,0,0,0,0,0,-1.5")),
            "3.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,-1.5"
        );
    }

    #[test]
    fn home_sections_keep_order_and_add_new() {
        let s = home_sections("played:1,pinned:0,nope:1");
        assert_eq!(s[0], ("played".to_string(), true));
        assert_eq!(s[1], ("pinned".to_string(), false));
        assert_eq!(s.len(), 6);
        assert!(home_sections_text(&s).starts_with("played:1,pinned:0,jump:1"));
    }

    #[test]
    fn pins_twelve_at_most() {
        let mut list = Vec::new();
        for i in 0..12 {
            assert!(toggle_pin(
                &mut list,
                Pin {
                    kind: "album".into(),
                    source_id: "a".into(),
                    id: i.to_string(),
                    name: "x".into(),
                    cover: None
                }
            ));
        }
        assert!(!toggle_pin(
            &mut list,
            Pin {
                kind: "album".into(),
                source_id: "a".into(),
                id: "99".into(),
                name: "x".into(),
                cover: None
            }
        ));
        let text = pins_text(&list);
        assert_eq!(pins_from(&text), list);
        assert!(text.starts_with(r#"[{"kind":"album","sourceId":"a","id":"11","name":"x"}"#));
    }

    #[test]
    fn recent_searches() {
        let mut v = Vec::new();
        for q in ["a", "b", "A", "c", "d", "e", "f", "g", "h", "i"] {
            add_search(&mut v, q);
        }
        assert_eq!(v.len(), 8);
        assert_eq!(v[0], "i");
        assert!(
            !v.contains(&"a".to_string())
                || v.iter().filter(|x| x.eq_ignore_ascii_case("a")).count() == 1
        );
    }
}
