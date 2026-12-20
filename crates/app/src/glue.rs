//! The shared pieces' app side, as Plenty Plants does them: Transfer between devices (Music's own file, locked with a
//! password when one is given: save it, send it to a phone nearby over the Wi-Fi, bring one in from a file or by
//! scanning the other phone's code), Choose what to export and Bring in a copy.

use std::cell::RefCell;

use music_logic::data::{self, Ticks};
use music_logic::w;
use plenty_ui::words::word;

use crate::{s, say, work, MusicWindow, Ui};

thread_local! {
    /// What the password dialog is for (`copy:move_save`, `open`), and the file waiting for its password.
    static ASKING: RefCell<(String, Vec<u8>)> = const { RefCell::new((String::new(), Vec::new())) };
}

fn ask_password(win: &MusicWindow, title: &str, body: &str, cancel: &str) {
    win.set_pw_title(s(title));
    win.set_pw_body(s(body));
    win.set_pw_label(s(word("plenty_protect_password")));
    win.set_pw_main(s(word("ok")));
    win.set_pw_cancel(s(cancel));
    win.set_pw_problem(s(""));
    win.set_pw_text(s(""));
    win.set_dialog(14);
}

/// One of the shared pages' actions this module does; false when it isn't one.
pub fn action(win: &MusicWindow, st: &mut Ui, id: &str) -> bool {
    match id {
        "move_save" | "move_share" | "choose_export" => {
            ASKING.with(|a| *a.borrow_mut() = (format!("copy:{id}"), Vec::new()));
            ask_password(
                win,
                word("plenty_protect_title"),
                &format!("{}\n\n{}", word("plenty_protect_body"), w("mu_export_warn")),
                word("plenty_protect_skip"),
            );
        }
        "move_from_file" | "choose_import" => {
            st.phone.pick_file(
                "*/*",
                Box::new(|got| {
                    if let Some(bytes) = got {
                        work::back(move |w, u| bring_in(w, u, bytes));
                    }
                }),
            );
        }
        "move_nearby" => nearby(win, st),
        "backup_folder" | "backup_now" => return backup_action(win, st, id),
        "move_scan" => {
            st.phone.scan_code(
                word("plenty_scan_receive_prompt"),
                Box::new(|code| {
                    if let Some(code) = code {
                        work::back(move |w, u| scanned(w, u, &code));
                    }
                }),
            );
        }
        "whats_stored" => {
            let body = format!(
                "{} · {} · {}",
                music_logic::count("mu_sources_n", st.k.accounts.len() as i64),
                music_logic::count("mu_finds_n", st.k.finds.len() as i64),
                music_logic::count("mu_plays_n", st.k.plays.len() as i64)
            );
            crate::confirm(
                win,
                st,
                word("plenty_whats_stored"),
                &body,
                word("ok"),
                false,
                "",
            );
        }
        _ => return false,
    }
    true
}

/// The password dialog's answer (None: skipped or cancelled).
pub fn password(win: &MusicWindow, st: &mut Ui, typed: Option<String>) {
    let (what, bytes) = ASKING.with(|a| std::mem::take(&mut *a.borrow_mut()));
    if let Some(kind) = what.strip_prefix("copy:") {
        win.set_dialog(0);
        take_copy(win, st, kind, typed.filter(|p| !p.is_empty()));
    } else if what == "backup_password" {
        match typed.filter(|t| !t.trim().is_empty()) {
            Some(t) => backup_password_typed(win, st, &t),
            None => {
                win.set_dialog(0);
                crate::show_settings(win, st);
            }
        }
    } else if what == "backup_first" {
        win.set_dialog(0);
        if let Some(t) = typed.filter(|t| !t.trim().is_empty()) {
            backups_on_first(win, st, &t);
        }
    } else if what == "open" {
        let Some(p) = typed else {
            win.set_dialog(0);
            return;
        };
        match plenty_crypto::locked::unlock(&bytes, &p) {
            Ok(plain) => {
                win.set_dialog(0);
                bring_in(win, st, plain);
            }
            Err(_) => {
                ASKING.with(|a| *a.borrow_mut() = ("open".into(), bytes));
                win.set_pw_problem(s(word("plenty_protect_wrong")));
            }
        }
    }
}

fn take_copy(win: &MusicWindow, st: &mut Ui, _kind: &str, password: Option<String>) {
    let (mut name, text) = data::export(&st.k, st.phone.as_ref(), Ticks::default());
    let bytes = match password {
        Some(p) => {
            match plenty_crypto::locked::lock(&p, text.as_bytes(), plenty_crypto::locked::ROUNDS) {
                Ok(b) => {
                    name.push_str(".locked");
                    b
                }
                Err(_) => {
                    say(win, st, word("plenty_move_failed"), false);
                    return;
                }
            }
        }
        None => text.into_bytes(),
    };
    st.phone.save_file(
        &name,
        "application/octet-stream",
        bytes,
        Box::new(|ok| {
            if ok {
                work::back(|w, u| say(w, u, word("plenty_settings_saved"), false));
            }
        }),
    );
}

/// A Music file brought in (locked ones ask for their password first).
pub fn bring_in(win: &MusicWindow, st: &mut Ui, bytes: Vec<u8>) {
    if plenty_crypto::locked::is_locked(&bytes) {
        ASKING.with(|a| *a.borrow_mut() = ("open".into(), bytes));
        ask_password(win, word("plenty_protect_title"), "", word("cancel"));
        return;
    }
    let phone = st.phone.clone();
    match data::import(&mut st.k, phone.as_ref(), &bytes) {
        Ok(said) => {
            say(win, st, &said, false);
            let ids: Vec<String> =
                st.k.accounts
                    .iter()
                    .filter(|a| a.enabled)
                    .map(|a| a.id.clone())
                    .collect();
            for id in ids {
                work::refresh_source(st, &id);
            }
            crate::refresh(win, st);
        }
        Err(e) => say(win, st, &e, false),
    }
}

fn nearby(win: &MusicWindow, st: &mut Ui) {
    let Some((host, package)) = st.phone.nearby() else {
        say(win, st, word("plenty_move_no_wifi"), false);
        return;
    };
    let (_, text) = data::export(&st.k, st.phone.as_ref(), Ticks::default());
    match plenty_backup::lan::send(&host, &package, "Plenty Music", text.into_bytes()) {
        Ok((offer, sender)) => {
            if let Some(img) = crate::more::qr_image(&offer.link()) {
                win.set_qr(img);
            }
            win.set_qr_title(s(word("plenty_move_nearby")));
            win.set_qr_label(s(word("plenty_move_nearby_qr")));
            win.set_qr_hint(s(&music_logic::fill(
                "plenty_move_nearby_hint",
                &["Plenty Music"],
            )));
            win.set_qr_done(s(word("plenty_done")));
            win.set_dialog(9);
            std::thread::spawn(move || {
                let sent = sender.join().unwrap_or(false);
                work::back(move |w, u| {
                    if w.get_dialog() == 9 {
                        w.set_dialog(0);
                    }
                    if sent {
                        say(w, u, word("plenty_move_nearby_done"), false);
                    }
                });
            });
        }
        Err(_) => say(win, st, word("plenty_move_no_wifi"), false),
    }
}

fn scanned(win: &MusicWindow, st: &mut Ui, code: &str) {
    let Some(offer) = plenty_backup::lan::Offer::parse(code) else {
        say(win, st, word("plenty_move_failed"), false);
        return;
    };
    std::thread::spawn(move || {
        let mut out: Vec<u8> = Vec::new();
        let got = plenty_backup::lan::receive(&offer, &mut out);
        work::back(move |w, u| match got {
            Ok(()) => bring_in(w, u, out),
            Err(_) => say(w, u, word("plenty_move_failed"), false),
        });
    });
}

// ------------------------------------------------------------------ Backups

/// Writes a backup into a folder: (folder, bytes, name, local time, how many to keep).
pub type BackupInto<'a> = dyn Fn(&str, &[u8], &str, &str, usize) -> Result<(), String> + 'a;

fn every(k: &music_logic::keep::Kept) -> String {
    let e = k.state_text("backup_every");
    if e.is_empty() {
        "OFF".into()
    } else {
        e
    }
}

fn keep(k: &music_logic::keep::Kept) -> usize {
    plenty_backup::schedule::default_keep(
        plenty_backup::schedule::Every::from_name(&every(k)),
        k.state
            .get("backup_keep")
            .and_then(|v| v.as_int())
            .and_then(|n| usize::try_from(n).ok()),
    )
}

fn folder_name(tree: &str) -> String {
    let last = tree.rsplit(['/', ':']).next().unwrap_or(tree);
    let decoded = last
        .replace("%20", " ")
        .replace("%3A", ":")
        .replace("%2F", "/");
    decoded
        .rsplit(['/', ':'])
        .next()
        .unwrap_or(&decoded)
        .to_string()
}

/// The Backups page (Plenty Core's).
pub fn backups_page(st: &Ui) -> plenty_ui::settings::Page {
    let k = &st.k;
    let joined = st.phone.client().is_some_and(|c| c.is_joined());
    plenty_ui::settings::backups(&plenty_ui::settings::Backups {
        folder: Some(k.state_text("backup_folder"))
            .filter(|f| !f.is_empty())
            .map(|f| folder_name(&f)),
        every: every(k),
        password: st.phone.has_backup_password(),
        joined,
        to_connect: k
            .state
            .get("backup_to_connect")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        last: k
            .state
            .get("backup_last")
            .and_then(|v| v.as_int())
            .unwrap_or(0),
        now: crate::now_ms(),
        problem: Some(k.state_text("backup_problem")).filter(|p| !p.is_empty()),
        keep: keep(k),
    })
}

/// A shared page's setting this module keeps (Backups', App lock's Lock after); false when it isn't one.
pub fn set(win: &MusicWindow, st: &mut Ui, key: &str, v: &plenty_ui::settings::Value) -> bool {
    use music::prefs::Val;
    use plenty_ui::settings::Value;
    match (key, v) {
        ("every", Value::Text(e)) => {
            st.k.state
                .insert("backup_every".into(), Val::Text(e.clone()));
            st.phone.every(BACKUP_JOB, if e == "OFF" { 0 } else { 360 });
        }
        ("keep", Value::Int(n)) => {
            st.k.state.insert("backup_keep".into(), Val::Int(*n));
        }
        ("to_connect", Value::Bool(on)) => {
            st.k.state
                .insert("backup_to_connect".into(), Val::Bool(*on));
        }
        ("unlock_timeout_duration_ms", Value::Int(ms)) => {
            let mut l = crate::lock_of(&st.k);
            l.after_ms = (*ms).max(0);
            crate::keep_lock(&mut st.k, &l);
        }
        ("plenty_backup_password", Value::Bool(true)) => {
            ASKING.with(|a| *a.borrow_mut() = ("backup_password".into(), Vec::new()));
            ask_password(
                win,
                word("plenty_backup_password"),
                word("plenty_backup_password_info"),
                word("cancel"),
            );
            return true;
        }
        ("plenty_backup_password", Value::Bool(false)) => {
            let _ = st.phone.set_backup_password(None);
        }
        _ => return false,
    }
    let _ = st.k.save_state();
    true
}

/// The background job that makes a backup when one's due.
pub const BACKUP_JOB: &str = "music_backup";

fn local_stamp(phone: &dyn music_logic::phone::Phone) -> String {
    let d = jiff::Timestamp::from_millisecond(phone.now())
        .map(|t| t.to_zoned(music_logic::phone::tz(phone)).datetime())
        .unwrap_or_default();
    format!(
        "{:04}-{:02}-{:02}-{:02}{:02}",
        d.year(),
        d.month(),
        d.day(),
        d.hour(),
        d.minute()
    )
}

/// Whether a backup is due.
pub fn due(k: &music_logic::keep::Kept, joined: bool, now: i64) -> bool {
    let somewhere = !k.state_text("backup_folder").is_empty()
        || (joined
            && k.state
                .get("backup_to_connect")
                .and_then(|v| v.as_bool())
                .unwrap_or(false));
    somewhere
        && plenty_backup::schedule::due(
            plenty_backup::schedule::Every::from_name(&every(k)),
            k.state
                .get("backup_last")
                .and_then(|v| v.as_int())
                .unwrap_or(0),
            now,
        )
}

/// Makes a backup: Music's file (with sign-ins, so only ever locked with the backup password) to the folder, and a
/// copy on Plenty Connect when that's on. Notes when and any problem.
pub fn back_up(
    k: &mut music_logic::keep::Kept,
    phone: &dyn music_logic::phone::Phone,
    client: Option<std::sync::Arc<plenty_sync::Client>>,
    password: Option<String>,
    into: &BackupInto<'_>,
) -> Result<(), String> {
    use music::prefs::Val;
    let result = (|| {
        let Some(password) = password else {
            return Err(word("plenty_backups_needs_password").to_string());
        };
        let (name, text) = data::export(k, phone, Ticks::default());
        let folder = k.state_text("backup_folder");
        let to_connect = k
            .state
            .get("backup_to_connect")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let client = client.filter(|c| c.is_joined());
        if folder.is_empty() && !(to_connect && client.is_some()) {
            return Err(word("plenty_backups_nowhere").to_string());
        }
        let mut result = Ok(());
        if !folder.is_empty() {
            result = into(
                &folder,
                text.as_bytes(),
                &name,
                &local_stamp(phone),
                keep(k),
            );
        }
        if let (true, Some(c)) = (to_connect, client) {
            let locked = plenty_crypto::locked::lock(
                &password,
                text.as_bytes(),
                plenty_crypto::locked::ROUNDS,
            )
            .map_err(|_| word("plenty_move_failed").to_string())?;
            if let Err(e) = c.upload(
                &format!("/api/v1/backups?app=music&name={name}.locked"),
                &locked,
                "application/octet-stream",
            ) {
                if result.is_ok() && folder.is_empty() {
                    result = Err(e.message);
                }
            }
        }
        result
    })();
    match &result {
        Ok(()) => {
            k.state.insert("backup_last".into(), Val::Long(phone.now()));
            k.state.remove("backup_problem");
        }
        Err(e) => {
            k.state
                .insert("backup_problem".into(), Val::Text(e.clone()));
        }
    }
    let _ = k.save_state();
    result
}

/// Backups' actions; false when it isn't one.
pub fn backup_action(win: &MusicWindow, st: &mut Ui, id: &str) -> bool {
    match id {
        "backup_folder" => {
            st.phone.pick_folder(Box::new(|tree| {
                let Some(tree) = tree else { return };
                work::back(move |w, u| {
                    use music::prefs::Val;
                    u.k.state.insert("backup_folder".into(), Val::Text(tree));
                    if every(&u.k) == "OFF" {
                        u.k.state
                            .insert("backup_every".into(), Val::Text("DAILY".into()));
                    }
                    let _ = u.k.save_state();
                    u.phone.every(BACKUP_JOB, 360);
                    if w.get_screen() == 1 {
                        crate::show_settings(w, u);
                    }
                });
            }));
        }
        "backup_now" => {
            let phone = st.phone.clone();
            let client = phone.client();
            let password = phone.backup_password();
            let into = |t: &str, b: &[u8], n: &str, l: &str, keep: usize| {
                phone.backup_into(t, b, n, l, keep)
            };
            let r = back_up(&mut st.k, phone.as_ref(), client, password, &into);
            say(
                win,
                st,
                &r.map(|_| word("plenty_backups_done").to_string())
                    .unwrap_or_else(|e| e),
                false,
            );
            crate::show_settings(win, st);
        }
        _ => return false,
    }
    true
}

/// After the first music source is added (Add a music source, or Add from Plenty Connect): with no backup password
/// yet, ask for one, since Music's backups hold the sources' sign-ins and are only ever made locked (MUS-04, Declan's
/// decision 10). "Not now" leaves it for Settings › Backups.
pub fn first_source_backup(win: &MusicWindow, st: &mut Ui) {
    let servers = st.k.accounts.iter().filter(|a| a.kind != "local").count();
    if servers != 1 || st.phone.has_backup_password() {
        return;
    }
    ASKING.with(|a| *a.borrow_mut() = ("backup_first".into(), Vec::new()));
    ask_password(
        win,
        &w("mu_backup_first_title"),
        &w("mu_backup_first_body"),
        word("plenty_default_later"),
    );
}

/// The password chosen after the first source: kept, and when this phone has joined Plenty Connect and backups go
/// nowhere yet, a daily backup to Plenty Connect is switched on (the default way is the best way).
fn backups_on_first(win: &MusicWindow, st: &mut Ui, password: &str) {
    use music::prefs::Val;
    if let Err(e) = st.phone.set_backup_password(Some(password)) {
        say(win, st, &e, false);
        return;
    }
    let joined = st.phone.client().is_some_and(|c| c.is_joined());
    let nowhere = st.k.state_text("backup_folder").is_empty()
        && !st
            .k
            .state
            .get("backup_to_connect")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    if joined && nowhere {
        st.k.state
            .insert("backup_to_connect".into(), Val::Bool(true));
        if every(&st.k) == "OFF" {
            st.k.state
                .insert("backup_every".into(), Val::Text("DAILY".into()));
        }
        let _ = st.k.save_state();
        st.phone.every(BACKUP_JOB, 360);
        say(win, st, &w("mu_backup_first_on"), false);
    } else {
        say(win, st, word("plenty_settings_saved"), false);
    }
}

/// The backup password typed (Backups' switch).
pub fn backup_password_typed(win: &MusicWindow, st: &mut Ui, text: &str) {
    win.set_dialog(0);
    let r = st.phone.set_backup_password(Some(text));
    say(
        win,
        st,
        &r.map(|_| word("plenty_settings_saved").to_string())
            .unwrap_or_else(|e| e),
        false,
    );
    crate::show_settings(win, st);
}
