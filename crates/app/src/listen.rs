//! Listen's microphone and its answers (handover §5.7, §8.5): tap to listen, tap again to stop. The shell's recorder
//! pieces read the microphone (16 kHz mono) only while this screen listens; the chosen song finder is asked at 4, 8
//! and 12 seconds until it knows. Music playing in the app pauses meanwhile and carries on after. A find shows as a
//! card: Play (in the library) or Request (not), the links to the services chosen, Listen again.

use std::sync::{Arc, Mutex};

use music::listen::Found;
use music_logic::listen::{Outcome, ASK_AT};

use music_logic::{fill, w};

use crate::{model, s, say, work, MusicWindow, Ui};

/// While the microphone is on.
pub struct Listening {
    pcm: Arc<Mutex<Vec<i16>>>,
    asked: usize,
    busy: bool,
    was_playing: bool,
    _timer: slint::Timer,
}

/// What the screen shows besides the button: a find, or the words of how it ended.
#[derive(Debug, Clone, Default)]
pub struct Shown {
    /// The song named (or a find tapped in the list).
    pub found: Option<Found>,
    /// How it ended otherwise: (big words, the line under).
    pub said: Option<(String, String)>,
}

/// The most it listens, seconds.
const MOST: usize = 13;

/// The big button: starts listening, or stops.
pub fn tap(win: &MusicWindow, st: &mut Ui) {
    if st.listening.is_some() {
        stop(win, st);
        return;
    }
    start(win, st);
}

/// Starts listening (the tile and Music's own widget start it straight away).
pub fn start(win: &MusicWindow, st: &mut Ui) {
    st.shown = Shown::default();
    if !st.phone.can_record() {
        st.phone.ask("microphone");
        say(win, st, &w("mu_perm_mic"), false);
        return;
    }
    let pcm = Arc::new(Mutex::new(Vec::<i16>::new()));
    let sink = pcm.clone();
    let opened = st.phone.mic(Some(Box::new(move |p: &[i16]| {
        if let Ok(mut v) = sink.lock() {
            if v.len() < MOST * music::listen::RATE as usize + 16_000 {
                v.extend_from_slice(p);
            }
        }
    })));
    if let Err(why) = opened {
        st.shown.said = Some((w("mu_went_wrong"), why));
        crate::show_listen(win, st);
        return;
    }
    // the music pauses while Listen listens
    let was_playing = st.player.playing;
    if was_playing {
        st.player.playing = false;
        crate::started(win, st);
    }
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(250),
        || work::back(poll),
    );
    st.listening = Some(Listening {
        pcm,
        asked: 0,
        busy: false,
        was_playing,
        _timer: timer,
    });
    crate::show_listen(win, st);
}

/// Stops the microphone; the music carries on if it was playing.
pub fn stop(win: &MusicWindow, st: &mut Ui) {
    let Some(l) = st.listening.take() else {
        return;
    };
    let _ = st.phone.mic(None);
    win.set_l_level(0.0);
    if l.was_playing {
        st.player.playing = true;
        crate::started(win, st);
    }
    if win.get_screen() == 12 {
        crate::show_listen(win, st);
    }
}

/// Every quarter second while listening: the ring follows the sound, and the song finder is asked when it's time.
fn poll(win: &MusicWindow, st: &mut Ui) {
    let Some(l) = st.listening.as_mut() else {
        return;
    };
    let (len, level) = match l.pcm.lock() {
        Ok(v) => {
            let tail = v.get(v.len().saturating_sub(4_000)..).unwrap_or(&[]);
            let sum: f64 = tail.iter().map(|x| f64::from(*x).powi(2)).sum();
            let rms = (sum / tail.len().max(1) as f64).sqrt() / 32_768.0;
            (v.len(), (rms * 6.0).min(1.0) as f32)
        }
        Err(_) => (0, 0.0),
    };
    win.set_l_level(level);
    let rate = music::listen::RATE as usize;
    if l.busy {
        return;
    }
    if let Some(at) = ASK_AT.get(l.asked) {
        if len >= *at as usize * rate {
            l.asked += 1;
            l.busy = true;
            let clip: Vec<i16> = l.pcm.lock().map(|v| v.clone()).unwrap_or_default();
            ask(st, clip);
        }
    } else if len >= MOST * rate {
        stop(win, st);
        st.shown.said = Some((w("mu_no_match"), w("mu_no_match_line")));
        crate::show_listen(win, st);
    }
}

/// Asks the song finder away from the screen; its keys are opened here (they're locked with the phone's key).
fn ask(st: &mut Ui, clip: Vec<i16>) {
    let mut k = st.k.clone();
    for key in ["audd_token", "acr_key", "acr_secret"] {
        let plain = st.k.secret(st.phone.as_ref(), key);
        if !plain.is_empty() {
            k.secrets.insert(key.to_string(), plain);
        }
    }
    let outside = work::Outside::of(st.phone.as_ref());
    let http = st.http.clone();
    std::thread::spawn(move || {
        let check: fn(&str) -> bool = music_logic::net::allowed;
        let got = music_logic::listen::recognise(&k, &outside, &http, &check, &clip);
        work::back_sure(move |w, u| answered(w, u, got, clip));
    });
}

fn answered(win: &MusicWindow, st: &mut Ui, got: Outcome, clip: Vec<i16>) {
    let last = match st.listening.as_mut() {
        Some(l) => {
            l.busy = false;
            l.asked >= ASK_AT.len()
        }
        // stopped meanwhile
        None => return,
    };
    match got {
        Outcome::Found(f) => {
            stop(win, st);
            let f = *f;
            let _ = music_logic::listen::keep(&mut st.k, f.clone());
            st.shown.found = Some(f);
        }
        Outcome::NoMatch if !last => return,
        Outcome::NoMatch => {
            stop(win, st);
            st.shown.said = Some((w("mu_no_match"), w("mu_no_match_line")));
        }
        Outcome::NoInternet => {
            stop(win, st);
            let kept = music_logic::listen::wait(&st.k, st.phone.as_ref(), &clip).unwrap_or(false);
            st.shown.said = Some((
                w("mu_no_internet"),
                if kept {
                    w("mu_save_offline_info")
                } else {
                    w("mu_check_connection")
                },
            ));
        }
        Outcome::Problem(why) => {
            stop(win, st);
            st.shown.said = Some((w("mu_went_wrong"), why));
        }
    }
    crate::show_listen(win, st);
}

/// The services' links for a find: (name, address).
fn links(st: &Ui, f: &Found) -> Vec<(String, String)> {
    let on: Vec<String> = st.k.prefs.set("link_services").into_iter().collect();
    music::listen::links_for(f, &on, &[])
        .into_iter()
        .map(|(_, name, link)| (name, link))
        .collect()
}

/// The screen's state: listening, a find, or how it ended.
pub fn show(win: &MusicWindow, st: &mut Ui) {
    let listening = st.listening.is_some();
    win.set_l_listening(listening);
    let found = st.shown.found.clone();
    win.set_l_title(s(&w(if found.is_some() {
        "mu_found_it"
    } else {
        "mu_listen"
    })));
    if listening {
        win.set_l_big(s(&w("mu_listening")));
        win.set_l_line(s(&w("mu_listening_line")));
    } else if let Some((big, line)) = st.shown.said.clone() {
        win.set_l_big(s(&big));
        win.set_l_line(s(&line));
    } else {
        win.set_l_big(s(&w("mu_tap_listen")));
        win.set_l_line(s(&w("mu_tap_listen_line")));
    }
    win.set_l_found(found.is_some());
    let Some(f) = found else {
        return;
    };
    win.set_l_found_title(s(&f.title));
    win.set_l_found_artist(s(&f.artist));
    let album = [f.album.clone(), f.year.clone()]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    win.set_l_found_album(s(&album));
    let in_library = f.library_key.as_ref().and_then(|k| st.k.track(k)).map(|t| {
        st.k.account(&t.source_id)
            .map(|a| a.name.clone())
            .unwrap_or_default()
    });
    win.set_l_in_library(in_library.is_some());
    win.set_l_found_badge(s(&in_library
        .map(|src| fill("mu_in_library", &[&src]))
        .unwrap_or_default()));
    win.set_l_links_label(s(&w(if f.library_key.is_some() {
        "mu_also_open"
    } else {
        "mu_not_in_library_open"
    })));
    let names: Vec<slint::SharedString> = links(st, &f).into_iter().map(|(n, _)| s(&n)).collect();
    win.set_l_links(model(names));
}

/// Play: the find's song from the library.
pub fn play(win: &MusicWindow, st: &mut Ui) {
    if let Some(key) = st.shown.found.as_ref().and_then(|f| f.library_key.clone()) {
        crate::play_keys(win, st, vec![key], 0, &w("mu_listen"), false);
    }
}

/// Request: asks the household's server for the song (Plenty Connect).
pub fn request(win: &MusicWindow, st: &mut Ui) {
    if let Some(f) = st.shown.found.clone() {
        crate::more::request_songs(win, st, vec![(f.title, f.artist, f.album, f.isrc)]);
    }
}

/// A link to another service.
pub fn link(win: &MusicWindow, st: &mut Ui, i: usize) {
    let _ = win;
    if let Some(f) = st.shown.found.clone() {
        if let Some((_, url)) = links(st, &f).get(i) {
            st.phone.open_link(url);
        }
    }
}

/// A find in the list, shown as found.
pub fn show_find(win: &MusicWindow, st: &mut Ui, i: usize) {
    if let Some(f) = st.k.finds.get(i).cloned() {
        st.shown = Shown {
            found: Some(music_logic::listen::with_library(&st.k, f)),
            said: None,
        };
        show(win, st);
    }
}
