//! Add from Plenty Connect (0.20.4's `LinkedAccounts`): the household's Jellyfin or Emby, set up once on the Plenty
//! Connect server. Jellyfin with Quick Connect signs this phone in with no password (Plenty Connect approves the code
//! for the person); Emby, or a Jellyfin without Quick Connect, opens Add a music source filled in, needing only the
//! password once. An older server, or none set up, offers Add a source instead.

use std::cell::RefCell;

use music::connect::SharedServer;
use music::model::Account;
use music_logic::connect::SharedProblem;
use music_logic::sources::Net;
use music_logic::{fill, w};

use crate::connect::ClientServer;
use crate::work::{self, Outside};
use crate::{s, say, MusicWindow, Ui};

/// The servers offered, and the one being signed in to with the person's name there, while the dialogs are up.
type Pending = (Vec<SharedServer>, Option<(SharedServer, String)>);

thread_local! {
    static PENDING: RefCell<Pending> = const { RefCell::new((Vec::new(), None)) };
}

/// Settings › Music sources › Add from Plenty Connect.
pub fn start(win: &MusicWindow, st: &mut Ui) {
    let Some(c) = st.phone.client().filter(|c| c.is_joined()) else {
        say(win, st, &w("mu_pc_join_first"), false);
        return;
    };
    say(win, st, &w("mu_pc_asking"), false);
    std::thread::spawn(move || {
        let got = music_logic::connect::shared_servers(&ClientServer(&c));
        work::back(move |w, u| listed(w, u, got));
    });
}

fn listed(win: &MusicWindow, st: &mut Ui, got: Result<Vec<SharedServer>, SharedProblem>) {
    match got {
        Err(SharedProblem::NotOnServer) => crate::confirm(
            win,
            st,
            &w("mu_pc_not_yet"),
            &w("mu_pc_not_yet_body"),
            &w("mu_add_a_source"),
            false,
            "add_source",
        ),
        Err(SharedProblem::Other(e)) => say(win, st, &e, false),
        Ok(list) => match list.as_slice() {
            [] => crate::confirm(
                win,
                st,
                &w("mu_pc_none"),
                &w("mu_pc_none_body"),
                &w("mu_add_a_source"),
                false,
                "add_source",
            ),
            [one] => pick_user(win, st, one.clone()),
            many => {
                let options: Vec<(String, String)> = many
                    .iter()
                    .enumerate()
                    .map(|(i, x)| {
                        (
                            i.to_string(),
                            format!("{} ({})", x.name, Account::kind_name(&x.kind)),
                        )
                    })
                    .collect();
                PENDING.with(|p| p.borrow_mut().0 = list);
                crate::more::choose(win, st, "pc_server", &w("mu_pc_which_server"), options, 0);
            }
        },
    }
}

/// "Which music server?" answered.
pub fn server_chosen(win: &MusicWindow, st: &mut Ui, id: &str) {
    let picked = PENDING.with(|p| {
        id.parse::<usize>()
            .ok()
            .and_then(|i| p.borrow().0.get(i).cloned())
    });
    if let Some(x) = picked {
        pick_user(win, st, x);
    }
}

/// Who the person is on that server: linked already, theirs to pick, or waiting for an admin.
fn pick_user(win: &MusicWindow, st: &mut Ui, x: SharedServer) {
    if let Some(me) = x.me.clone() {
        sign_in(win, st, x, None, me.name);
        return;
    }
    let kind = Account::kind_name(&x.kind).to_string();
    if x.self_pick && !x.users.is_empty() {
        let options: Vec<(String, String)> = x
            .users
            .iter()
            .enumerate()
            .map(|(i, u)| (i.to_string(), u.name.clone()))
            .collect();
        PENDING.with(|p| p.borrow_mut().1 = Some((x, String::new())));
        crate::more::choose(win, st, "pc_user", &w("mu_pc_which_one"), options, 0);
        return;
    }
    PENDING.with(|p| p.borrow_mut().1 = Some((x, String::new())));
    crate::confirm(
        win,
        st,
        &w("mu_pc_waiting"),
        &fill("mu_pc_waiting_body", &[&kind]),
        &w("mu_pc_sign_in_myself"),
        false,
        "pc_manual",
    );
}

/// "Which one are you?" answered.
pub fn user_chosen(win: &MusicWindow, st: &mut Ui, id: &str) {
    let Some((x, _)) = PENDING.with(|p| p.borrow().1.clone()) else {
        return;
    };
    let Some(u) = id
        .parse::<usize>()
        .ok()
        .and_then(|i| x.users.get(i).cloned())
    else {
        return;
    };
    sign_in(win, st, x, Some(u.id), u.name);
}

/// "Sign in myself": Add a music source, filled in from the server, needing only the password.
pub fn sign_in_myself(win: &MusicWindow, st: &mut Ui) {
    if let Some((x, name)) = PENDING.with(|p| p.borrow_mut().1.take()) {
        manual(win, st, &x, &name, None);
    }
}

/// Add a music source with the household's server filled in (Emby, or no Quick Connect): only the password to type.
fn manual(win: &MusicWindow, st: &mut Ui, x: &SharedServer, user_name: &str, why: Option<String>) {
    crate::open_add_source(win, st);
    let at = crate::KIND_IDS
        .iter()
        .position(|k| *k == x.kind)
        .unwrap_or(0);
    win.set_as_kind(at as i32);
    win.set_as_name(s(&x.name));
    win.set_as_url(s(x.url.trim_end_matches('/')));
    win.set_as_away(s(x.away_url.trim_end_matches('/')));
    let user = if user_name.is_empty() {
        x.me.as_ref().map(|m| m.name.clone()).unwrap_or_default()
    } else {
        user_name.to_string()
    };
    win.set_as_user(s(&user));
    let note = match why {
        Some(why) => format!("{why}\n\n{}", w("mu_pc_password_once")),
        None => w("mu_pc_password_once"),
    };
    win.set_as_note(s(&note));
}

/// Signs this phone in with Quick Connect, away from the screen's thread (or the form, when a password is needed).
fn sign_in(
    win: &MusicWindow,
    st: &mut Ui,
    x: SharedServer,
    user_id: Option<String>,
    user_name: String,
) {
    if !x.no_password() {
        manual(win, st, &x, &user_name, None);
        return;
    }
    if st.k.accounts.iter().any(|a| x.is(a)) {
        say(win, st, &fill("mu_pc_already", &[&x.name]), false);
        return;
    }
    let Some(c) = st.phone.client().filter(|c| c.is_joined()) else {
        say(win, st, &w("mu_pc_join_first"), false);
        return;
    };
    say(win, st, &fill("mu_pc_signing_in", &[&user_name]), false);
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = work::net_of(&st.http);
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let got = music_logic::connect::sign_in_shared(
            &ClientServer(&c),
            &outside,
            &n,
            &x,
            user_id.as_deref(),
            &user_name,
            &|| std::thread::sleep(std::time::Duration::from_secs(1)),
        );
        work::back(move |w, u| match got {
            Ok(a) => added(w, u, a, &x.name, &user_name),
            // Emby, Quick Connect off or not approved: the form, filled in, needing only the password
            Err(e) if e.password => manual(w, u, &x, &user_name, Some(e.words)),
            Err(e) => {
                PENDING.with(|p| p.borrow_mut().1 = Some((x, user_name)));
                crate::confirm(
                    w,
                    u,
                    &music_logic::w("mu_pc_couldnt"),
                    &e.words,
                    &music_logic::w("mu_pc_sign_in_myself"),
                    false,
                    "pc_manual",
                );
            }
        });
    });
}

/// Keeps the new source (before this phone's songs, as Add a music source does) and brings its library in.
fn added(win: &MusicWindow, st: &mut Ui, a: Account, server: &str, user_name: &str) {
    let local =
        st.k.accounts
            .iter()
            .position(|x| x.kind == "local")
            .unwrap_or(st.k.accounts.len());
    let id = a.id.clone();
    st.k.accounts.insert(local, a);
    let phone = st.phone.clone();
    let _ = st.k.save_accounts(phone.as_ref());
    work::refresh_source(st, &id);
    if win.get_screen() == 1 {
        crate::show_settings(win, st);
    }
    say(
        win,
        st,
        &fill("mu_pc_signed_in", &[server, user_name]),
        false,
    );
    crate::glue::first_source_backup(win, st);
}
