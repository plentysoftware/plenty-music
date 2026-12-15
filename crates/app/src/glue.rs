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
