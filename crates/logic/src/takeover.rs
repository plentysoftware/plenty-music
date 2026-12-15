//! The takeover of 0.20.4 (handover §9.1). Its files in `files/` are already where the rewrite keeps them, in the same
//! shapes, so nothing moves and nothing downloads again; only what it kept in Android's preferences
//! (`shared_prefs/music.xml` and `music_state.xml`) is read, once, checked, and kept in `music-app.json`. Its keys stay
//! locked with its own Keystore key, so they open without being typed again. The old files are never changed.

use music::prefs::Val;

use crate::keep::{Kept, Problem};
use crate::phone::Phone;

/// What the takeover found, for the log (counts only).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Settings kept.
    pub settings: usize,
    /// Keys kept.
    pub secrets: usize,
    /// Pins kept.
    pub pins: usize,
    /// Sources found.
    pub sources: usize,
    /// Files that couldn't be read.
    pub problems: usize,
}

/// 0.20.4's shared look and App lock (`plenty_theme_mode`, `plenty_accent_color`, `plenty_lock_…`), kept as Music keeps
/// them (`shared` and `lock` in this phone's state).
pub fn shared_from_old(k: &mut Kept, dir: &std::path::Path) {
    let left = plenty_store::takeover::read_left(dir, &[plenty_store::takeover::MAIN_PREFS]);
    let Some(main) = left
        .prefs
        .get(plenty_store::takeover::MAIN_PREFS)
        .filter(|m| !m.is_empty())
    else {
        return;
    };
    let plain: serde_json::Map<String, serde_json::Value> =
        main.iter().map(|(k, v)| (k.clone(), v.plain())).collect();
    let shared = plenty_ui::shared::Shared::from_prefs(&plain);
    let lock = plenty_ui::lock::Lock::from_prefs(&plain);
    k.state.insert(
        "shared".into(),
        Val::Text(serde_json::Value::Object(shared.to_prefs()).to_string()),
    );
    k.state.insert(
        "lock".into(),
        Val::Text(serde_json::Value::Object(lock.to_prefs()).to_string()),
    );
}

/// Runs the takeover once (nothing when it already ran, or there's no old app's folder).
pub fn run(k: &mut Kept, phone: &dyn Phone) -> Result<Option<Report>, Problem> {
    if k.taken_over {
        return Ok(None);
    }
    let Some(dir) = phone.app_dir() else {
        return Ok(None);
    };
    let t = music::takeover::read_all(&dir);
    for (key, v) in &t.settings {
        k.prefs.put(key, v.clone());
    }
    for (key, v) in &t.phone_only {
        k.phone_only.insert(key.clone(), v.clone());
    }
    for (key, v) in &t.secrets {
        k.secrets.insert(key.clone(), v.clone());
    }
    for (key, v) in &t.state {
        k.state.insert(key.clone(), v.clone());
    }
    if k.pins.is_empty() {
        k.pins = t.pins.clone();
    }
    // a person who had chosen crossfade before it had a screen keeps it; gapless is always on
    k.prefs.0.remove("gapless");
    // the shared settings (look, Make it yours, region, screenshots, the bin) and App lock, as Plenty Core reads them
    // for every app, from 0.20.4's main preferences
    shared_from_old(k, &dir);
    k.taken_over = true;
    k.save_state()?;
    let report = Report {
        settings: t.settings.len(),
        secrets: t.secrets.len(),
        pins: k.pins.len(),
        sources: t.accounts.len(),
        problems: t.problems.len(),
    };
    phone.log(&format!(
        "takeover: {} settings, {} keys, {} pins, {} sources, {} unreadable",
        report.settings, report.secrets, report.pins, report.sources, report.problems
    ));
    Ok(Some(report))
}

/// Whether a value was one 0.20.4 could have written for a key (for the log).
pub fn is_kept_kind(v: &Val) -> bool {
    !matches!(v, Val::Float(_))
}

#[cfg(test)]
mod shared_tests {
    use super::*;
    use crate::fake::FakePhone;

    #[test]
    fn the_shared_look_and_app_lock_come_across() {
        let dir = tempfile::tempdir().unwrap();
        let prefs = dir.path().join("shared_prefs");
        std::fs::create_dir_all(&prefs).unwrap();
        std::fs::write(
            prefs.join(format!("{}.xml", plenty_store::takeover::MAIN_PREFS)),
            "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n    <int name=\"plenty_theme_mode\" value=\"2\" />\n    <boolean name=\"plenty_bold\" value=\"true\" />\n</map>\n",
        )
        .unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        shared_from_old(&mut k, dir.path());
        let s = crate::widgets::shared(&k);
        assert_eq!(s.choices.theme_mode, 2);
        assert!(s.choices.bold);
        assert!(k.state.contains_key("lock"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use std::path::Path;

    fn copy(from: &Path, to: &Path) {
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let p = e.path();
            let t = to.join(e.file_name());
            if p.is_dir() {
                std::fs::create_dir_all(&t).unwrap();
                copy(&p, &t);
            } else {
                std::fs::copy(&p, &t).unwrap();
            }
        }
    }

    #[test]
    fn everything_from_0204_once() {
        let dir = tempfile::tempdir().unwrap();
        copy(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../music/testdata/takeover-0.20.4"),
            dir.path(),
        );
        let before = std::fs::read(dir.path().join("files/accounts.json")).unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        let r = run(&mut k, &phone).unwrap().unwrap();
        assert_eq!(r.sources, 3);
        assert!(r.settings >= 6);
        assert_eq!(k.prefs.int("crossfade"), 4);
        assert!(k.offline());
        assert_eq!(k.pins.len(), 2);
        assert_eq!(
            k.state_text("carry_device"),
            "0f8fad5b-d9cb-469f-a165-70867728950e"
        );
        assert!(k.secrets.get("audd_token").unwrap().starts_with("ks1:"));
        // the library, plays, finds and queue were already where they're kept
        assert_eq!(k.libraries.iter().map(|l| l.tracks.len()).sum::<usize>(), 2);
        assert_eq!(k.plays.len(), 2);
        assert_eq!(k.finds.len(), 1);
        assert_eq!(k.queue.as_ref().unwrap().index, 1);
        // the old files are untouched, and it runs once
        assert_eq!(
            std::fs::read(dir.path().join("files/accounts.json")).unwrap(),
            before
        );
        let mut again = Kept::load(dir.path(), &phone);
        assert!(again.taken_over);
        assert!(run(&mut again, &phone).unwrap().is_none());
    }
}
