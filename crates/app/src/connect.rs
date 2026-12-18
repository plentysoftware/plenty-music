//! Plenty Connect, as Plenty Plants does it: joining (a scanned or pasted `plentyconnect://join` link, or "Use Plenty
//! Connect?" when another Plenty app on this phone has joined), the Plenty Connect page, Sync now, leaving, and the
//! round (Music's finds both ways and the server's features: `music_logic::connect::round`) in the background.

use std::cell::RefCell;

use music_logic::connect::Server;
use music_logic::keep::Kept;
use plenty_sync::link::JoinLink;
use plenty_ui::settings::{Connect, Encrypted, Page, SyncNow};
use plenty_ui::words::word;
use serde_json::Value;

use crate::{s, say, show_settings, show_tabs, work, MusicWindow, Ui};

/// The background job for a round.
pub const JOB: &str = "music_connect";

/// The join link being used, Sync now's state, the app that has joined here, and whether joining just finished.
type Now = (
    Option<JoinLink>,
    SyncNow,
    Option<(String, plenty_sync::family::Status)>,
    bool,
);

thread_local! {
    static NOW: RefCell<Now> =
        const { RefCell::new((None, SyncNow::Idle, None, false)) };
}

/// The client as Music's round asks of it.
pub struct ClientServer<'a>(pub &'a plenty_sync::Client);

impl Server for ClientServer<'_> {
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        self.0.call(method, path, body).map_err(|e| {
            if e.code.is_empty() {
                e.message
            } else {
                format!("{}: {}", e.code, e.message)
            }
        })
    }
    fn hello(&self) -> Option<Value> {
        self.0.hello().ok()
    }
    fn call_status(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, (u16, String, String)> {
        self.0
            .call(method, path, body)
            .map_err(|e| (e.status, e.code, e.message))
    }
}

/// One round, away from the screen's thread (the background job runs it too).
pub fn round(k: &mut Kept, client: &plenty_sync::Client, now: i64) -> Option<String> {
    if !client.is_joined() {
        return None;
    }
    music_logic::connect::round(k, &ClientServer(client), now)
}

fn every(k: &Kept) -> i64 {
    k.state
        .get("connect_every")
        .and_then(|v| v.as_int())
        .unwrap_or(15)
}

/// The Plenty Connect page.
pub fn page(st: &Ui) -> Option<Page> {
    let c = st.phone.client();
    let joined = c.as_ref().is_some_and(|c| c.is_joined());
    let c = c.as_ref();
    let welcome = if joined {
        None
    } else {
        NOW.with(|n| {
            n.borrow().2.as_ref().map(|(_, s)| {
                (
                    s.person.clone().unwrap_or_default(),
                    s.house.clone().unwrap_or_default(),
                )
            })
        })
    };
    let sync_now = NOW.with(|n| n.borrow().1.clone());
    Some(plenty_ui::settings::connect(&Connect {
        description: None,
        note: None,
        joined,
        needs_rejoin: c.is_some_and(|c| c.needs_rejoin()),
        server: c.and_then(|c| c.server_name()),
        person: c.and_then(|c| c.person_name()),
        device: c.and_then(|c| c.device_name()),
        home: c.and_then(|c| c.home()),
        away: c.and_then(|c| c.away()),
        encrypted: match c {
            Some(c) if c.needs_rejoin() => Encrypted::Rejoin,
            Some(c) if c.is_key_checked() => Encrypted::Yes,
            Some(c) if c.is_encrypted() => Encrypted::Unchecked,
            _ => Encrypted::No,
        },
        last_sync: st
            .k
            .state
            .get("connect_last_sync")
            .and_then(|v| v.as_int())
            .unwrap_or(0),
        now: crate::now_ms(),
        last_problem: Some(st.k.state_text("connect_problem")).filter(|p| !p.is_empty()),
        sync_now,
        waiting_for: None,
        every: every(&st.k),
        kinds: vec![
            (
                "finds".into(),
                music_logic::w("mu_connect_finds"),
                st.k.prefs.on("listen_history"),
            ),
            (
                "nowplaying".into(),
                music_logic::w("mu_connect_np"),
                st.k.prefs.on("carry_on"),
            ),
        ],
        stays_here: vec![music_logic::w("mu_connect_stays")],
        welcome_back: welcome,
    }))
}

/// Whether another Plenty app on this phone has joined (first open offers "Use Plenty Connect?").
pub fn look_for_welcome(st: &Ui) -> bool {
    if st.phone.client().is_some_and(|c| c.is_joined()) {
        return false;
    }
    let found = st.phone.joined_here();
    let has = found.is_some();
    NOW.with(|n| n.borrow_mut().2 = found);
    has
}

/// "Use Plenty Connect?" on first open.
pub fn show_welcome(win: &MusicWindow) {
    let (person, house) = NOW.with(|n| {
        n.borrow()
            .2
            .as_ref()
            .map(|(_, s)| (s.person.clone(), s.house.clone()))
            .unwrap_or_default()
    });
    let (title, body, yes, no) = plenty_ui::join::welcome_back(person.as_deref(), house.as_deref());
    win.set_fo_title(s(&title));
    win.set_fo_body(s(&body));
    win.set_fo_tagline(s(""));
    win.set_fo_main(s(&yes));
    win.set_fo_second(s(&no));
    win.set_fo_card_title(s(""));
    win.set_screen(8);
}

/// "Yes": joins with a code from the app that has joined.
pub fn welcome_yes(win: &MusicWindow, st: &mut Ui) {
    let Some(pkg) = NOW.with(|n| n.borrow().2.as_ref().map(|(p, _)| p.clone())) else {
        return;
    };
    match st.phone.code_from(&pkg) {
        Ok(link) => {
            st.k.opened = true;
            let _ = st.k.save_state();
            join(win, st, link, None);
        }
        Err(e) => {
            win.set_screen(2);
            say(win, st, &e, false);
        }
    }
}

fn show_join(
    win: &MusicWindow,
    link: &JoinLink,
    person: Option<&str>,
    state: &plenty_ui::join::State,
) {
    let v = plenty_ui::join::view(
        link.home.as_deref(),
        link.away.as_deref(),
        link.fingerprint.is_some(),
        person,
        state,
    );
    win.set_j_bar(s(word("plenty_connect")));
    win.set_j_title(s(&v.title));
    win.set_j_house(s(&v.house));
    win.set_j_text(s(&v.text));
    win.set_j_home_label(s(&v.home.0));
    win.set_j_home(s(&v.home.1));
    win.set_j_away_label(s(&v.away.0));
    win.set_j_away(s(&v.away.1));
    win.set_j_checked(s(&v.checked_line));
    win.set_j_hint(s(&v.name_hint));
    win.set_j_note(s(&v.name_note));
    win.set_j_locked(v.locked_name.is_some());
    if let Some(n) = v.locked_name {
        win.set_j_name(s(&n));
    }
    win.set_j_show_name(v.show_name);
    win.set_j_button(s(&v.button));
    win.set_j_enabled(v.enabled);
    win.set_j_busy(matches!(
        state,
        plenty_ui::join::State::Joining | plenty_ui::join::State::Checking
    ));
    win.set_j_status(s(&v.status));
}

/// A join link scanned, pasted or opened: the join screen, with the household's name fetched.
pub fn start_join(win: &MusicWindow, st: &mut Ui, text: &str) {
    let Some(link) = JoinLink::parse(text.trim()) else {
        say(win, st, word("plenty_connect_bad_link"), false);
        return;
    };
    NOW.with(|n| n.borrow_mut().0 = Some(link.clone()));
    show_join(win, &link, None, &plenty_ui::join::State::Checking);
    if win.get_screen() != 7 {
        crate::push_screen(win, st, 7);
    }
    let Some(c) = st.phone.client() else {
        return;
    };
    std::thread::spawn(move || {
        let preview = c.preview(&link).ok().flatten();
        work::back(move |w, _| {
            let person = preview.as_ref().and_then(|v| v.person.clone());
            show_join(
                w,
                &link,
                person.as_deref(),
                &plenty_ui::join::State::Ready {
                    house: preview.map(|v| v.house),
                },
            );
        });
    });
}

/// The join screen's button: joins, then the first round runs. After joining, it's Done.
pub fn join_pressed(win: &MusicWindow, st: &mut Ui) {
    if NOW.with(|n| n.borrow().3) {
        NOW.with(|n| n.borrow_mut().3 = false);
        join_back(win, st);
        return;
    }
    let Some(link) = NOW.with(|n| n.borrow().0.clone()) else {
        return;
    };
    let name = Some(win.get_j_name().to_string()).filter(|n| !n.trim().is_empty());
    join(win, st, link, name);
}

fn join(win: &MusicWindow, st: &mut Ui, link: JoinLink, name: Option<String>) {
    let Some(c) = st.phone.client() else {
        say(win, st, word("plenty_move_failed"), false);
        return;
    };
    NOW.with(|n| n.borrow_mut().0 = Some(link.clone()));
    show_join(win, &link, None, &plenty_ui::join::State::Joining);
    if win.get_screen() != 7 {
        crate::push_screen(win, st, 7);
    }
    let device = st.phone.device_name();
    let mut k = st.k.clone();
    std::thread::spawn(move || {
        let result = c
            .join(&link, &device, name.as_deref())
            .and_then(|_| c.hello())
            .map(|_| c.server_name().unwrap_or_default())
            .map_err(|e| e.message);
        if result.is_ok() {
            let _ = round(&mut k, &c, crate::now_ms());
        }
        work::back(move |w, u| {
            let state = match result {
                Ok(house) => {
                    NOW.with(|n| n.borrow_mut().3 = true);
                    adopt(u, &k);
                    plenty_ui::join::State::Joined { house }
                }
                Err(e) => plenty_ui::join::State::Failed(e),
            };
            show_join(w, &link, None, &state);
        });
    });
}

/// Back from the join screen.
pub fn join_back(win: &MusicWindow, st: &mut Ui) {
    if win.get_screen() == 7 && st.screen_stack.last() == Some(&2) {
        st.screen_stack.clear();
        st.k.opened = true;
        let _ = st.k.save_state();
        win.set_screen(0);
        show_tabs(win, st);
        return;
    }
    crate::screen_back(win, st);
    if win.get_screen() == 1 {
        show_settings(win, st);
    }
}

/// What a round brought in, onto what's on screen.
fn adopt(u: &mut Ui, k: &Kept) {
    u.k.finds = k.finds.clone();
    u.k.sent = k.sent.clone();
    u.k.removed = k.removed.clone();
    for key in [
        "connect_last_sync",
        "connect_problem",
        "server_features",
        "server_features_at",
    ] {
        match k.state.get(key) {
            Some(v) => {
                u.k.state.insert(key.into(), v.clone());
            }
            None => {
                u.k.state.remove(key);
            }
        }
    }
    let _ = u.k.save_state();
}

/// Sync now (the page's button), away from the screen's thread.
pub fn sync_now(win: &MusicWindow, st: &mut Ui) {
    let Some(c) = st.phone.client().filter(|c| c.is_joined()) else {
        return;
    };
    NOW.with(|n| n.borrow_mut().1 = SyncNow::Syncing);
    show_settings(win, st);
    let mut k = st.k.clone();
    std::thread::spawn(move || {
        let problem = round(&mut k, &c, crate::now_ms());
        work::back(move |w, u| {
            adopt(u, &k);
            NOW.with(|n| {
                n.borrow_mut().1 = match problem {
                    Some(p) => SyncNow::Failed(p),
                    None => SyncNow::Synced,
                }
            });
            if w.get_screen() == 1 {
                show_settings(w, u);
            }
        });
    });
}

/// The Plenty Connect page's actions; false when it isn't one.
pub fn action(win: &MusicWindow, st: &mut Ui, id: &str) -> bool {
    match id {
        "scan" | "connect_scan" => {
            st.phone.scan_code(
                word("plenty_scan_join_prompt"),
                Box::new(|code| {
                    if let Some(code) = code {
                        work::back(move |w, u| start_join(w, u, &code));
                    }
                }),
            );
        }
        "paste" => crate::ask_text(
            win,
            st,
            crate::Asking::Own("join_paste".into()),
            word("plenty_connect_paste"),
            "",
            "",
            false,
        ),
        "connect_this" => welcome_yes(win, st),
        "sync_now" => sync_now(win, st),
        "leave" | "leave_all" => {
            crate::confirm(
                win,
                st,
                word(if id == "leave" {
                    "plenty_connect_leave"
                } else {
                    "plenty_connect_leave_all"
                }),
                &if id == "leave" {
                    word("plenty_connect_leave_one_confirm").replace("%1$s", word("plenty_connect"))
                } else {
                    word("plenty_connect_leave_all_info").to_string()
                },
                word(if id == "leave" {
                    "plenty_connect_leave"
                } else {
                    "plenty_connect_leave_all"
                }),
                true,
                &format!("connect:{id}"),
            );
        }
        _ => return false,
    }
    true
}

/// Leaving, once confirmed.
pub fn leave(win: &MusicWindow, st: &mut Ui, all: bool) {
    let Some(c) = st.phone.client() else {
        return;
    };
    std::thread::spawn(move || {
        let r = c.leave(all);
        work::back(move |w, u| {
            music_logic::connect::left(&mut u.k);
            match r {
                Ok(()) => say(w, u, &music_logic::w("mu_connect_left"), false),
                Err(e) => say(w, u, &e.message, false),
            }
            if w.get_screen() == 1 {
                show_settings(w, u);
            }
        });
    });
    let _ = win;
}

/// Rounds come round in the background (every 15 minutes, or as chosen).
pub fn schedule(st: &Ui) {
    if st.phone.client().is_some_and(|c| c.is_joined()) {
        st.phone.every(JOB, every(&st.k));
    }
}
