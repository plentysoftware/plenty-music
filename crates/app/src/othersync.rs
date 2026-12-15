//! Settings › Other ways to sync › Sync with another device (0.20.4's `MusicPhoneSync`): pairing by QR code, the
//! paired phones, pairings from Music's sister apps, Sync now and Unpair, on Plenty Core's runner, as the other
//! released apps do (Plenty Plants' shape). The records are `music_logic::devices`'s: the sources with their sign-ins
//! and the pins. Folder sync stays off (what it would carry holds sign-ins). The phone's side (the Keystore, the
//! Wi-Fi) is the shell's, through [`AppPhone`].

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use music_logic::{fill, w};
use plenty_sync::family::PairOffer;
use plenty_sync::phone::runner::{self, PairProblem, Ran};
use plenty_ui::settings::{self, ids, Page, Row, Section};

use crate::{confirm, now_ms, s, say, show_settings, work, MusicWindow, Ui};

/// What the pages remember while they're open (the screen's thread only).
#[derive(Default)]
struct Here {
    pair_stop: Option<Arc<AtomicBool>>,
    pair_answer: Option<std::sync::mpsc::Sender<bool>>,
    offers: Vec<(PairOffer, String)>,
    offers_at: i64,
    looking: bool,
    unpairing: Option<String>,
    running: bool,
}

thread_local! {
    static HERE: RefCell<Here> = RefCell::new(Here::default());
}

fn here<R>(f: impl FnOnce(&mut Here) -> R) -> R {
    HERE.with(|h| f(&mut h.borrow_mut()))
}

fn problem_words(p: &PairProblem) -> String {
    match p {
        PairProblem::NoWifi => w("plenty_sync_no_wifi"),
        PairProblem::NotACode => w("plenty_sync_not_a_code"),
        PairProblem::OtherApp(a) => fill("plenty_sync_other_app", &[a]),
        PairProblem::CantConnect => w("plenty_sync_cant_connect"),
        PairProblem::Itself => w("plenty_sync_itself"),
        PairProblem::NotPaired | PairProblem::Stopped => w("plenty_sync_not_paired"),
    }
}

/// How often the paired phones meet, minutes.
fn every(st: &Ui) -> i64 {
    st.k.state
        .get("other_sync_every")
        .and_then(|v| v.as_int())
        .filter(|m| *m >= 15)
        .unwrap_or(60)
}

/// The next background sync with your other phones, at the next whole interval on the clock.
pub(crate) fn schedule(st: &Ui) {
    let phone = st.phone.as_ref();
    if let Some(keep) = phone.sync_keep() {
        if let Some(ms) = music_logic::devices::delay_ms(phone, &keep, every(st)) {
            phone.run_later(music_logic::devices::JOB, ms / 1000);
        }
    }
}

fn status_of(st: &Ui) -> Option<settings::OtherSync> {
    let keep = st.phone.sync_keep()?;
    let now = now_ms();
    let s = keep.status();
    let paired = keep
        .pairs(now)
        .into_iter()
        .map(|p| settings::Paired {
            last: s.pair_sync.get(&p.id).copied().unwrap_or(0),
            problem: s.pair_problem.get(&p.id).cloned(),
            name: p.name,
        })
        .collect();
    Some(settings::OtherSync {
        app: w("app_name"),
        phone: true,
        folder: false,
        paired,
        running: here(|h| h.running) || runner::running(&keep),
        folder_name: None,
        lock: keep.lock().name().into(),
        folder_last: 0,
        folder_problem: None,
        every: every(st),
        now,
    })
}

/// Other ways to sync's pages, or None.
pub(crate) fn page(st: &Ui, id: &str) -> Option<Page> {
    if ![ids::OTHER_SYNC, settings::PHONE, "pair"].contains(&id) {
        return None;
    }
    let o = status_of(st)?;
    match id {
        ids::OTHER_SYNC => Some(settings::other_sync(&o)),
        settings::PHONE => {
            let mut p = settings::phone_sync(&o);
            let offers = here(|h| h.offers.clone());
            if !offers.is_empty() {
                let rows = offers
                    .iter()
                    .map(|(o, app)| Row::Action {
                        title: if o.pairing.name.is_empty() {
                            "?".into()
                        } else {
                            o.pairing.name.clone()
                        },
                        info: Some(fill("plenty_sync_offer_info", &[app])),
                        id: "use_offer",
                        value: Some(w("plenty_sync_offer_use")),
                        danger: false,
                        icon: None,
                    })
                    .collect();
                let at = p.sections.len().min(2);
                p.sections.insert(
                    at,
                    Section {
                        label: Some(w("plenty_sync_offers")),
                        rows,
                    },
                );
            }
            Some(p)
        }
        _ => Some(settings::pair_page(&w("app_name"))),
    }
}

/// Opening the phone page: looks up the sister apps' pairings (away from the screen) when older than a few seconds.
fn look_for_offers(st: &Ui) {
    let phone = st.phone.as_ref();
    let Some(keep) = phone.sync_keep() else {
        return;
    };
    if here(|h| h.looking || now_ms() - h.offers_at < 5_000) {
        return;
    }
    here(|h| h.looking = true);
    let mine: Vec<String> = keep
        .pairs(now_ms())
        .into_iter()
        .chain(keep.unpaired(now_ms()))
        .map(|p| p.id)
        .collect();
    phone.pair_offers(
        mine,
        Box::new(move |found| {
            work::back_sure(move |win, st| {
                let named: Vec<(PairOffer, String)> = found
                    .into_iter()
                    .map(|o| {
                        let app = st
                            .phone
                            .app_label(&o.from)
                            .unwrap_or_else(|| o.from.clone());
                        (o, app)
                    })
                    .collect();
                let changed = here(|h| {
                    let before: Vec<String> =
                        h.offers.iter().map(|(o, _)| o.pairing.id.clone()).collect();
                    let after: Vec<String> =
                        named.iter().map(|(o, _)| o.pairing.id.clone()).collect();
                    h.offers = named;
                    h.offers_at = now_ms();
                    h.looking = false;
                    before != after
                });
                if changed && win.get_screen() == 1 {
                    show_settings(win, st);
                }
            });
        }),
    );
}

fn open(win: &MusicWindow, st: &mut Ui, page: &str) {
    st.nav.open(page);
    if page == settings::PHONE {
        look_for_offers(st);
    }
    show_settings(win, st);
}

/// An action on these pages. True when it was one of these.
pub(crate) fn action(win: &MusicWindow, st: &mut Ui, id: &str) -> bool {
    match id {
        "open_phone" => open(win, st, settings::PHONE),
        "pair" => open(win, st, "pair"),
        "phone_sync_now" => sync_now(win, st),
        "pair_show" => pair_show(st),
        "pair_scan" => {
            st.phone.scan_code(
                &w("plenty_sync_scan_prompt"),
                Box::new(move |code| {
                    let Some(code) = code else { return };
                    work::back_sure(move |win, st| pair_scan(win, st, code));
                }),
            );
        }
        _ => return false,
    }
    true
}

/// A tapped row that's one of several of a kind (a paired phone, an offer), by its row in its section.
pub(crate) fn row_action(win: &MusicWindow, st: &mut Ui, id: &str, row: usize) -> bool {
    let Some(keep) = st.phone.sync_keep() else {
        return false;
    };
    match id {
        "unpair" => {
            let Some(p) = keep.pairs(now_ms()).into_iter().nth(row) else {
                return true;
            };
            here(|h| h.unpairing = Some(p.id.clone()));
            let name = p.name.clone();
            st.phone.pair_used_by(
                p.id.clone(),
                Box::new(move |others| {
                    work::back_sure(move |win, st| {
                        let title = fill("plenty_sync_unpair_title", &[&name]);
                        let body = if others.is_empty() {
                            fill("plenty_sync_unpair_body", &[&name])
                        } else {
                            format!(
                                "{} {}",
                                fill("plenty_sync_unpair_body", &[&name]),
                                fill(
                                    "plenty_sync_unpair_everywhere_info",
                                    &[&others.len().to_string()]
                                )
                            )
                        };
                        let then = if others.is_empty() {
                            "sync:unpair_here"
                        } else {
                            "sync:unpair_everywhere"
                        };
                        confirm(win, st, &title, &body, &w("plenty_sync_unpair"), true, then);
                    });
                }),
            );
            true
        }
        "use_offer" => {
            let Some((o, app)) = here(|h| h.offers.get(row).cloned()) else {
                return true;
            };
            here(|h| h.unpairing = Some(o.pairing.id.clone()));
            confirm(
                win,
                st,
                &fill("plenty_sync_offer_title", &[&o.pairing.name]),
                &fill(
                    "plenty_sync_offer_body",
                    &[&app, &w("app_name"), &o.pairing.name],
                ),
                &w("plenty_sync_offer_use"),
                false,
                "sync:use_offer",
            );
            true
        }
        _ => false,
    }
}

/// A confirm dialog's main button for these pages (`what` without its `sync:`).
pub(crate) fn confirmed(win: &MusicWindow, st: &mut Ui, what: &str) {
    let Some(keep) = st.phone.sync_keep() else {
        return;
    };
    match what {
        "pair_yes" => {
            if let Some(tx) = here(|h| h.pair_answer.take()) {
                let _ = tx.send(true);
            }
            say(win, st, &w("plenty_sync_waiting"), false);
        }
        "unpair_here" | "unpair_everywhere" => {
            if let Some(id) = here(|h| h.unpairing.take()) {
                keep.remove_pair(&id, true, now_ms());
                if what == "unpair_everywhere" {
                    st.phone.unpair_everywhere(id);
                }
            }
            show_settings(win, st);
        }
        "use_offer" => {
            let id = here(|h| h.unpairing.take());
            let offer = here(|h| {
                let o = h
                    .offers
                    .iter()
                    .find(|(o, _)| Some(&o.pairing.id) == id.as_ref())
                    .cloned();
                h.offers.retain(|(o, _)| Some(&o.pairing.id) != id.as_ref());
                o
            });
            if let Some((o, _)) = offer {
                match runner::use_pairing(&keep, &o.pairing, now_ms()) {
                    Err(e) => say(win, st, &e, false),
                    Ok(()) => sync_now(win, st),
                }
            }
            show_settings(win, st);
        }
        _ => {}
    }
}

/// A confirm dialog closed without its main button.
pub(crate) fn cancelled(what: &str) {
    match what {
        "pair_yes" => {
            if let Some(tx) = here(|h| h.pair_answer.take()) {
                let _ = tx.send(false);
            }
        }
        "unpair_here" | "unpair_everywhere" | "use_offer" => here(|h| h.unpairing = None),
        _ => {}
    }
}

fn sync_now(win: &MusicWindow, st: &mut Ui) {
    if here(|h| h.running) {
        return;
    }
    here(|h| h.running = true);
    say(win, st, &w("plenty_sync_syncing"), false);
    show_settings(win, st);
    st.phone.other_sync(
        runner::NOW_MS,
        true,
        Box::new(move |ran: Ran| {
            work::back_sure(move |win, st| {
                here(|h| h.running = false);
                let words = ran.problem.unwrap_or_else(|| w("plenty_sync_done"));
                say(win, st, &words, false);
                schedule(st);
                if ran.changed > 0 {
                    reload(st);
                }
                if win.get_screen() == 1 {
                    show_settings(win, st);
                }
            });
        }),
    );
}

/// The sources and pins as the sync left them on the phone.
pub(crate) fn reload(st: &mut Ui) {
    let Some(dir) = st.phone.app_dir() else {
        return;
    };
    let fresh = music_logic::keep::Kept::load(&dir, st.phone.as_ref());
    st.k.accounts = fresh.accounts;
    st.k.pins = fresh.pins;
    for id in music_logic::sources::old(&st.k, now_ms()) {
        work::refresh_source(st, &id);
    }
}

fn checker() -> Box<dyn Fn(String, String) -> bool + Send + Sync> {
    Box::new(move |name, code| {
        let (tx, rx) = std::sync::mpsc::channel::<bool>();
        work::back_sure(move |win, st| {
            here(|h| h.pair_answer = Some(tx));
            // the code has been used: it goes, and both people check the six digits
            win.set_dialog(0);
            let (title, body, yes, _no) = settings::pair_check(&name, &code);
            confirm(win, st, &title, &body, &yes, false, "sync:pair_yes");
        });
        rx.recv_timeout(std::time::Duration::from_secs(180))
            .unwrap_or(false)
    })
}

fn paired(win: &MusicWindow, st: &mut Ui, r: Result<String, PairProblem>) {
    here(|h| {
        h.pair_stop = None;
        h.pair_answer = None;
    });
    match r {
        Ok(name) => {
            let name = if name.is_empty() {
                w("plenty_sync_phone")
            } else {
                name
            };
            if st.nav.stack.last().map(String::as_str) == Some("pair") {
                st.nav.stack.pop();
            }
            show_settings(win, st);
            // both phones are here and on the same Wi-Fi now: the first sync straight away
            sync_now(win, st);
            say(win, st, &fill("plenty_sync_paired_with", &[&name]), false);
        }
        Err(PairProblem::Stopped) => {}
        Err(p) => {
            if win.get_dialog() == 9 {
                win.set_dialog(0);
            }
            say(win, st, &problem_words(&p), false);
        }
    }
}

fn pair_show(st: &mut Ui) {
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(old) = here(|h| h.pair_stop.replace(stop.clone())) {
        old.store(true, Ordering::Relaxed);
    }
    st.phone.pair(
        None,
        Box::new(move |link| {
            work::back_sure(move |win, _st| {
                if let Some(img) = crate::more::qr_image(&link) {
                    win.set_qr(img);
                }
                win.set_qr_title(s(&w("plenty_sync_pair_title")));
                win.set_qr_label(s(&w("plenty_sync_pair_title")));
                win.set_qr_hint(s(&fill("plenty_sync_qr_hint", &[&w("app_name")])));
                win.set_qr_done(s(&w("cancel")));
                win.set_dialog(9);
            });
        }),
        checker(),
        stop,
        Box::new(move |r| work::back_sure(move |win, st| paired(win, st, r))),
    );
}

fn pair_scan(win: &MusicWindow, st: &mut Ui, code: String) {
    say(win, st, &w("plenty_sync_connecting"), false);
    st.phone.pair(
        Some(code),
        Box::new(|_| {}),
        checker(),
        Arc::new(AtomicBool::new(false)),
        Box::new(move |r| work::back_sure(move |win, st| paired(win, st, r))),
    );
}

/// The code was closed before anyone paired: nobody can use it any more.
pub(crate) fn code_closed() {
    if let Some(stop) = here(|h| h.pair_stop.take()) {
        stop.store(true, Ordering::Relaxed);
    }
}
