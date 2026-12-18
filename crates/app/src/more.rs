//! The second pass's screens and work (handover §5.9, §5.10, §8.4, §8.8): downloads and smart downloads; playlists
//! made, edited, shared, exported, imported and deleted to the bin with Undo (family answer 36); Play on (Music
//! Assistant, DLNA); Jam; car mode; the server's lyrics; opening the app at a place (the widgets, the tile, a link);
//! Plenty Clock's wake-up music. Pages of rows are drawn on screen 15 (plenty-ui's `SettingsList`), car mode on 16.

use std::sync::Arc;

use music::matching::Level;
use music::model::{Playlist, Track};
use music::playon::Speaker;
use music::prefs::Val;
use music_logic::jam::{Running, Told};
use music_logic::keep::{Binned, Kept};
use music_logic::phone::Phone;
use music_logic::playlists::{self, Matched};
use music_logic::sources::Net;
use music_logic::{count, downloads, fill, w};
use plenty_ui::settings::{make, Row, Section};

use crate::work::{self, Outside};
use crate::{model, s, strings, Asking, MTile, MusicWindow, Ui};

/// The second pass's state, kept in [`Ui`].
#[derive(Default)]
pub struct More {
    page: Option<PageOpen>,
    jam: Option<Running>,
    jam_started: i64,
    pub(crate) speaker: Option<Speaker>,
    sent: Option<(String, bool)>,
    remote_was_playing: bool,
    remote_checked: i64,
    ma_state: String,
    ma: Vec<Speaker>,
    dlna_state: String,
    dlna: Vec<Speaker>,
    import: Option<Import>,
    share: Option<Share>,
    downloading: bool,
    dl_done: usize,
    dl_total: usize,
    choose_ids: Vec<String>,
    /// Chosen playlists' picker while it's open: (key, name, ticked).
    ticks: Vec<(String, String, bool)>,
    car_tiles: Vec<String>,
    menu_key: String,
}

#[derive(Default, Clone)]
struct PageOpen {
    key: String,
    actions: Vec<Vec<String>>,
    buttons: Vec<String>,
}

struct Import {
    name: String,
    source: String,
    parsed: music::playlists::Parsed,
    songs: Vec<Matched>,
}

struct Share {
    playlist: Playlist,
    people: Vec<(String, String, i64)>,
    was: Vec<i64>,
}

// ------------------------------------------------------------------ Chosen playlists and the custom equaliser

/// Smart downloads' Chosen playlists (0.20.4's `pickPlaylists`): a tick for each playlist, or "No playlists yet".
pub fn pick_playlists(win: &MusicWindow, st: &mut Ui) {
    let choices = downloads::playlist_choices(&st.k);
    if choices.is_empty() {
        crate::say(win, st, &w("mu_no_playlists_yet"), false);
        return;
    }
    st.more.ticks = choices;
    win.set_ticks_title(s(&w("mu_keep_these_playlists")));
    show_ticks(win, st);
    win.set_dialog(31);
}

fn show_ticks(win: &MusicWindow, st: &Ui) {
    let rows: Vec<crate::TickRowData> = st
        .more
        .ticks
        .iter()
        .map(|(_, name, ticked)| crate::TickRowData {
            title: s(name),
            line: s(""),
            ticked: *ticked,
            own: false,
            remove_spoken: s(""),
        })
        .collect();
    win.set_ticks(model(rows));
}

/// A playlist ticked or unticked in the picker.
pub fn tick_toggled(win: &MusicWindow, st: &mut Ui, i: i32) {
    if let Some(t) = st.more.ticks.get_mut(i.max(0) as usize) {
        t.2 = !t.2;
    }
    show_ticks(win, st);
}

/// The picker's Save: the chosen playlists kept, and smart downloads works out what to keep now.
pub fn ticks_saved(win: &MusicWindow, st: &mut Ui) {
    let shown: Vec<(String, bool)> = std::mem::take(&mut st.more.ticks)
        .into_iter()
        .map(|(key, _, ticked)| (key, ticked))
        .collect();
    if let Err(e) = downloads::choose_playlists(&mut st.k, &shown) {
        crate::say(win, st, &e, false);
    }
    crate::show_settings(win, st);
    smart(st);
}

/// The custom equaliser for what's playing now (0.20.4's "Custom (This phone)" sliders).
pub fn open_eq(win: &MusicWindow, st: &mut Ui) {
    let (out, levels) = music_logic::pages::eq_custom(&st.k, st.phone.as_ref());
    let bands: Vec<crate::MBand> = music::prefs::BANDS
        .iter()
        .zip(levels)
        .map(|(hz, level)| {
            let (short, spoken) = if *hz >= 1000.0 {
                let k = format!("{}", hz / 1000.0);
                (format!("{k} kHz"), fill("mu_kilohertz", &[&k]))
            } else {
                let n = format!("{hz}");
                (format!("{n} Hz"), fill("mu_hertz", &[&n]))
            };
            crate::MBand {
                label: s(&short),
                spoken: s(&spoken),
                level,
            }
        })
        .collect();
    win.set_eq_title(s(&fill("mu_custom_for", &[&out])));
    win.set_eq_note(s(&if st.k.prefs.on("eq_on") {
        w("mu_custom_line")
    } else {
        w("mu_eq_off_note")
    }));
    win.set_eq_bands(model(bands));
    win.set_dialog(32);
}

/// A slider let go: its band kept, Custom made this output's sound, and heard straight away.
pub fn eq_band_set(win: &MusicWindow, st: &mut Ui, band: i32, db: f32) {
    let phone = st.phone.clone();
    if let Err(e) =
        music_logic::pages::eq_custom_band(&mut st.k, phone.as_ref(), band.max(0) as usize, db)
    {
        crate::say(win, st, &e, false);
    }
    crate::sound::apply_eq(&st.k, phone.as_ref());
}

// ------------------------------------------------------------------ small helpers

/// Runs network work away from the screen's thread, then `then` on it with the answer.
fn net_job<R: Send + 'static>(
    st: &mut Ui,
    job: impl FnOnce(&mut Kept, &Outside, &Net<'_>) -> R + Send + 'static,
    then: impl FnOnce(&MusicWindow, &mut Ui, R) + Send + 'static,
) {
    let mut k = st.k.clone();
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = work::net_of(&st.http);
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let r = job(&mut k, &outside, &n);
        work::back(move |w, u| then(w, u, r));
    });
}

pub(crate) fn choose(
    win: &MusicWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    options: Vec<(String, String)>,
    chosen: usize,
) {
    st.asking = Asking::Own(what.to_string());
    st.more.choose_ids = options.iter().map(|(id, _)| id.clone()).collect();
    let names: Vec<String> = options.into_iter().map(|(_, n)| n).collect();
    win.set_choice_title(s(title));
    win.set_choice_options(strings(&names));
    win.set_choice_index(chosen as i32);
    win.set_dialog(1);
}

fn ask(win: &MusicWindow, st: &mut Ui, what: &str, title: &str, text: &str) {
    crate::ask_text(
        win,
        st,
        Asking::Own(what.to_string()),
        title,
        "",
        text,
        false,
    );
}

/// A QR code as Slint shows it.
pub fn qr_image(text: &str) -> Option<slint::Image> {
    let (wd, ht, px) = plenty_ui::qr::rgba(text, 6)?;
    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, wd, ht);
    Some(slint::Image::from_rgba8(buf))
}

fn playlist_of(k: &Kept, key: &str) -> Option<Playlist> {
    k.merged(None)
        .playlists
        .into_iter()
        .chain(k.libraries.iter().flat_map(|l| l.playlists.clone()))
        .find(|p| p.key() == key)
}

/// The playlist open now, with its songs as the server gave them.
fn opened_playlist(st: &Ui) -> Option<(Playlist, Vec<Track>)> {
    let key = st.opened.last()?.strip_prefix("playlist:")?.to_string();
    let p = playlist_of(&st.k, &key)?;
    let songs = st.playlist_songs.get(&key).cloned().unwrap_or_default();
    Some((p, songs))
}

fn line_row(title: &str, line: &str, value: Option<&str>, act: &str) -> (Row, String) {
    let r = make::action(title, None, "x", value, false);
    (
        if line.is_empty() { r } else { r.lined(line) },
        act.to_string(),
    )
}

fn note_row(text: &str) -> (Row, String) {
    (make::note(text), String::new())
}

fn toggle_row(title: &str, on: bool, act: &str) -> (Row, String) {
    (make::toggle(title, None, "x", on, None), act.to_string())
}

// ------------------------------------------------------------------ pages of rows (screen 15)

/// A section's rows, each with what tapping it does.
type Rows = Vec<(Row, String)>;

/// What a page shows.
#[derive(Default)]
struct View {
    title: String,
    header: String,
    line: String,
    qr: Option<String>,
    sections: Vec<(Option<String>, Rows)>,
    buttons: Vec<(String, String)>,
    note: String,
    more: bool,
}

/// Opens one of Music's pages: `playon`, `jam`, `import`, `share`.
pub fn open_page(win: &MusicWindow, st: &mut Ui, key: &str) {
    if win.get_screen() != 15 {
        crate::push_screen(win, st, 15);
    }
    st.more.page = Some(PageOpen {
        key: key.into(),
        ..PageOpen::default()
    });
    show_page(win, st);
}

/// Draws the open page again.
pub fn show_page(win: &MusicWindow, st: &mut Ui) {
    let Some(key) = st.more.page.as_ref().map(|p| p.key.clone()) else {
        return;
    };
    let v = match key.as_str() {
        "playon" => playon_view(st),
        "jam" => jam_view(st),
        "import" => import_view(st),
        "share" => share_view(st),
        _ => View::default(),
    };
    let mut actions = Vec::new();
    let mut sections: Vec<Section> = Vec::new();
    for (label, rows) in v.sections {
        if rows.is_empty() {
            continue;
        }
        actions.push(rows.iter().map(|r| r.1.clone()).collect());
        sections.push(make::section(
            label.as_deref(),
            rows.into_iter().map(|r| r.0).collect(),
        ));
    }
    let page = make::page(&key, &v.title, "", sections);
    win.set_pg_title(s(&v.title));
    win.set_pg_header(s(&v.header));
    win.set_pg_line(s(&v.line));
    let qr = v.qr.as_deref().and_then(qr_image);
    win.set_pg_has_qr(qr.is_some());
    win.set_pg_qr(qr.unwrap_or_default());
    win.set_pg_qr_label(s("Code for guests to scan"));
    win.set_pg_sections(crate::settings_sections(&page));
    let labels: Vec<String> = v.buttons.iter().map(|b| b.0.clone()).collect();
    win.set_pg_buttons(strings(&labels));
    win.set_pg_note(s(&v.note));
    win.set_pg_has_more(v.more);
    if let Some(p) = st.more.page.as_mut() {
        p.actions = actions;
        p.buttons = v.buttons.into_iter().map(|b| b.1).collect();
    }
}

/// A row on the page was tapped.
pub fn page_tapped(win: &MusicWindow, st: &mut Ui, sec: usize, row: usize) {
    let act = st
        .more
        .page
        .as_ref()
        .and_then(|p| p.actions.get(sec))
        .and_then(|r| r.get(row))
        .cloned()
        .unwrap_or_default();
    act_on(win, st, &act);
}

/// A button on the page was pressed.
pub fn page_button(win: &MusicWindow, st: &mut Ui, i: usize) {
    let act = st
        .more
        .page
        .as_ref()
        .and_then(|p| p.buttons.get(i))
        .cloned()
        .unwrap_or_default();
    act_on(win, st, &act);
}

/// Back from a page.
pub fn page_back(win: &MusicWindow, st: &mut Ui) {
    let key = st.more.page.take().map(|p| p.key).unwrap_or_default();
    crate::screen_back(win, st);
    if key == "jam" && st.more.jam.is_some() {
        crate::say(win, st, &w("mu_jam_keeps_going"), false);
    }
}

/// The page's ⋮.
pub fn page_more(win: &MusicWindow, st: &mut Ui) {
    let key = st
        .more
        .page
        .as_ref()
        .map(|p| p.key.clone())
        .unwrap_or_default();
    if key == "jam" {
        crate::open_menu(
            win,
            st,
            crate::MenuFor::Page,
            vec![(w("mu_end_jam"), true, "jam_end".into())],
            true,
        );
    }
}

/// An item from a page's ⋮.
pub fn page_menu(win: &MusicWindow, st: &mut Ui, id: &str) {
    act_on(win, st, id);
}

fn act_on(win: &MusicWindow, st: &mut Ui, act: &str) {
    match act {
        "" => {}
        "phone" | "back_to_phone" => back_to_phone(win, st),
        "remote_next" => remote_next(win, st),
        "remote_volume" => {
            let opts = (0..=10)
                .map(|i| ((i * 10).to_string(), format!("{}%", i * 10)))
                .collect();
            choose(win, st, "volume", &w("mu_volume"), opts, 5);
        }
        "ma_setup" => {
            st.nav = plenty_ui::shared::Nav::default();
            st.nav.open(music_logic::pages::SPEAKERS);
            crate::push_screen(win, st, 1);
            crate::show_settings(win, st);
        }
        "look_again" => find_speakers(win, st),
        "jam_skip" => {
            let on = !st.k.prefs.on("jam_skip");
            st.k.prefs.put("jam_skip", Val::Bool(on));
            let _ = st.k.save_state();
            jam_sync(st);
            show_page(win, st);
        }
        "jam_max" => {
            let now = st.k.prefs.int("jam_max").clamp(1, 10);
            let opts = (1..=10).map(|i| (i.to_string(), i.to_string())).collect();
            choose(
                win,
                st,
                "jam_max",
                &w("mu_jam_each"),
                opts,
                (now - 1) as usize,
            );
        }
        "jam_end" => {
            if let Some(j) = st.more.jam.take() {
                j.stop();
            }
            page_back(win, st);
        }
        "import_name" => {
            let n = st
                .more
                .import
                .as_ref()
                .map(|i| i.name.clone())
                .unwrap_or_default();
            ask(win, st, "import_name", &w("mu_change_name"), &n);
        }
        "import_server" => {
            let servers = playlists::servers(&st.k);
            let at = st
                .more
                .import
                .as_ref()
                .and_then(|i| servers.iter().position(|x| x.0 == i.source))
                .unwrap_or(0);
            choose(win, st, "import_server", &w("mu_which_server"), servers, at);
        }
        "import_make" => import_make(win, st),
        "import_request_all" => {
            let all: Vec<Wish> = st
                .more
                .import
                .as_ref()
                .map(|i| {
                    i.songs
                        .iter()
                        .filter(|m| m.level == Level::None)
                        .map(wish_of)
                        .collect()
                })
                .unwrap_or_default();
            request_songs(win, st, all);
        }
        a if a.starts_with("request:") => {
            let i: usize = a
                .strip_prefix("request:")
                .unwrap_or("")
                .parse()
                .unwrap_or(0);
            let one: Vec<Wish> = st
                .more
                .import
                .as_ref()
                .and_then(|x| x.songs.get(i))
                .map(wish_of)
                .into_iter()
                .collect();
            request_songs(win, st, one);
        }
        "share_save" => share_save(win, st),
        a if a.starts_with("speaker:") => {
            let id = a.strip_prefix("speaker:").unwrap_or("");
            let sp = st
                .more
                .ma
                .iter()
                .chain(st.more.dlna.iter())
                .find(|x| x.id == id)
                .cloned();
            if let Some(sp) = sp {
                use_speaker(win, st, sp);
            }
        }
        a if a.starts_with("near:") || a.starts_with("found:") => {
            let i: usize = a
                .split(':')
                .nth(1)
                .and_then(|x| x.parse().ok())
                .unwrap_or(0);
            if let Some(m) = st.more.import.as_mut().and_then(|x| x.songs.get_mut(i)) {
                m.left_out = !m.left_out;
            }
            show_page(win, st);
        }
        a if a.starts_with("share:") => {
            let i: usize = a.strip_prefix("share:").unwrap_or("").parse().unwrap_or(0);
            let now = st
                .more
                .share
                .as_ref()
                .and_then(|x| x.people.get(i))
                .map(|p| p.2)
                .unwrap_or(0);
            st.more.menu_key = i.to_string();
            let opts = vec![
                ("0".into(), w("mu_cant_see")),
                ("1".into(), w("mu_can_listen")),
                ("2".into(), w("mu_can_change")),
            ];
            choose(win, st, "share_level", &w("mu_sharing"), opts, now as usize);
        }
        _ => {}
    }
}

/// A choice from one of this module's dialogs.
pub fn chose(win: &MusicWindow, st: &mut Ui, what: &str, i: i32) {
    if i < 0 {
        return;
    }
    let Some(id) = st.more.choose_ids.get(i as usize).cloned() else {
        return;
    };
    match what {
        "pc_server" => crate::fromconnect::server_chosen(win, st, &id),
        "car_playlist" => {
            let name = playlist_of(&st.k, &id).map(|p| p.name).unwrap_or_default();
            net_job(
                st,
                move |k, o, n| {
                    playlist_of(k, &id)
                        .and_then(|p| music_logic::sources::playlist_tracks(k, o, n, &p).ok())
                        .map(|v| v.iter().map(Track::key).collect::<Vec<String>>())
                        .unwrap_or_default()
                },
                move |w, u, keys| {
                    if keys.is_empty() {
                        crate::say(w, u, &music_logic::w("mu_cant_play"), false);
                        return;
                    }
                    crate::play_keys(w, u, keys, 0, &name, false);
                    if w.get_screen() == 16 {
                        show_car(w, u);
                    }
                },
            );
        }
        "pc_user" => crate::fromconnect::user_chosen(win, st, &id),
        "volume" => {
            let v: i64 = id.parse().unwrap_or(50);
            if let Some(sp) = st.more.speaker.clone() {
                net_job(
                    st,
                    move |_, _, n| music_logic::playon::volume(n.http, n.check, &sp, v),
                    |w, u, r| {
                        if let Err(e) = r {
                            crate::say(w, u, &e, false);
                        }
                    },
                );
            }
        }
        "jam_max" => {
            st.k.prefs.put("jam_max", Val::Int(id.parse().unwrap_or(3)));
            let _ = st.k.save_state();
            jam_sync(st);
            show_page(win, st);
        }
        "import_server" => {
            if let Some(imp) = st.more.import.as_mut() {
                imp.source = id;
            }
            rematch(st);
            if win.get_screen() == 15 {
                show_page(win, st);
            } else {
                open_page(win, st, "import");
            }
        }
        "share_level" => {
            let at: usize = st.more.menu_key.parse().unwrap_or(0);
            if let Some(p) = st.more.share.as_mut().and_then(|x| x.people.get_mut(at)) {
                p.2 = id.parse().unwrap_or(0);
            }
            show_page(win, st);
        }
        "add_to" => add_to_playlist(win, st, &id),
        "new_server" => {
            st.more.menu_key = format!("new:{id}");
            ask(win, st, "new_name", &w("mu_new_playlist"), "");
        }
        "export" => export(win, st, &id),
        "public" => {
            if let Some((p, _)) = opened_playlist(st) {
                let public = id == "public";
                net_job(
                    st,
                    move |k, o, n| playlists::set_public(k, o, n, &p, public),
                    move |w, u, r| match r {
                        Ok(()) => crate::say(
                            w,
                            u,
                            &w_(if public {
                                "mu_made_public"
                            } else {
                                "mu_made_private"
                            }),
                            false,
                        ),
                        Err(e) => crate::say(w, u, &e, false),
                    },
                );
            }
        }
        _ => {}
    }
}

fn w_(k: &str) -> String {
    w(k)
}

/// Words typed into one of this module's dialogs.
pub fn typed(win: &MusicWindow, st: &mut Ui, what: &str, text: &str) {
    let t = text.trim().to_string();
    if t.is_empty() {
        return;
    }
    match what {
        "import_name" => {
            if let Some(i) = st.more.import.as_mut() {
                i.name = t;
            }
            show_page(win, st);
        }
        "new_name" => {
            let source = st
                .more
                .menu_key
                .strip_prefix("new:")
                .unwrap_or("")
                .to_string();
            let keys = ADDING.with(|a| std::mem::take(&mut *a.borrow_mut()));
            make_playlist(win, st, &source, &t, keys);
        }
        "rename" => {
            if let Some((p, _)) = opened_playlist(st) {
                let name = t.clone();
                net_job(
                    st,
                    {
                        let p = p.clone();
                        let name = name.clone();
                        move |k, o, n| playlists::rename(k, o, n, &p, &name)
                    },
                    move |w, u, r| match r {
                        Ok(()) => {
                            if let Some(l) =
                                u.k.libraries
                                    .iter_mut()
                                    .find(|l| l.source_id == p.source_id)
                            {
                                if let Some(x) = l.playlists.iter_mut().find(|x| x.id == p.id) {
                                    x.name = name.clone();
                                }
                            }
                            let _ = u.k.save_library(&p.source_id);
                            crate::refresh(w, u);
                        }
                        Err(e) => crate::say(w, u, &e, false),
                    },
                );
            }
        }
        _ => {}
    }
}

thread_local! {
    /// The songs "Add to a playlist" is adding.
    static ADDING: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A confirmation from one of this module's dialogs (`more:<what>`).
pub fn confirmed(win: &MusicWindow, st: &mut Ui, what: &str) {
    if what == "remove_downloads_opened" {
        let keys = st.opened_keys.clone();
        downloads::remove(&mut st.k, &keys);
        crate::refresh(win, st);
    }
}

// ------------------------------------------------------------------ playlists

/// The ⋮ items for the album, artist or playlist open now (handover §5.6).
pub fn opened_items(st: &Ui) -> Vec<(String, bool, String)> {
    let mut items = vec![
        (w("mu_play_next"), false, "play_next".to_string()),
        (w("mu_add_queue"), false, "add_queue".into()),
    ];
    let playlist = opened_playlist(st);
    if playlist.is_none() {
        items.push((w("mu_add_all_playlist"), false, "add_all".into()));
    }
    items.push((w("mu_share"), false, "share".into()));
    if let Some((p, _)) = playlist {
        let kind =
            st.k.account(&p.source_id)
                .map(|a| a.kind.clone())
                .unwrap_or_default();
        let server =
            st.k.account(&p.source_id)
                .map(|a| a.name.clone())
                .unwrap_or_default();
        if kind == "jellyfin" || kind == "emby" {
            items.push((
                fill("mu_share_on", &[&server]),
                false,
                "share_people".into(),
            ));
        } else if kind == "subsonic" {
            items.push((w("mu_public_private"), false, "public".into()));
        }
        items.push((w("mu_export_playlist"), false, "export".into()));
        if p.can_edit || kind == "subsonic" {
            items.push((w("mu_rename"), false, "rename".into()));
            items.push((w("mu_delete_playlist"), true, "delete".into()));
        }
    }
    items
}

/// One of the ⋮ items for the open album, artist or playlist (play next and add to queue are handled before).
pub fn opened_picked(win: &MusicWindow, st: &mut Ui, id: &str) {
    match id {
        "add_all" => {
            let keys = st.opened_keys.clone();
            pick_playlist(win, st, keys);
        }
        "share" => {
            if let Some(what) = st.opened.last().cloned() {
                let o = music_logic::views::open(&st.k, &what, None, None);
                let text = format!("{} · {}", o.title, o.line);
                st.phone.share_text(&o.title, &text);
            }
        }
        "share_people" => open_share(win, st),
        "public" => choose(
            win,
            st,
            "public",
            &w("mu_public_private"),
            vec![
                ("public".into(), w("mu_public")),
                ("private".into(), w("mu_private")),
            ],
            0,
        ),
        "export" => choose(
            win,
            st,
            "export",
            &w("mu_export_playlist"),
            vec![
                ("m3u".into(), "M3U".into()),
                ("csv".into(), "CSV".into()),
                ("jspf".into(), "JSPF".into()),
                ("xspf".into(), "XSPF".into()),
            ],
            0,
        ),
        "rename" => {
            let name = opened_playlist(st).map(|p| p.0.name).unwrap_or_default();
            ask(win, st, "rename", &w("mu_rename"), &name);
        }
        "delete" => delete_opened(win, st),
        _ => {}
    }
}

/// The song ⋯ items this module adds: Add to a playlist, and on an editable playlist Remove from this playlist.
pub fn song_items(st: &Ui, key: &str) -> Vec<(String, bool, String)> {
    let mut v = vec![(w("mu_add_to_playlist"), false, "add_playlist".to_string())];
    if win_on_playlist(st) && st.opened_keys.iter().any(|k| k == key) {
        v.push((
            w("mu_remove_from_playlist"),
            true,
            "remove_from_playlist".into(),
        ));
    }
    v
}

fn win_on_playlist(st: &Ui) -> bool {
    opened_playlist(st).is_some_and(|(p, _)| {
        p.can_edit
            || st
                .k
                .account(&p.source_id)
                .is_some_and(|a| a.kind == "subsonic")
    })
}

/// A song ⋯ item this module handles; false when it isn't one.
pub fn song_picked(win: &MusicWindow, st: &mut Ui, key: &str, id: &str) -> bool {
    match id {
        "add_playlist" => pick_playlist(win, st, vec![key.to_string()]),
        "remove_from_playlist" => {
            if let Some((p, songs)) = opened_playlist(st) {
                let at: Vec<usize> = songs
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.key() == key)
                    .map(|(i, _)| i)
                    .take(1)
                    .collect();
                let pk = p.key();
                net_job(
                    st,
                    move |k, o, n| playlists::remove_songs(k, o, n, &p, &songs, &at),
                    move |w, u, r| match r {
                        Ok(()) => {
                            u.playlist_songs.remove(&pk);
                            if let Some(p) = playlist_of(&u.k, &pk) {
                                work::fetch_playlist(u, p);
                            }
                            crate::say(w, u, &w_("mu_removed_from_playlist"), false);
                        }
                        Err(e) => crate::say(w, u, &e, false),
                    },
                );
            }
        }
        "download" => {
            let (on, waiting) = downloads::state_of(&st.k, key);
            if on || waiting {
                downloads::remove(&mut st.k, &[key.to_string()]);
                crate::refresh(win, st);
            } else {
                downloads::want(&mut st.k, &[key.to_string()]);
                start_downloads(win, st);
            }
        }
        _ => return false,
    }
    true
}

/// Asks which playlist songs go to (only playlists on their server that can change, and "New playlist").
fn pick_playlist(win: &MusicWindow, st: &mut Ui, keys: Vec<String>) {
    let sources: Vec<String> = keys
        .iter()
        .filter_map(|k| k.split_once('|').map(|(s, _)| s.to_string()))
        .collect();
    let mut opts: Vec<(String, String)> = vec![("new".into(), w("mu_new_playlist"))];
    for p in st.k.merged(None).playlists {
        let editable = p.can_edit
            || st
                .k
                .account(&p.source_id)
                .is_some_and(|a| a.kind == "subsonic");
        if editable && sources.contains(&p.source_id) {
            opts.push((p.key(), p.name.clone()));
        }
    }
    ADDING.with(|a| *a.borrow_mut() = keys);
    choose(win, st, "add_to", &w("mu_add_to_playlist"), opts, 0);
}

fn add_to_playlist(win: &MusicWindow, st: &mut Ui, id: &str) {
    let keys = ADDING.with(|a| a.borrow().clone());
    if id == "new" {
        let first = keys
            .first()
            .and_then(|k| k.split_once('|'))
            .map(|(s, _)| s.to_string())
            .unwrap_or_default();
        st.more.menu_key = format!("new:{first}");
        ask(win, st, "new_name", &w("mu_new_playlist"), "");
        return;
    }
    let Some(p) = playlist_of(&st.k, id) else {
        return;
    };
    let name = p.name.clone();
    let pk = p.key();
    net_job(
        st,
        move |k, o, n| playlists::add(k, o, n, &p, &keys),
        move |w, u, r| match r {
            Ok(n) => {
                u.playlist_songs.remove(&pk);
                crate::say(
                    w,
                    u,
                    &fill("mu_added_to", &[&count("mu_songs_n", n as i64), &name]),
                    false,
                );
            }
            Err(e) => crate::say(w, u, &e, false),
        },
    );
}

/// New playlist (Library's +): which server, then its name.
pub fn new_playlist(win: &MusicWindow, st: &mut Ui) {
    ADDING.with(|a| a.borrow_mut().clear());
    let servers = playlists::servers(&st.k);
    match servers.len() {
        0 => crate::say(win, st, &w("mu_no_playlist_server"), false),
        1 => {
            st.more.menu_key = format!(
                "new:{}",
                servers.first().map(|x| x.0.clone()).unwrap_or_default()
            );
            ask(win, st, "new_name", &w("mu_new_playlist"), "");
        }
        _ => choose(win, st, "new_server", &w("mu_which_server"), servers, 0),
    }
}

fn make_playlist(win: &MusicWindow, st: &mut Ui, source: &str, name: &str, keys: Vec<String>) {
    let (source, name2) = (source.to_string(), name.to_string());
    let n_songs = keys.len();
    crate::say(win, st, &w("mu_making_playlist"), false);
    net_job(
        st,
        move |k, o, n| playlists::create(k, o, n, &source, &name2, &keys).map(|id| (source, id)),
        move |w, u, r| match r {
            Ok((source, _)) => {
                crate::say(
                    w,
                    u,
                    &fill("mu_made_playlist", &[&count("mu_songs_n", n_songs as i64)]),
                    false,
                );
                work::refresh_source(u, &source);
            }
            Err(e) => crate::say(w, u, &e, false),
        },
    );
    let _ = name;
}

fn export(win: &MusicWindow, st: &mut Ui, format: &str) {
    let Some((p, songs)) = opened_playlist(st) else {
        return;
    };
    let songs = if songs.is_empty() {
        st.opened_keys
            .iter()
            .filter_map(|k| st.k.track(k).cloned())
            .collect()
    } else {
        songs
    };
    let (file, mime, text) = playlists::export(format, &p.name, &songs);
    st.phone.save_file(
        &file,
        &mime,
        text.into_bytes(),
        Box::new(|ok| {
            work::back(move |w, u| {
                if ok {
                    crate::say(w, u, &w_("mu_exported"), false);
                }
            });
        }),
    );
    let _ = win;
}

/// Deletes the open playlist straight to the bin, with Undo (family answer 36: no dialog).
fn delete_opened(win: &MusicWindow, st: &mut Ui) {
    let Some((p, songs)) = opened_playlist(st) else {
        return;
    };
    let songs = if songs.is_empty() {
        st.opened_keys
            .iter()
            .filter_map(|k| st.k.track(k).cloned())
            .collect()
    } else {
        songs
    };
    net_job(
        st,
        {
            let p = p.clone();
            move |k, o, n| playlists::delete(k, o, n, &p, &songs)
        },
        move |w, u, r| match r {
            Ok(b) => {
                playlists::gone_here(&mut u.k, &p);
                u.k.to_bin(b.clone());
                let _ = u.k.save_state();
                if w.get_screen() == 10 {
                    crate::screen_back(w, u);
                }
                u.undo = Some(vec![b]);
                crate::say(w, u, &w_("mu_moved_to_bin"), true);
            }
            Err(e) => crate::say(w, u, &e, false),
        },
    );
    let _ = win;
}

/// Puts a binned playlist back (made again on its server). True when `b` was a playlist.
pub fn restore(win: &MusicWindow, st: &mut Ui, b: &Binned) -> bool {
    if b.kind != playlists::BIN_KIND {
        return false;
    }
    let id = b.id.clone();
    let source = b
        .data
        .get("sourceId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    net_job(
        st,
        move |k, o, n| playlists::restore(k, o, n, &id).map(|_| id),
        move |w, u, r| match r {
            Ok(id) => {
                u.k.bin.retain(|x| x.id != id);
                let _ = u.k.save_state();
                work::refresh_source(u, &source);
                crate::say(w, u, &w_("mu_playlist_back"), false);
                if w.get_screen() == 5 {
                    crate::show_bin(w, u);
                }
            }
            Err(e) => crate::say(w, u, &e, false),
        },
    );
    let _ = win;
    true
}

fn open_share(win: &MusicWindow, st: &mut Ui) {
    let Some((p, _)) = opened_playlist(st) else {
        return;
    };
    net_job(
        st,
        {
            let p = p.clone();
            move |k, o, n| playlists::sharing(k, o, n, &p)
        },
        move |w, u, r| match r {
            Ok(people) => {
                let was = people.iter().map(|x| x.2).collect();
                u.more.share = Some(Share {
                    playlist: p,
                    people,
                    was,
                });
                open_page(w, u, "share");
            }
            Err(e) => crate::say(w, u, &e, false),
        },
    );
    let _ = win;
}

fn level_words(l: i64) -> String {
    w(match l {
        0 => "mu_cant_see",
        1 => "mu_can_listen",
        _ => "mu_can_change",
    })
}

fn share_view(st: &Ui) -> View {
    let Some(sh) = st.more.share.as_ref() else {
        return View::default();
    };
    let mut v = View {
        title: fill("mu_share_title", &[&sh.playlist.name]),
        ..View::default()
    };
    let rows: Vec<(Row, String)> = if sh.people.is_empty() {
        vec![note_row(&w("mu_nobody_else"))]
    } else {
        sh.people
            .iter()
            .enumerate()
            .map(|(i, (_, name, l))| {
                line_row(name, "", Some(&level_words(*l)), &format!("share:{i}"))
            })
            .collect()
    };
    v.sections.push((None, rows));
    if !sh.people.is_empty() {
        v.buttons.push((w("mu_save_sharing"), "share_save".into()));
    }
    v
}

fn share_save(win: &MusicWindow, st: &mut Ui) {
    let Some(sh) = st.more.share.as_ref() else {
        return;
    };
    let p = sh.playlist.clone();
    let changes: Vec<(String, i64)> = sh
        .people
        .iter()
        .zip(sh.was.iter())
        .filter(|((_, _, now), was)| now != *was)
        .map(|((id, _, l), _)| (id.clone(), *l))
        .collect();
    net_job(
        st,
        move |k, o, n| playlists::save_sharing(k, o, n, &p, &changes),
        |w, u, r| match r {
            Ok(()) => {
                page_back(w, u);
                crate::say(w, u, &w_("mu_sharing_saved"), false);
            }
            Err(e) => crate::say(w, u, &e, false),
        },
    );
    let _ = win;
}

// ------------------------------------------------------------------ importing a playlist

/// A playlist file to import (from Library's ⋮, Share or opening an M3U or XSPF).
pub fn import_bytes(win: &MusicWindow, st: &mut Ui, bytes: &[u8], name: Option<&str>) {
    let parsed = match music::playlists::parse(bytes, name) {
        Ok(v) => v,
        Err(music::playlists::Refused::TooBig) => {
            crate::say(win, st, &w("mu_import_too_big"), false);
            return;
        }
        Err(_) => {
            crate::say(win, st, &w("mu_import_nothing"), false);
            return;
        }
    };
    let Some(first) = parsed.into_iter().find(|p| !p.songs.is_empty()) else {
        crate::say(win, st, &w("mu_import_nothing"), false);
        return;
    };
    let servers = playlists::servers(&st.k);
    if servers.is_empty() {
        crate::say(win, st, &w("mu_no_playlist_server"), false);
        return;
    }
    st.more.import = Some(Import {
        name: first.name.clone(),
        source: servers.first().map(|x| x.0.clone()).unwrap_or_default(),
        parsed: first,
        songs: Vec::new(),
    });
    rematch(st);
    open_page(win, st, "import");
}

/// Asks for a playlist file to import.
pub fn pick_import(st: &mut Ui) {
    st.phone.pick_file(
        "*/*",
        Box::new(|got| {
            if let Some(bytes) = got {
                work::back(move |w, u| import_bytes(w, u, &bytes, None));
            }
        }),
    );
}

fn rematch(st: &mut Ui) {
    let k = st.k.clone();
    if let Some(i) = st.more.import.as_mut() {
        i.songs = playlists::match_songs(&k, &i.parsed, &i.source);
    }
}

fn import_view(st: &Ui) -> View {
    let mut v = View {
        title: w("mu_import_title"),
        ..View::default()
    };
    let Some(imp) = st.more.import.as_ref() else {
        return v;
    };
    let found = playlists::import_keys(&imp.songs).len();
    v.header = imp.name.clone();
    v.line = fill(
        "mu_import_found",
        &[&found.to_string(), &imp.songs.len().to_string()],
    );
    let servers = playlists::servers(&st.k);
    let mut top = vec![line_row(
        &w("mu_change_name"),
        "",
        Some(&imp.name),
        "import_name",
    )];
    if servers.len() > 1 {
        let name = servers
            .iter()
            .find(|x| x.0 == imp.source)
            .map(|x| x.1.clone())
            .unwrap_or_default();
        top.push(line_row(
            &w("mu_which_server"),
            "",
            Some(&name),
            "import_server",
        ));
    }
    v.sections.push((None, top));
    let song_line = |m: &Matched| -> (String, String) {
        let t = m.key.as_ref().and_then(|k| st.k.track(k));
        match t {
            Some(t) => (
                t.title.clone(),
                format!("{} · {}", t.artist, m.wanted.artist),
            ),
            None => (m.wanted.title.clone(), m.wanted.artist.clone()),
        }
    };
    let can_request = can_request(st);
    let mut near = Vec::new();
    let mut sure = Vec::new();
    let mut missing = Vec::new();
    for (i, m) in imp.songs.iter().enumerate() {
        let (title, line) = song_line(m);
        match m.level {
            Level::Unsure => near.push(toggle_row(
                &format!("{title} · {line}"),
                !m.left_out,
                &format!("near:{i}"),
            )),
            Level::None if can_request => missing.push(line_row(
                &m.wanted.title,
                &m.wanted.artist,
                Some(&w("mu_request")),
                &format!("request:{i}"),
            )),
            Level::None => missing.push(line_row(&m.wanted.title, &m.wanted.artist, None, "")),
            _ => sure.push(toggle_row(
                &format!("{title} · {}", m.wanted.artist),
                !m.left_out,
                &format!("found:{i}"),
            )),
        }
    }
    v.sections.push((Some(w("mu_near_matches")), near));
    v.sections.push((Some(w("mu_matched")), sure));
    let n_missing = missing.len();
    v.sections.push((Some(w("mu_not_in_library")), missing));
    if can_request && n_missing > 1 {
        v.buttons.push((
            fill("mu_request_all", &[&n_missing.to_string()]),
            "import_request_all".into(),
        ));
    }
    v.buttons.push((
        fill(
            "mu_create_playlist_n",
            &[&count("mu_songs_n", found as i64)],
        ),
        "import_make".into(),
    ));
    v
}

/// A song to ask for: title, artist, album, ISRC.
pub type Wish = (String, String, String, String);

fn wish_of(m: &Matched) -> Wish {
    (
        m.wanted.title.clone(),
        m.wanted.artist.clone(),
        m.wanted.album.clone(),
        m.wanted.isrc.clone(),
    )
}

/// Whether Request shows: joined to Plenty Connect, and Offer requests on.
pub fn can_request(st: &Ui) -> bool {
    st.k.prefs.on("offer_requests") && st.phone.client().is_some_and(|c| c.is_joined())
}

/// Asks the household's server (Lidarr through Plenty Connect) for songs, away from the screen; the server's words
/// come back as a message.
pub fn request_songs(win: &MusicWindow, st: &mut Ui, wishes: Vec<Wish>) {
    let client = st.phone.client().filter(|c| c.is_joined());
    let Some(client) = client else {
        crate::say(win, st, &w("mu_needs_connect"), false);
        return;
    };
    if wishes.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let server = crate::connect::ClientServer(client.as_ref());
        let mut said = String::new();
        let mut asked = 0usize;
        for (title, artist, album, isrc) in &wishes {
            match music_logic::connect::request(&server, "song", title, artist, album, isrc) {
                Ok(words) => {
                    asked += 1;
                    said = words;
                }
                Err(e) => {
                    said = e;
                    break;
                }
            }
        }
        let text = if asked > 1 {
            fill("mu_requested_n", &[&asked.to_string()])
        } else {
            said
        };
        work::back_sure(move |w, u| crate::say(w, u, &text, false));
    });
}

fn import_make(win: &MusicWindow, st: &mut Ui) {
    let Some(imp) = st.more.import.as_ref() else {
        return;
    };
    let keys = playlists::import_keys(&imp.songs);
    if keys.is_empty() {
        crate::say(win, st, &w("mu_import_nothing"), false);
        return;
    }
    let (source, name) = (imp.source.clone(), imp.name.clone());
    st.more.import = None;
    st.more.page = None;
    crate::screen_back(win, st);
    make_playlist(win, st, &source, &name, keys);
}

// ------------------------------------------------------------------ downloads

/// Downloads everything open now (an album, artist or playlist), or asks to remove them when they're all here.
pub fn download_opened(win: &MusicWindow, st: &mut Ui) {
    let keys = st.opened_keys.clone();
    let all_here = !keys.is_empty() && keys.iter().all(|k| downloads::state_of(&st.k, k).0);
    if all_here {
        crate::confirm(
            win,
            st,
            &w("mu_remove_downloads_q"),
            &w("mu_remove_downloads_body"),
            &w("mu_remove"),
            true,
            "more:remove_downloads_opened",
        );
        return;
    }
    let n = downloads::want(&mut st.k, &keys);
    crate::say(
        win,
        st,
        &fill("mu_downloading_count", &[&count("mu_songs_n", n as i64)]),
        false,
    );
    start_downloads(win, st);
}

/// Where new downloads go.
pub fn download_folder(k: &Kept) -> std::path::PathBuf {
    // 0.20.4's folder (Android/data/<app>/files/music) when its downloads are still there
    k.downloads
        .iter()
        .filter_map(|e| {
            std::path::Path::new(&e.file)
                .parent()
                .map(|p| p.to_path_buf())
        })
        .find(|p| p.is_dir())
        .unwrap_or_else(|| downloads::folder(k, None))
}

/// Downloads what's waiting, one song at a time, away from the screen's thread.
/// The downloads notification's Pause: the downloads stop after the song in hand.
pub static DL_PAUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn start_downloads(win: &MusicWindow, st: &mut Ui) {
    if st.more.downloading || st.k.pending.is_empty() || st.k.offline() {
        return;
    }
    if st.k.prefs.on("downloads_wifi") && st.phone.on_mobile_data() {
        crate::say(win, st, &w("mu_downloads_wait_wifi"), false);
        return;
    }
    let list: Vec<(Track, bool)> =
        st.k.pending
            .iter()
            .filter_map(|(key, manual)| st.k.track(key).map(|t| (t.clone(), *manual)))
            .collect();
    if list.is_empty() {
        return;
    }
    st.more.downloading = true;
    st.more.dl_done = 0;
    st.more.dl_total = list.len();
    DL_PAUSE.store(false, std::sync::atomic::Ordering::SeqCst);
    let note = st.k.prefs.on("notif_downloads");
    let total = list.len();
    let dir = download_folder(&st.k);
    let k = st.k.clone();
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = work::net_of(&st.http);
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let mut failed = 0usize;
        for (i, (t, manual)) in list.into_iter().enumerate() {
            if DL_PAUSE.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }
            if note {
                let title = t.title.clone();
                work::back_sure(move |_, u| u.phone.downloads_note(Some((i, total, title)), 0));
            }
            let got = downloads::fetch(&k, &outside, &n, &t, &dir, None, manual);
            let key = t.key();
            let stop = matches!(got, Err(downloads::Stopped::Wait(_)));
            if got.is_err() {
                failed += 1;
            }
            work::back_sure(move |w, u| {
                u.more.dl_done += 1;
                match got {
                    Ok(e) => downloads::done(&mut u.k, e),
                    Err(downloads::Stopped::Skip(_)) => downloads::skip(&mut u.k, &key),
                    Err(downloads::Stopped::Wait(why)) => crate::say(w, u, &why, false),
                }
                if w.get_screen() == 0 || w.get_screen() == 10 {
                    crate::refresh(w, u);
                }
            });
            if stop {
                break;
            }
        }
        work::back_sure(move |w, u| {
            u.more.downloading = false;
            if note {
                u.phone.downloads_note(None, failed);
            }
            crate::refresh(w, u);
        });
    });
}

/// Smart downloads: the followed playlists' songs are fetched, then the plan is worked out and downloaded.
pub fn smart(st: &mut Ui) {
    st.phone.schedule_smart(st.k.prefs.on("smart_on"));
    if !st.k.prefs.on("smart_on") && !st.k.downloads.iter().any(|e| !e.manual) {
        return;
    }
    if st.k.offline() {
        return;
    }
    let lists = downloads::smart_playlists(&st.k);
    net_job(
        st,
        move |k, o, n| {
            lists
                .iter()
                .filter_map(|p| music_logic::sources::playlist_tracks(k, o, n, p).ok())
                .flatten()
                .collect::<Vec<Track>>()
        },
        |w, u, songs| {
            let waiting = downloads::plan_smart(&mut u.k, songs, crate::now_ms());
            let wifi_only = u.k.prefs.on("smart_wifi");
            if waiting && !(wifi_only && u.phone.on_mobile_data()) {
                start_downloads(w, u);
            }
        },
    );
}

/// The Downloads chip's line ("Downloading 3 of 12", or the space used).
pub fn downloads_line(st: &Ui) -> String {
    if st.more.downloading {
        downloads::progress_words(st.more.dl_done, st.more.dl_total)
    } else {
        music::downloads::size_words(downloads::used(&st.k))
    }
}

// ------------------------------------------------------------------ Play on

/// Opens Play on and looks for speakers.
pub fn open_play_on(win: &MusicWindow, st: &mut Ui) {
    open_page(win, st, "playon");
    find_speakers(win, st);
}

fn find_speakers(win: &MusicWindow, st: &mut Ui) {
    st.more.dlna_state = w("mu_looking_dlna");
    st.more.dlna.clear();
    match music_logic::playon::ma_setup(&st.k, st.phone.as_ref()) {
        Some((url, token)) => {
            st.more.ma_state = w("mu_looking");
            net_job(
                st,
                move |_, _, n| music_logic::playon::ma_speakers(n.http, n.check, &url, &token),
                |w, u, r| {
                    match r {
                        Ok(v) if v.is_empty() => u.more.ma_state = w_("mu_ma_none"),
                        Ok(v) => {
                            u.more.ma = v;
                            u.more.ma_state.clear();
                        }
                        Err(e) => u.more.ma_state = fill("mu_ma_unreachable", &[&e]),
                    }
                    if w.get_screen() == 15 {
                        show_page(w, u);
                    }
                },
            );
        }
        None => st.more.ma_state = w("mu_ma_not_set_up"),
    }
    net_job(
        st,
        |_, _, n| music_logic::playon::dlna_speakers(n.http, n.check),
        |w, u, found| {
            u.more.dlna_state = if found.is_empty() {
                w_("mu_dlna_none")
            } else {
                String::new()
            };
            u.more.dlna = found;
            if w.get_screen() == 15 {
                show_page(w, u);
            }
        },
    );
    show_page(win, st);
}

fn playon_view(st: &Ui) -> View {
    let mut v = View {
        title: w("mu_play_on_title"),
        ..View::default()
    };
    if let Some(sp) = st.more.speaker.as_ref() {
        v.header = fill("mu_playing_on", &[&sp.name]);
        v.line = st
            .player
            .current(&st.k)
            .map(|t| format!("{} · {}", t.title, t.artist))
            .unwrap_or_default();
        v.buttons = vec![
            (w("mu_back_to_phone"), "back_to_phone".into()),
            (w("mu_next"), "remote_next".into()),
            (w("mu_volume"), "remote_volume".into()),
        ];
    }
    v.sections.push((
        None,
        vec![
            line_row(&w("mu_this_phone"), &st.phone.output(), None, "phone"),
            note_row(&w("mu_bluetooth_note")),
        ],
    ));
    let mut ma: Vec<(Row, String)> = st
        .more
        .ma
        .iter()
        .map(|sp| line_row(&sp.name, &sp.detail, None, &format!("speaker:{}", sp.id)))
        .collect();
    if !st.more.ma_state.is_empty() {
        let act = if music_logic::playon::ma_setup(&st.k, st.phone.as_ref()).is_none() {
            "ma_setup"
        } else {
            ""
        };
        ma.push(line_row(&st.more.ma_state, "", None, act));
    }
    v.sections.push((Some("Music Assistant".into()), ma));
    let mut dl: Vec<(Row, String)> = st
        .more
        .dlna
        .iter()
        .map(|sp| line_row(&sp.name, &sp.detail, None, &format!("speaker:{}", sp.id)))
        .collect();
    if !st.more.dlna_state.is_empty() {
        dl.push(note_row(&st.more.dlna_state));
    }
    dl.push(line_row(&w("mu_look_again"), "", None, "look_again"));
    dl.push(note_row(&w("mu_chromecast_note")));
    v.sections.push((Some(w("mu_on_this_wifi")), dl));
    v
}

fn songs_for_speaker(st: &Ui) -> Vec<(Track, String)> {
    let Some(at) = st.player.queue.current().map(str::to_string) else {
        return Vec::new();
    };
    let keys = &st.player.queue.keys;
    let start = keys.iter().position(|k| *k == at).unwrap_or(0);
    keys.iter()
        .skip(start)
        .filter_map(|k| st.k.track(k).cloned())
        .filter_map(|t| music_logic::playon::song_url(&st.k, st.phone.as_ref(), &t).map(|u| (t, u)))
        .collect()
}

fn use_speaker(win: &MusicWindow, st: &mut Ui, sp: Speaker) {
    let Some(cur) = st.player.current(&st.k).cloned() else {
        crate::say(win, st, &w("mu_play_first"), false);
        return;
    };
    if music_logic::playon::song_url(&st.k, st.phone.as_ref(), &cur).is_none() {
        crate::say(win, st, &w("mu_cant_reach_song"), false);
        return;
    }
    let songs = songs_for_speaker(st);
    let start = st.player.position_ms;
    st.more.speaker = Some(sp.clone());
    st.more.sent = Some((cur.key(), true));
    st.more.remote_was_playing = false;
    st.player.playing = true;
    net_job(
        st,
        move |_, _, n| music_logic::playon::play(n.http, n.check, &sp, &songs, start),
        |w, u, r| {
            if let Err(e) = r {
                u.more.speaker = None;
                crate::say(w, u, &e, false);
            }
            if w.get_screen() == 15 {
                show_page(w, u);
            }
        },
    );
    show_page(win, st);
}

fn back_to_phone(win: &MusicWindow, st: &mut Ui) {
    if let Some(sp) = st.more.speaker.take() {
        net_job(
            st,
            move |_, _, n| music_logic::playon::command(n.http, n.check, &sp, "stop"),
            |_, _, _| {},
        );
    }
    st.more.sent = None;
    show_page(win, st);
}

fn remote_next(win: &MusicWindow, st: &mut Ui) {
    if st.player.queue.next(false) {
        st.player.position_ms = 0;
        crate::started(win, st);
    }
}

/// After a song starts or play/pause changes: a speaker in use gets the change; Jam's copy and the widgets follow.
pub fn after_started(st: &mut Ui) {
    crate::PLAYING.store(st.player.playing, std::sync::atomic::Ordering::Relaxed);
    jam_sync(st);
    st.phone.widgets_changed();
    let Some(sp) = st.more.speaker.clone() else {
        return;
    };
    let Some(cur) = st.player.current(&st.k).cloned() else {
        return;
    };
    let now = (cur.key(), st.player.playing);
    let was = st.more.sent.clone();
    st.more.sent = Some(now.clone());
    match was {
        Some((k, _)) if k != now.0 => {
            let songs = songs_for_speaker(st);
            if sp.kind == "ma" {
                net_job(
                    st,
                    move |_, _, n| music_logic::playon::command(n.http, n.check, &sp, "next"),
                    |_, _, _| {},
                );
            } else if !songs.is_empty() {
                st.more.remote_was_playing = false;
                net_job(
                    st,
                    move |_, _, n| music_logic::playon::play(n.http, n.check, &sp, &songs, 0),
                    |_, _, _| {},
                );
            }
        }
        Some((_, playing)) if playing != now.1 => {
            let cmd = if now.1 { "play" } else { "pause" };
            net_job(
                st,
                move |_, _, n| music_logic::playon::command(n.http, n.check, &sp, cmd),
                |_, _, _| {},
            );
        }
        _ => {}
    }
}

/// Every half second: a DLNA speaker that finished its song gets the next; an idle Jam ends.
pub fn tick(win: &MusicWindow, st: &mut Ui) {
    let now = crate::now_ms();
    if let Some(j) = st.more.jam.as_ref() {
        let seen = j
            .shared
            .lock()
            .map(|s| s.last_seen)
            .unwrap_or(0)
            .max(st.more.jam_started);
        if !st.player.playing && now - seen > music::jam::IDLE_MS {
            if let Some(j) = st.more.jam.take() {
                j.stop();
            }
        } else if st.player.playing {
            st.more.jam_started = now;
        }
    }
    let Some(sp) = st.more.speaker.clone() else {
        return;
    };
    if sp.kind != "dlna" || !st.player.playing || now - st.more.remote_checked < 4_000 {
        return;
    }
    st.more.remote_checked = now;
    net_job(
        st,
        move |_, _, n| music_logic::playon::dlna_state(n.http, n.check, &sp),
        |w, u, state| match state.as_deref() {
            Some("PLAYING") => u.more.remote_was_playing = true,
            Some("STOPPED") if u.more.remote_was_playing && u.player.playing => {
                u.more.remote_was_playing = false;
                remote_next(w, u);
            }
            _ => {}
        },
    );
    let _ = win;
}

// ------------------------------------------------------------------ Jam

/// Starts a Jam (or shows the one running).
pub fn open_jam(win: &MusicWindow, st: &mut Ui) {
    if st.more.jam.is_none() {
        let Some(ip) = st.phone.wifi_address() else {
            crate::say(win, st, &w("mu_jam_wifi_first"), false);
            return;
        };
        let seed = st.phone.seed();
        let key: String = seed.iter().take(9).map(|b| format!("{b:02x}")).collect();
        let running = music_logic::jam::start(ip, key, crate::now_ms, |told| {
            work::back(move |w, u| {
                match told {
                    Told::Add(key) => {
                        if u.player.queue.keys.is_empty() {
                            crate::play_keys(w, u, vec![key], 0, "Jam", false);
                        } else {
                            u.player.queue.add(vec![key]);
                            crate::started(w, u);
                        }
                    }
                    Told::Skip => remote_next(w, u),
                }
                if w.get_screen() == 15 {
                    show_page(w, u);
                }
            });
        });
        let Some(running) = running else {
            crate::say(win, st, &w("mu_jam_wifi_first"), false);
            return;
        };
        st.more.jam = Some(running);
        st.more.jam_started = crate::now_ms();
        if let Some(j) = st.more.jam.as_ref() {
            if let Ok(mut s) = j.shared.lock() {
                s.songs =
                    st.k.merged(None)
                        .tracks
                        .iter()
                        .filter(|t| t.source_id != "local")
                        .take(50_000)
                        .map(|t| (t.key(), t.title.clone(), t.artist.clone(), t.album.clone()))
                        .collect();
            }
        }
        jam_sync(st);
    }
    open_page(win, st, "jam");
}

fn jam_sync(st: &mut Ui) {
    let Some(j) = st.more.jam.as_ref() else {
        return;
    };
    let now = st
        .player
        .current(&st.k)
        .map(|t| (t.key(), format!("{} · {}", t.title, t.artist)));
    let next: Vec<(String, String, String)> = st
        .player
        .queue
        .up_next()
        .iter()
        .filter_map(|(_, k)| {
            st.k.track(k)
                .map(|t| (k.clone(), t.title.clone(), t.artist.clone()))
        })
        .take(30)
        .collect();
    let Ok(mut s) = j.shared.lock() else {
        return;
    };
    if let Some((key, _)) = now.as_ref() {
        // a guest's song playing frees their place
        if s.guests.added_by.contains_key(key) {
            s.guests.played(key);
        }
    }
    s.now = now.map(|x| x.1).unwrap_or_default();
    s.next = next;
    s.can_skip = st.k.prefs.on("jam_skip");
    s.max_each = st.k.prefs.int("jam_max").clamp(1, 10);
}

fn jam_view(st: &Ui) -> View {
    let mut v = View {
        title: w("mu_jam"),
        more: true,
        ..View::default()
    };
    let Some(j) = st.more.jam.as_ref() else {
        v.header = w("mu_jam_wifi_first");
        return v;
    };
    let (people, added_by) = j
        .shared
        .lock()
        .map(|s| (s.guests.people(), s.guests.added_by.clone()))
        .unwrap_or_default();
    v.header = w("mu_jam_scan");
    v.line = w("mu_jam_line");
    v.qr = Some(j.address.clone());
    let mut top = Vec::new();
    if people > 0 {
        top.push(note_row(&count("mu_guests_n", people as i64)));
    }
    top.push(toggle_row(
        &w("mu_jam_guests_skip"),
        st.k.prefs.on("jam_skip"),
        "jam_skip",
    ));
    let each = st.k.prefs.int("jam_max").clamp(1, 10).to_string();
    top.push(line_row(&w("mu_jam_each"), "", Some(&each), "jam_max"));
    top.push(note_row(&j.address));
    v.sections.push((None, top));
    let next: Vec<(Row, String)> = st
        .player
        .queue
        .up_next()
        .iter()
        .filter_map(|(_, k)| st.k.track(k).map(|t| (k.clone(), t)))
        .take(30)
        .map(|(k, t)| {
            let by = added_by
                .get(&k)
                .map(|g| format!(" · {g}"))
                .unwrap_or_default();
            line_row(&t.title, &format!("{}{by}", t.artist), None, "")
        })
        .collect();
    let next = if next.is_empty() {
        vec![note_row(&w("mu_nothing_queued"))]
    } else {
        next
    };
    v.sections.push((Some(w("mu_up_next")), next));
    v.buttons.push((w("mu_end_jam"), "jam_end".into()));
    v
}

// ------------------------------------------------------------------ car mode (screen 16)

/// Opens car mode.
pub fn open_car(win: &MusicWindow, st: &mut Ui) {
    if win.get_screen() != 16 {
        crate::push_screen(win, st, 16);
    }
    show_car(win, st);
}

/// Draws car mode.
pub fn show_car(win: &MusicWindow, st: &mut Ui) {
    win.set_car_title(s(&w("mu_car_mode")));
    win.set_car_exit(s(&w("mu_exit")));
    let cur = st.player.current(&st.k).cloned();
    win.set_car_song(s(&cur
        .as_ref()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| w("mu_nothing_playing"))));
    win.set_car_artist(s(&cur
        .as_ref()
        .map(|t| t.artist.clone())
        .unwrap_or_else(|| w("mu_pick_below"))));
    let pic = cur
        .and_then(|t| crate::cover_image(st, &t.cover.clone().map(|c| (t.source_id.clone(), c))));
    win.set_car_has_picture(pic.is_some());
    win.set_car_picture(pic.unwrap_or_default());
    win.set_playing(st.player.playing);
    crate::show_modes(win, st);
    let tiles: Vec<(&str, &str, i32)> = vec![
        ("liked", "mu_liked_songs", -1),
        ("mix:liked", "mu_liked_mix", 0),
        ("mix:everything", "mu_shuffle_everything", 3),
        ("downloads", "mu_downloads", -1),
        ("playlists", "mu_playlists", 5),
        ("listen", "mu_listen", 1),
    ];
    st.more.car_tiles = tiles.iter().map(|t| t.0.to_string()).collect();
    let made: Vec<MTile> = tiles
        .iter()
        .map(|(_, k, c)| MTile {
            title: s(&w(k)),
            line: s(""),
            picture: Default::default(),
            has_picture: false,
            round: false,
            colour: *c,
            heart: false,
            spoken: s(&w(k)),
        })
        .collect();
    win.set_car_tiles(model(made));
}

/// A car mode tile.
pub fn car_tile(win: &MusicWindow, st: &mut Ui, i: usize) {
    let Some(what) = st.more.car_tiles.get(i).cloned() else {
        return;
    };
    match what.as_str() {
        "liked" => {
            let o = music_logic::views::open(&st.k, "liked", None, None);
            crate::play_keys(win, st, o.keys, 0, &w("mu_liked_songs"), true);
        }
        "downloads" => {
            let keys: Vec<String> = st.k.downloads.iter().map(|e| e.key.clone()).collect();
            crate::play_keys(win, st, keys, 0, &w("mu_downloads"), true);
        }
        // a playlist picked over car mode plays there (car mode stays: Back from the Library left the car)
        "playlists" => {
            let lists = st.k.merged(None).playlists;
            if lists.is_empty() {
                crate::say(win, st, &w("mu_no_playlists_yet"), false);
            } else {
                let options: Vec<(String, String)> =
                    lists.iter().map(|p| (p.key(), p.name.clone())).collect();
                choose(win, st, "car_playlist", &w("mu_playlists"), options, 0);
            }
        }
        "listen" => {
            crate::push_screen(win, st, 12);
            crate::show_listen(win, st);
        }
        other => crate::tile_open(win, st, other),
    }
    if win.get_screen() == 16 {
        show_car(win, st);
    }
}

/// A Bluetooth device connected or went: a car (it says so, or the person marked it) opens car mode when set to.
pub fn bluetooth(win: &MusicWindow, st: &mut Ui, name: &str, connected: bool, car: bool) {
    let marked = !name.is_empty() && st.k.prefs.set("car_devices").contains(name);
    if connected && (car || marked) && st.k.prefs.on("car_auto") && win.get_screen() != 16 {
        open_car(win, st);
    }
}

// ------------------------------------------------------------------ opening at a place, wake-up music

/// Opens the app at a place: Now playing, Listen (starting it from Music's own widget or the tile), car mode,
/// Settings.
pub fn open_at(win: &MusicWindow, st: &mut Ui, place: &str) {
    use music_logic::widgets;
    if place == widgets::OPEN_NOW_PLAYING {
        if st.player.current(&st.k).is_some() {
            crate::push_screen(win, st, 11);
            crate::show_now_playing(win, st);
        }
    } else if place == "listen"
        || place.starts_with(widgets::OPEN_LISTEN)
        || place == widgets::OPEN_TILE
    {
        crate::push_screen(win, st, 12);
        crate::show_listen(win, st);
        if widgets::may_listen(&st.k, place) {
            crate::start_listening(win, st);
        }
    } else if let Some(link) = place.strip_prefix("join:") {
        crate::connect::start_join(win, st, link);
    } else if place == "car" {
        open_car(win, st);
    } else if place == "settings" {
        st.nav = plenty_ui::shared::Nav::default();
        crate::push_screen(win, st, 1);
        crate::show_settings(win, st);
    }
}

/// What Plenty Clock can wake you up to: `[value, title, line]` rows, with the heading first.
pub fn wake_choices(k: &Kept) -> String {
    let mut rows = vec![
        serde_json::json!(["", w("mu_wake_up_to"), ""]),
        serde_json::json!(["liked", w("mu_liked_songs"), w("mu_wake_liked_line")]),
        serde_json::json!(["mix", w("mu_wake_mix"), w("mu_wake_mix_line")]),
    ];
    for p in k.merged(None).playlists {
        rows.push(serde_json::json!([
            format!("playlist:{}", p.key()),
            p.name,
            count("mu_songs_n", p.track_count)
        ]));
    }
    serde_json::Value::Array(rows).to_string()
}

/// The songs to wake up to: a playlist (from its server, or what's downloaded when it can't be reached), liked songs
/// or a mix. Runs away from the screen's thread.
pub fn wake_keys(
    k: &Kept,
    phone: &dyn Phone,
    http: &Arc<dyn plenty_sync::http::Http>,
    what: &str,
) -> Vec<String> {
    let all = k.merged(None).tracks;
    let downloaded: Vec<String> = all
        .iter()
        .filter(|t| k.downloads.iter().any(|d| d.key == t.key()))
        .map(Track::key)
        .collect();
    let keys: Vec<String> = if let Some(key) = what.strip_prefix("playlist:") {
        let check: fn(&str) -> bool = music_logic::net::allowed;
        let n = Net {
            http,
            check: &check,
        };
        playlist_of(k, key)
            .and_then(|p| music_logic::sources::playlist_tracks(k, phone, &n, &p).ok())
            .map(|v| v.iter().map(Track::key).collect())
            .filter(|v: &Vec<String>| !v.is_empty())
            .unwrap_or(downloaded)
    } else if what == "mix" {
        let v: Vec<String> = all
            .iter()
            .filter(|t| t.liked || t.play_count > 2)
            .map(Track::key)
            .collect();
        if v.is_empty() {
            all.iter().map(Track::key).collect()
        } else {
            v
        }
    } else {
        let v: Vec<String> = all.iter().filter(|t| t.liked).map(Track::key).collect();
        if v.is_empty() {
            downloaded
        } else {
            v
        }
    };
    keys
}

/// Plenty Clock's alarm: play these songs now, shuffled ("Wake-up music").
pub fn wake_play(win: &MusicWindow, st: &mut Ui, keys: Vec<String>) {
    crate::play_keys(win, st, keys, 0, &w("mu_wake_music"), true);
}

/// Plenty Clock's alarm was snoozed.
pub fn wake_pause(win: &MusicWindow, st: &mut Ui) {
    st.player.playing = false;
    crate::started(win, st);
}
