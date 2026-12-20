//! Plenty Music in Rust (design handover 1.0.0): the screens wired to Music's logic (`music-logic`), the engine
//! (`music`) and Plenty Core's pieces (`plenty-ui`, `plenty-shell`, `plenty-sync`, `plenty-player`). The phone is
//! reached only through [`AppPhone`]; on Android that's `android.rs`.
//!
//! - this file: what's on screen, the four tabs, an album/artist/playlist, Now playing, Listen, the listening story,
//!   Add a music source, Settings, the bin, menus and dialogs, and the start.
//! - [`work`]: what happens away from the screen's thread (sources refreshed, covers fetched), handed back.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use music::model::{Account, Track};
use music::prefs::{self, Val};
use music_logic::keep::{Binned, Kept};
use music_logic::phone::{Period, Phone};
use music_logic::player::{Player, SLEEP_CHOICES};
use music_logic::views::{self, Row as VRow, Tile as VTile};
use music_logic::{count, fill, pages, w, ACCENT, BAR};
use plenty_shell::playing::{Item, NowPlaying};
use plenty_sync::http::Http;
use plenty_ui::settings::{Page, Value};
use plenty_ui::shared::{Ctx, Nav, Shared, Tapped};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

// Slint's generated code isn't held to Music's lints (it indexes and unwraps its own layout caches)
#[allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    missing_docs
)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

plenty_ui::slint_glue!(MusicWindow, app_icon);
plenty_ui::colour_glue!(MusicWindow, 6);
plenty_ui::lock_glue!(MusicWindow);
plenty_ui::join_glue!(MusicWindow);

#[cfg(target_os = "android")]
mod android;
mod connect;
mod fromconnect;
mod glue;
mod listen;
pub mod more;
mod othersync;
pub mod sound;
pub mod work;

/// Music's own icons (`ui/icons`), for its Settings rows.
fn app_icon(name: &str) -> Option<&'static [u8]> {
    match name {
        "mu-server" => Some(include_bytes!("../ui/icons/server.svg")),
        "mu-home-layout" => Some(include_bytes!("../ui/icons/home-layout.svg")),
        "mu-eq" => Some(include_bytes!("../ui/icons/eq.svg")),
        "mu-car" => Some(include_bytes!("../ui/icons/car.svg")),
        "mu-listen" => Some(include_bytes!("../ui/icons/listen.svg")),
        "mu-request" => Some(include_bytes!("../ui/icons/request.svg")),
        "mu-library" => Some(include_bytes!("../ui/icons/library.svg")),
        "mu-discover" => Some(include_bytes!("../ui/icons/discover.svg")),
        _ => None,
    }
}

/// The app's own icon, for Settings' header card.
const APP_ICON: &[u8] = include_bytes!("../../../docs/icon.svg");

/// What the screens need from the phone besides what Music's logic needs (the shell on Android).
pub trait AppPhone: Phone {
    /// Is this app genuine? (About): Some(true) signed with the Plenty app key, Some(false) not, None unknown.
    fn genuine(&self) -> Option<bool> {
        None
    }
    /// The network.
    fn http(&self) -> Arc<dyn Http>;
    /// Opens a link.
    fn open_link(&self, _url: &str) {}
    /// One of Android's own settings pages.
    fn open_system(&self, _page: &str) {}
    /// Hide from screenshots.
    fn secure_screen(&self, _on: bool) {}
    /// Copies text.
    fn copy(&self, _text: &str) {}
    /// Android's share sheet with words.
    fn share_text(&self, _title: &str, _words: &str) {}
    /// Asks for a permission (`audio`, `notifications`, `microphone`, `nearby`).
    fn ask(&self, _permission: &str) {}
    /// Tells the phone what's playing (the lock screen, notification, Android Auto).
    fn media(&self, _now: &NowPlaying, _cover: Option<&[u8]>) {}
    /// Stops the media service.
    fn media_stop(&self) {}
    /// Android's media library.
    fn phone_songs(&self) -> Vec<plenty_shell::playing::PhoneSong> {
        Vec::new()
    }
    /// Asks the home screen to place a widget; false when it can't.
    fn add_widget(&self, _which: &str) -> bool {
        false
    }
    /// Android's version, for feedback.
    fn android(&self) -> String {
        String::new()
    }
    /// Whether the phone is in dark mode.
    fn dark(&self) -> bool {
        true
    }
    /// The phone's region ("AU").
    fn country(&self) -> String {
        "AU".into()
    }
    /// Saves a file where the person picks.
    fn save_file(
        &self,
        _name: &str,
        _mime: &str,
        _bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        then(false);
    }
    /// This phone's address on the Wi-Fi (Jam), or None when it isn't on Wi-Fi.
    fn wifi_address(&self) -> Option<std::net::IpAddr> {
        None
    }
    /// The widgets should draw again.
    fn widgets_changed(&self) {}
    /// Smart downloads come round every 6 hours (on) or stop (off).
    fn schedule_smart(&self, _on: bool) {}
    /// Android's fingerprint prompt for App lock: 1 recognised, 0 cancelled, -1 none set up.
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>) {
        then(-1);
    }
    /// This phone's Wi-Fi address and the app's package, for Transfer to a phone nearby.
    fn nearby(&self) -> Option<(String, String)> {
        None
    }
    /// Scans a QR code with the camera (Transfer's code from the other phone).
    fn scan_code(&self, _prompt: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
        then(None);
    }
    /// Plenty Connect's client (None on a computer).
    fn client(&self) -> Option<Arc<plenty_sync::Client>> {
        None
    }
    /// Starts the microphone for Listen (16 kHz mono, each piece to `each` on the microphone's thread), or stops it
    /// (`each` None). An error in words when it won't open.
    fn mic(&self, _each: Option<crate::MicSink>) -> Result<(), String> {
        Err("no microphone here".into())
    }
    /// Whether Listen may use the microphone.
    fn can_record(&self) -> bool {
        false
    }
    /// The downloads notification: Some((done, total, the song's name)) while downloading; None takes it away;
    /// `failed` songs afterwards show "couldn't download" with Try again.
    fn downloads_note(&self, _now: Option<(usize, usize, String)>, _failed: usize) {}
    /// Runs a background job after `secs`.
    fn run_later(&self, _job: &str, _secs: i64) {}
    /// Other ways to sync's place on the phone.
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        None
    }
    /// One sync with your other devices, away from the screen.
    fn other_sync(
        &self,
        _listen_ms: i64,
        _manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        then(plenty_sync::phone::runner::Ran::default());
    }
    /// Pairs with another device (shows a code, or uses one scanned).
    fn pair(
        &self,
        _scanned: Option<String>,
        _show: Box<dyn Fn(String) + Send + Sync>,
        _check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        _stop: Arc<std::sync::atomic::AtomicBool>,
        then: crate::PairDone,
    ) {
        then(Err(plenty_sync::phone::runner::PairProblem::NoWifi));
    }
    /// Pairings in Music's sister apps on this phone that this one hasn't got.
    fn pair_offers(
        &self,
        _mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        then(Vec::new());
    }
    /// The other Plenty apps here that use the pairing `id`.
    fn pair_used_by(&self, _id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        then(Vec::new());
    }
    /// Unpairs `id` in every Plenty app here.
    fn unpair_everywhere(&self, _id: String) {}
    /// Another app's name on the screen, from its package.
    fn app_label(&self, _package: &str) -> Option<String> {
        None
    }
    /// This phone's name for Plenty Connect.
    fn device_name(&self) -> String {
        self.model()
    }
    /// Plenty Core's join flow's host for this phone (None on a computer): `join` gets what was read, and whether to
    /// join straight away ("Yes, use Plenty Connect").
    fn join_host(
        &self,
        _app: &str,
        _syncs: Vec<String>,
        _join: Box<dyn Fn(plenty_sync::link::JoinLink, bool) -> Result<(), String>>,
    ) -> Option<Rc<dyn plenty_ui::join_start::Host>> {
        None
    }
    /// Send feedback's details: the app's version, Android's and the phone's model.
    fn feedback_details(&self) -> String {
        plenty_ui::feedback::details(
            "Plenty Music",
            Some(music_logic::VERSION),
            None,
            "",
            0,
            "",
            "",
        )
    }
    /// Runs a background job every so many minutes.
    fn every(&self, _job: &str, _minutes: i64) {}
    /// Whether a backup password is kept.
    fn has_backup_password(&self) -> bool {
        false
    }
    /// The backup password (None when there's none).
    fn backup_password(&self) -> Option<String> {
        None
    }
    /// Keeps (or with None, removes) the backup password.
    fn set_backup_password(&self, _password: Option<&str>) -> Result<(), String> {
        Err("Not on this device".into())
    }
    /// Picks a folder (kept across restarts).
    fn pick_folder(&self, then: Box<dyn FnOnce(Option<String>) + Send>) {
        then(None);
    }
    /// Writes a backup into a picked folder, keeping the newest `keep`.
    fn backup_into(
        &self,
        _tree: &str,
        _bytes: &[u8],
        _name: &str,
        _local: &str,
        _keep: usize,
    ) -> Result<(), String> {
        Err("Not on this device".into())
    }
    /// Opens a file the person picks.
    fn pick_file(&self, _mime: &str, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        then(None);
    }
}

/// Whether music is playing now (the Now playing widget is drawn away from the screen's thread).
/// Where Listen's microphone sends each piece of sound.
pub type MicSink = Box<dyn FnMut(&[i16]) + Send>;
/// What pairing with another device ends with: the other phone's name, or why not.
pub type PairDone = Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>;
pub static PLAYING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Whether the screens are open (the media service handles the buttons by itself while they aren't).
pub static UI_ALIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Changes each time the screens open or close, so the media service reads the queue again.
pub static UI_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Now, ms since 1970.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// What a menu is for.
#[derive(Debug, Clone, PartialEq)]
enum MenuFor {
    None,
    Filter,
    Sort,
    LibraryMore,
    Song(String),
    Opened,
    NowPlaying,
    Listen,
    Source(String),
    Page,
}

/// What a dialog is for.
#[derive(Debug, Clone, PartialEq)]
enum Asking {
    None,
    Setting,
    Sleep,
    Secret(&'static str),
    Text(&'static str),
    Confirm(String),
    Own(String),
}

/// What's on screen and the state behind it.
pub struct Ui {
    /// Is this app genuine? (About), asked once at the start.
    genuine: Option<bool>,
    phone: Rc<dyn AppPhone>,
    /// What's kept.
    pub k: Kept,
    player: Player,
    nav: Nav,
    shared: Shared,
    http: Arc<dyn Http>,
    tab: usize,
    lib_chip: usize,
    disc_chip: usize,
    query: String,
    refreshing: Vec<String>,
    // what each section's tiles and songs open, for taps by index
    lists: HashMap<String, (Vec<String>, Vec<String>)>,
    opened: Vec<String>,
    opened_keys: Vec<String>,
    opened_from: String,
    opened_pin: Option<prefs::Pin>,
    screen_stack: Vec<i32>,
    menu: MenuFor,
    menu_ids: Vec<String>,
    asking: Asking,
    undo: Option<Vec<Binned>>,
    covers: HashMap<String, slint::Image>,
    wanted_covers: Vec<(String, String, String)>,
    story: Period,
    lyrics: Vec<music::model::LyricLine>,
    /// The sleep timer's fade has started.
    sleep_fading: bool,
    /// Listen's microphone, while it's on.
    listening: Option<listen::Listening>,
    /// What Listen shows: a find, or how it ended.
    shown: listen::Shown,
    playlist_songs: HashMap<String, Vec<Track>>,
    more: more::More,
    /// The source Add a music source is changing (Change in its menu), or None when adding one.
    editing_source: Option<Account>,
}

impl Ui {
    fn ctx(&self) -> Ctx {
        Ctx {
            app: pages::app(),
            bar: BAR,
            accent: ACCENT,
            phone_country: self.phone.country(),
            phone_first_day: None,
            today: today(),
            licence: "GPL-3.0-or-later".into(),
            credits: pages::credits(),
            internet: true,
            your_data: Vec::new(),
            lock: {
                let l = lock_of(&self.k);
                (l.on, l.after_ms)
            },
            online: pages::online(),
            privacy: privacy_now(self.genuine),
        }
    }

    fn own_page(&self, id: &str) -> Option<Page> {
        if id == plenty_ui::settings::ids::CONNECT {
            return connect::page(self);
        }
        if id == plenty_ui::settings::ids::BACKUPS {
            return Some(glue::backups_page(self));
        }
        if let Some(p) = othersync::page(self, id) {
            return Some(p);
        }
        // Music sources' Add from Plenty Connect and Home's Carry on need to know; Requests keeps its own words until
        // it reads the server's answer
        let joined = (id == pages::SOURCES || id == pages::HOME || id == pages::REQUESTS)
            && self.phone.client().is_some_and(|c| c.is_joined());
        if id == pages::REQUESTS {
            return Some(requests_page(self, joined));
        }
        pages::page(&self.k, self.phone.as_ref(), id, joined)
    }

    fn save(&mut self) {
        let mut v = serde_json::Map::new();
        for (key, val) in self.shared.to_prefs() {
            v.insert(key, val);
        }
        self.k.state.insert(
            "shared".into(),
            Val::Text(serde_json::Value::Object(v).to_string()),
        );
        if let Err(e) = self.k.save_state() {
            self.phone.log(&format!("state not saved: {}", e.0.len()));
        }
    }

    fn current_key(&self) -> Option<String> {
        self.player.queue.current().map(str::to_string)
    }
}

/// App lock as kept (0.20.4's `plenty_lock_…`, taken over).
fn lock_of(k: &Kept) -> plenty_ui::lock::Lock {
    k.state
        .get("lock")
        .and_then(|v| v.as_text().map(str::to_string))
        .and_then(|t| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&t).ok())
        .map(|m| plenty_ui::lock::Lock::from_prefs(&m))
        .unwrap_or_default()
}

/// Keeps App lock.
fn keep_lock(k: &mut Kept, l: &plenty_ui::lock::Lock) {
    k.state.insert(
        "lock".into(),
        Val::Text(serde_json::Value::Object(l.to_prefs()).to_string()),
    );
    let _ = k.save_state();
}

/// What Android's Stop (false) and Start (true) do.
type Life = Option<Box<dyn Fn(bool)>>;

thread_local! {
    /// What Android's Stop and Start do (set once the window is wired).
    static LIFE: RefCell<Life> = const { RefCell::new(None) };
}

/// Android's Stop (false) and Start (true): App lock locks when the app comes back after its time.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn lifecycle(back: bool) {
    LIFE.with(|l| {
        if let Ok(l) = l.try_borrow() {
            if let Some(f) = l.as_ref() {
                f(back);
            }
        }
    });
}

fn today() -> (i32, u32, u32) {
    jiff::Timestamp::from_millisecond(now_ms())
        .map(|t| {
            let d = t.to_zoned(jiff::tz::TimeZone::UTC).date();
            (i32::from(d.year()), d.month() as u32, d.day() as u32)
        })
        .unwrap_or((2026, 1, 1))
}

fn s(t: &str) -> SharedString {
    t.into()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn strings(v: &[String]) -> ModelRc<SharedString> {
    model(v.iter().map(|x| s(x)).collect())
}

// ------------------------------------------------------------------ covers

fn cover_image(st: &mut Ui, c: &Option<(String, String)>) -> Option<slint::Image> {
    let (src, id) = c.as_ref()?;
    let url = music_logic::sources::cover_url(&st.k, st.phone.as_ref(), src, Some(id), 300)?;
    // The cache's name is the cover itself, never its address: a Subsonic address carries a new salt every time.
    let key =
        if url.starts_with("http") && (id.starts_with("http://") || id.starts_with("https://")) {
            url.clone()
        } else {
            format!("{src}|{id}|300")
        };
    if let Some(i) = st.covers.get(&key) {
        return Some(i.clone());
    }
    if let Some(bytes) = work::cached_cover(&st.k, &key) {
        if let Some(img) = picture(&bytes, 300) {
            st.covers.insert(key, img.clone());
            return Some(img);
        }
    }
    if !st.k.offline() && !st.wanted_covers.iter().any(|(k, _, _)| *k == key) {
        st.wanted_covers.push((key, url, src.clone()));
    }
    None
}

/// A picture as Slint shows it.
pub fn picture(bytes: &[u8], max_side: u32) -> Option<slint::Image> {
    let p = plenty_ui::picture::decode(
        bytes,
        &plenty_ui::picture::Read {
            max_side,
            upright: true,
        },
    )
    .ok()?;
    let rgba = p.to_rgba();
    let buf =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, p.width, p.height);
    Some(slint::Image::from_rgba8(buf))
}

// ------------------------------------------------------------------ lists as Slint draws them

fn tile(st: &mut Ui, t: &VTile) -> MTile {
    let pic = cover_image(st, &t.cover);
    MTile {
        title: s(&t.title),
        line: s(&t.line),
        has_picture: pic.is_some(),
        picture: pic.unwrap_or_default(),
        round: t.round,
        colour: t.colour,
        heart: t.open == "liked",
        spoken: s(&[t.title.as_str(), t.line.as_str()]
            .iter()
            .filter(|x| !x.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(", ")),
    }
}

fn song(st: &mut Ui, r: &VRow) -> MRow {
    let pic = if r.number.is_empty() {
        cover_image(st, &r.cover)
    } else {
        None
    };
    let mut spoken = format!("{}, {}", r.title, r.line);
    if r.downloaded {
        spoken.push_str(&format!(", {}", w("mu_downloaded")));
    }
    MRow {
        title: s(&r.title),
        line: s(&r.line),
        number: s(&r.number),
        has_picture: pic.is_some(),
        picture: pic.unwrap_or_default(),
        downloaded: r.downloaded,
        current: r.current,
        spoken: s(&spoken),
    }
}

fn per_row(win: &MusicWindow) -> usize {
    let w = win.window().size().width as f32 / win.window().scale_factor();
    if w > 900.0 {
        5
    } else if w > 600.0 {
        4
    } else {
        2
    }
}

fn section(
    st: &mut Ui,
    id: &str,
    title: &str,
    tiles: &[VTile],
    rows: &[VRow],
    see_all: bool,
    across: usize,
) -> MSection {
    st.lists.insert(
        id.to_string(),
        (
            tiles.iter().map(|t| t.open.clone()).collect(),
            rows.iter().map(|r| r.key.clone()).collect(),
        ),
    );
    let made: Vec<MTile> = tiles.iter().map(|t| tile(st, t)).collect();
    let rows_of: Vec<MTileRow> = made
        .chunks(across.max(1))
        .enumerate()
        .map(|(i, c)| MTileRow {
            tiles: model(c.to_vec()),
            start: (i * across.max(1)) as i32,
            across: across.max(1) as i32,
        })
        .collect();
    let songs: Vec<MSong> = rows.iter().map(|r| song(st, r)).collect();
    MSection {
        id: s(id),
        title: s(title),
        rows_of_tiles: model(rows_of),
        songs: model(songs),
        see_all,
    }
}

type MSong = MRow;

// ------------------------------------------------------------------ the tabs

const TAB_KEYS: [&str; 4] = [
    "mu_tab_home",
    "mu_tab_search",
    "mu_tab_library",
    "mu_tab_discover",
];
const LIB_CHIPS: [&str; 6] = [
    "mu_playlists",
    "mu_downloads",
    "mu_albums",
    "mu_artists",
    "mu_songs",
    "mu_genres",
];
const DISC_CHIPS: [&str; 4] = [
    "mu_for_you",
    "mu_new_releases",
    "mu_recently_added",
    "mu_radio",
];

fn tab_icon(i: usize) -> slint::Image {
    let svg: &[u8] = match i {
        0 => include_bytes!("../../../plenty-core/crates/plenty-ui/ui/icons/home.svg"),
        1 => include_bytes!("../../../plenty-core/crates/plenty-ui/ui/icons/search.svg"),
        2 => include_bytes!("../ui/icons/library.svg"),
        _ => include_bytes!("../ui/icons/discover.svg"),
    };
    slint::Image::load_from_svg_data(svg).unwrap_or_default()
}

fn show_tabs(win: &MusicWindow, st: &mut Ui) {
    st.lists.clear();
    let across = per_row(win);
    let cur = st.current_key();
    let has_filter = views::has_filter(&st.k);
    win.set_offline(st.k.offline());
    win.set_offline_line(s(&w("mu_offline_banner")));
    win.set_has_filter(has_filter && st.tab != 1);
    win.set_has_sort(st.tab == 2);
    win.set_has_more(st.tab == 2);
    win.set_has_story(st.tab == 3);
    win.set_searchable(st.tab == 1);
    win.set_search_hint(s(&w("mu_search_hint")));
    win.set_main_title(s(&w(TAB_KEYS
        .get(st.tab)
        .copied()
        .unwrap_or("mu_tab_home"))));
    win.set_has_add(st.tab == 2 && st.lib_chip == 0 && !st.k.offline());
    win.set_add_label(s(&w("mu_new_playlist")));
    win.set_empty_title(s(""));
    win.set_empty_line(s(""));
    win.set_empty_button(s(""));
    win.set_empty_second(s(""));
    win.set_intro(s(""));
    win.set_list_line(s(""));
    win.set_list_note(s(""));
    win.set_list_more(s(""));
    win.set_foot(s(""));
    let mut sections: Vec<MSection> = Vec::new();
    match st.tab {
        0 => {
            win.set_chips(strings(&[]));
            if let Some((t, l)) = views::home_empty(&st.k, !st.refreshing.is_empty()) {
                win.set_empty_title(s(&t));
                win.set_empty_line(s(&l));
                if !st.k.offline() && st.refreshing.is_empty() {
                    win.set_empty_button(s(&w("mu_add_source")));
                    win.set_empty_second(s(&w("mu_use_phone_songs")));
                }
            } else {
                for sec in views::home(&st.k, st.phone.as_ref(), cur.as_deref()) {
                    let m = section(
                        st,
                        &sec.id,
                        &sec.title,
                        &sec.tiles,
                        &sec.rows,
                        sec.id == "added",
                        across,
                    );
                    sections.push(m);
                }
                win.set_foot(s(&w("mu_change_home")));
            }
        }
        1 => {
            win.set_chips(strings(&[]));
            if st.query.trim().is_empty() {
                win.set_intro(s(&w("mu_search_intro")));
                let recent: Vec<VRow> =
                    st.k.searches
                        .iter()
                        .map(|q| VRow {
                            key: format!("search:{q}"),
                            title: q.clone(),
                            ..VRow::default()
                        })
                        .collect();
                if !recent.is_empty() {
                    sections.push(section(
                        st,
                        "recent",
                        &w("mu_recent_searches"),
                        &[],
                        &recent,
                        false,
                        across,
                    ));
                }
                let finds: Vec<VRow> =
                    st.k.finds
                        .iter()
                        .take(3)
                        .map(|f| VRow {
                            key: format!("find:{}", f.key()),
                            title: f.title.clone(),
                            line: f.artist.clone(),
                            ..VRow::default()
                        })
                        .collect();
                if !finds.is_empty() {
                    sections.push(section(
                        st,
                        "finds",
                        &w("mu_found_recently"),
                        &[],
                        &finds,
                        false,
                        across,
                    ));
                }
            } else {
                let (artists, songs, albums, playlists) =
                    views::search(&st.k, &st.query, cur.as_deref());
                if artists.is_empty()
                    && songs.is_empty()
                    && albums.is_empty()
                    && playlists.is_empty()
                {
                    win.set_empty_title(s(&w("mu_nothing_matches")));
                    win.set_empty_line(s(&w("mu_nothing_matches_line")));
                }
                for (id, title, tiles, rows) in [
                    ("artists", "mu_artists", artists, vec![]),
                    ("songs", "mu_songs", vec![], songs),
                    ("albums", "mu_albums", albums, vec![]),
                    ("playlists", "mu_playlists", playlists, vec![]),
                ] {
                    if !tiles.is_empty() || !rows.is_empty() {
                        sections.push(section(st, id, &w(title), &tiles, &rows, false, across));
                    }
                }
            }
        }
        2 => {
            let chips: Vec<String> = LIB_CHIPS.iter().map(|k| w(k)).collect();
            win.set_chips(strings(&chips));
            win.set_chip(st.lib_chip as i32);
            let list = views::library_list(
                &st.k,
                views::LIBRARY_TABS
                    .get(st.lib_chip)
                    .copied()
                    .unwrap_or("playlists"),
                cur.as_deref(),
            );
            win.set_list_line(s(&list.line));
            win.set_list_note(s(&list.note));
            win.set_list_more(s(&list.more));
            sections.push(section(
                st,
                "library",
                "",
                &list.tiles,
                &list.rows,
                false,
                across,
            ));
        }
        _ => {
            let chips: Vec<String> = DISC_CHIPS.iter().map(|k| w(k)).collect();
            win.set_chips(strings(&chips));
            win.set_chip(st.disc_chip as i32);
            let m = views::library(&st.k);
            if m.tracks.is_empty() {
                win.set_empty_line(s(&w("mu_discover_empty")));
            } else {
                match st.disc_chip {
                    0 => {
                        if let Some((hours, line)) = views::story_card(&st.k, st.phone.as_ref()) {
                            let card = VTile {
                                open: "story".into(),
                                title: format!("{} · {hours}", w("mu_story_card")),
                                line,
                                colour: 5,
                                ..VTile::default()
                            };
                            sections.push(section(st, "story", "", &[card], &[], false, 1));
                        }
                        let (albums, artists, songs) = views::recently_added(&st.k, cur.as_deref());
                        let few: Vec<VTile> = albums.into_iter().take(8).collect();
                        sections.push(section(
                            st,
                            "added",
                            &w("mu_recently_added"),
                            &few,
                            &[],
                            true,
                            across,
                        ));
                        let _ = (artists, songs);
                        let radio = views::radio(&st.k);
                        if !radio.is_empty() {
                            sections.push(section(
                                st,
                                "radio",
                                &w("mu_radio"),
                                &radio,
                                &[],
                                false,
                                across,
                            ));
                        }
                    }
                    1 => win.set_list_note(s(&w("mu_checking_mb"))),
                    2 => {
                        let (albums, artists, songs) = views::recently_added(&st.k, cur.as_deref());
                        sections.push(section(
                            st,
                            "added_albums",
                            &w("mu_albums"),
                            &albums,
                            &[],
                            false,
                            across,
                        ));
                        sections.push(section(
                            st,
                            "added_artists",
                            &w("mu_artists"),
                            &artists,
                            &[],
                            false,
                            across,
                        ));
                        sections.push(section(
                            st,
                            "added_songs",
                            &w("mu_songs"),
                            &[],
                            &songs,
                            false,
                            across,
                        ));
                    }
                    _ => {
                        let radio = views::radio(&st.k);
                        sections.push(section(st, "radio", "", &radio, &[], false, across));
                    }
                }
            }
        }
    }
    win.set_sections(model(sections));
    show_mini(win, st);
}

fn show_mini(win: &MusicWindow, st: &mut Ui) {
    let cur = st.player.current(&st.k).cloned();
    win.set_mini(cur.is_some());
    win.set_playing(st.player.playing);
    if let Some(t) = cur {
        win.set_mini_title(s(&t.title));
        let src =
            st.k.account(&t.source_id)
                .map(|a| a.name.clone())
                .unwrap_or_default();
        win.set_mini_line(s(&format!("{} · {src}", t.artist)));
        let pic = cover_image(st, &t.cover.clone().map(|c| (t.source_id.clone(), c)));
        win.set_mini_has_picture(pic.is_some());
        win.set_mini_picture(pic.unwrap_or_default());
        let len = t.duration_ms.max(1) as f32;
        win.set_progress(st.player.position_ms as f32 / len);
    }
}

// ------------------------------------------------------------------ opened: album, artist, playlist, Liked songs

fn open_thing(win: &MusicWindow, st: &mut Ui, what: &str) {
    if let Some(key) = what.strip_prefix("playlist:") {
        if !st.playlist_songs.contains_key(key) {
            if let Some(p) =
                st.k.merged(None)
                    .playlists
                    .iter()
                    .find(|p| p.key() == key)
                    .cloned()
            {
                work::fetch_playlist(st, p);
            }
        }
    }
    st.opened.push(what.to_string());
    push_screen(win, st, 10);
    show_opened(win, st);
}

fn show_opened(win: &MusicWindow, st: &mut Ui) {
    let Some(what) = st.opened.last().cloned() else {
        return;
    };
    let cur = st.current_key();
    let songs = what
        .strip_prefix("playlist:")
        .and_then(|k| st.playlist_songs.get(k).cloned());
    let o = views::open(&st.k, &what, songs, cur.as_deref());
    st.opened_keys = o.keys.clone();
    st.opened_from = o.from.clone();
    st.opened_pin = o.pin.clone();
    win.set_o_title(s(&o.title));
    win.set_o_line(s(&o.line));
    let pic = cover_image(st, &o.cover);
    win.set_o_has_picture(pic.is_some());
    win.set_o_picture(pic.unwrap_or_default());
    win.set_o_round(o.round);
    win.set_o_heart(what == "liked");
    win.set_o_pinned(
        o.pin
            .as_ref()
            .map(|p| st.k.pins.iter().any(|x| x.key() == p.key()))
            .unwrap_or(false),
    );
    win.set_o_all_downloaded(o.all_downloaded);
    let empty = o.keys.is_empty();
    win.set_o_empty_title(s(if empty { &o.empty.0 } else { "" }));
    win.set_o_empty_line(s(if empty { &o.empty.1 } else { "" }));
    let across = per_row(win);
    let mut secs = Vec::new();
    if !o.albums.is_empty() {
        secs.push(section(
            st,
            "o_albums",
            &w("mu_albums"),
            &o.albums,
            &[],
            false,
            across,
        ));
    }
    let rows = o.rows.clone();
    secs.push(section(
        st,
        "o_songs",
        &if o.albums.is_empty() {
            String::new()
        } else {
            w("mu_songs")
        },
        &[],
        &rows,
        false,
        across,
    ));
    win.set_o_sections(model(secs));
    show_mini(win, st);
}

// ------------------------------------------------------------------ playing

fn play_keys(
    win: &MusicWindow,
    st: &mut Ui,
    keys: Vec<String>,
    start: usize,
    from: &str,
    shuffle: bool,
) {
    if keys.is_empty() {
        return;
    }
    let seed = now_ms() as u64;
    st.player.play(keys, start, from, shuffle, seed);
    started(win, st);
}

/// A song started (or the queue changed): what's kept, the media session, and the screens.
fn started(win: &MusicWindow, st: &mut Ui) {
    let saved = st.player.save();
    let _ = st.k.save_queue(&saved);
    if let Some(t) = st.player.current(&st.k).cloned() {
        match music_logic::sources::stream(&st.k, st.phone.as_ref(), &t, None) {
            Some(music_logic::sources::Stream::Url { converted, .. }) => {
                st.player.converted = converted
            }
            Some(_) => st.player.converted = false,
            None => {
                st.player.playing = false;
                say(win, st, &w("mu_cant_play"), false);
            }
        }
    }
    sound::follow(
        &st.k,
        &st.player,
        st.phone.as_ref(),
        &st.http,
        st.more.speaker.is_some(),
    );
    let now = st.player.now_playing(&st.k);
    st.phone.media(&now, None);
    more::after_started(st);
    refresh(win, st);
}

fn refresh(win: &MusicWindow, st: &mut Ui) {
    match win.get_screen() {
        0 => show_tabs(win, st),
        10 => show_opened(win, st),
        11 => show_now_playing(win, st),
        12 => show_listen(win, st),
        15 => more::show_page(win, st),
        16 => more::show_car(win, st),
        _ => show_mini(win, st),
    }
    work::fetch_covers(st);
}

/// Shuffle and repeat, with the words a screen reader says, for Now playing and car mode (even with nothing playing).
fn show_modes(win: &MusicWindow, st: &Ui) {
    win.set_np_shuffle(st.player.queue.shuffle);
    win.set_np_shuffle_label(s(&w(if st.player.queue.shuffle {
        "mu_shuffle_on"
    } else {
        "mu_shuffle_off"
    })));
    win.set_np_repeat(match st.player.queue.repeat {
        music::queue::Repeat::Off => 0,
        music::queue::Repeat::All => 1,
        music::queue::Repeat::One => 2,
    });
    win.set_np_repeat_label(s(&st.player.repeat_words()));
}

fn show_now_playing(win: &MusicWindow, st: &mut Ui) {
    let Some(t) = st.player.current(&st.k).cloned() else {
        return;
    };
    let from = st.player.queue.from.clone();
    let (kind, name) = from
        .split_once(" · ")
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .unwrap_or(("".into(), from.clone()));
    win.set_np_from_label(s(&fill("mu_playing_from", &[&kind.to_uppercase()])));
    win.set_np_from(s(&name));
    win.set_np_title(s(&t.title));
    win.set_np_artist(s(&t.artist));
    let pic = cover_image(st, &t.cover.clone().map(|c| (t.source_id.clone(), c)));
    win.set_np_has_picture(pic.is_some());
    win.set_np_picture(pic.unwrap_or_default());
    win.set_np_liked(t.liked);
    win.set_np_can_like(
        music::sources::caps(
            st.k.account(&t.source_id)
                .map(|a| a.kind.as_str())
                .unwrap_or(""),
        )
        .contains(&music::sources::Cap::Like),
    );
    let len = t.duration_ms.max(1);
    win.set_np_seek(st.player.position_ms as f32 / len as f32);
    win.set_np_at(s(&music::matching::mmss(st.player.position_ms)));
    win.set_np_length(s(&music::matching::mmss(t.duration_ms)));
    win.set_np_label(s(&st.player.source_label(&st.k)));
    show_modes(win, st);
    win.set_np_output(s(&st.phone.output()));
    win.set_np_sleeping(st.player.sleep.is_some());
    win.set_np_sleep_line(s(&st.player.sleep_words(now_ms()).unwrap_or_default()));
    win.set_playing(st.player.playing);
    let lines: Vec<MLyric> = {
        let at = music::carry::line_at(&st.lyrics, st.player.position_ms);
        st.lyrics
            .iter()
            .enumerate()
            .map(|(i, l)| MLyric {
                text: s(&l.text),
                now: Some(i) == at,
            })
            .collect()
    };
    let note = if st.lyrics.is_empty() {
        w("mu_no_lyrics")
    } else {
        String::new()
    };
    win.set_np_lyrics_note(s(&note));
    win.set_np_lyrics(model(lines));
    let cur = st.current_key();
    let queue: Vec<MRow> = st
        .player
        .queue
        .up_next()
        .iter()
        .filter_map(|(_, key)| {
            st.k.track(key)
                .map(|t| views::row(&st.k, t, false, cur.as_deref()))
        })
        .collect::<Vec<_>>()
        .iter()
        .map(|r| song(st, r))
        .collect();
    win.set_np_queue(model(queue));
}

// ------------------------------------------------------------------ Listen

fn show_listen(win: &MusicWindow, st: &mut Ui) {
    win.set_l_note(s(&music_logic::listen::note(&st.k)));
    let waiting = music_logic::listen::waiting(&st.k).len();
    win.set_l_waiting(s(&if waiting > 0 {
        fill("mu_waiting_clips", &[&waiting.to_string()])
    } else {
        String::new()
    }));
    let finds: Vec<VRow> =
        st.k.finds
            .iter()
            .take(25)
            .map(|f| VRow {
                key: f.key(),
                title: f.title.clone(),
                line: f.artist.clone(),
                ..VRow::default()
            })
            .collect();
    let rows: Vec<MRow> = finds.iter().map(|r| song(st, r)).collect();
    win.set_l_finds(model(rows));
    listen::show(win, st);
}

// ------------------------------------------------------------------ Settings

fn show_settings(win: &MusicWindow, st: &mut Ui) {
    let cx = st.ctx();
    let page = {
        let own = |id: &str| st.own_page(id);
        st.nav.page(&st.shared, &cx, &own)
    };
    let icon_name = {
        let own = |id: &str| st.own_page(id);
        st.nav.header_icon(&st.shared, &cx, &own)
    };
    let (img, has, is_app) = settings_header_icon(&icon_name, APP_ICON);
    win.set_settings_header_icon(img);
    win.set_settings_has_header_icon(has);
    win.set_settings_header_is_app(is_app);
    win.set_settings_title(s(&if st.nav.stack.is_empty() {
        w("settings")
    } else {
        page.title.clone()
    }));
    win.set_settings_header(s(&if st.nav.stack.is_empty() {
        w("app_home_name")
    } else {
        page.title.clone()
    }));
    win.set_settings_line(s(&page.description));
    win.set_settings_sections(settings_sections(&page));
}

fn settings_tapped(win: &MusicWindow, st: &mut Ui, sec: usize, row: usize) {
    let cx = st.ctx();
    let r = {
        let own = |id: &str| st.own_page(id);
        st.nav.row(&st.shared, &cx, &own, sec, row)
    };
    let Some(r) = r else {
        return;
    };
    match st.nav.tap(&r) {
        Tapped::Opened => show_settings(win, st),
        Tapped::Choose {
            title,
            options,
            chosen,
        } => {
            st.asking = Asking::Setting;
            win.set_choice_title(s(&title));
            win.set_choice_options(strings(&options));
            win.set_choice_index(chosen as i32);
            win.set_dialog(1);
        }
        Tapped::Set(key, v) => set_setting(win, st, &key, &v),
        Tapped::Action(id) => {
            if !othersync::row_action(win, st, &id, row) {
                settings_action(win, st, &id)
            }
        }
        Tapped::Colour => {
            if let plenty_ui::settings::Row::Colour {
                title,
                key,
                palette,
                chosen,
                ..
            } = r.base()
            {
                open_colour(win, title, key, palette, *chosen);
            }
        }
        // Transfer between devices' buttons and What's stored (Plenty Core 0.32.0): Music's answers (glue.rs)
        Tapped::Move(m) => settings_action(win, st, m.id()),
        // Help and About's links (Plenty Software, Help, the privacy policy)
        Tapped::Open(url) => st.phone.open_link(&url),
        // Settings › Plenty Connect › Join Plenty Connect: Plenty Core's one join flow
        Tapped::Join => connect::open_join(win, st),
        Tapped::Nothing => {}
    }
}

fn set_setting(win: &MusicWindow, st: &mut Ui, key: &str, v: &Value) {
    if glue::set(win, st, key, v) {
        show_settings(win, st);
        return;
    }
    if st.shared.set(key, v) {
        st.save();
        apply_look(win, st);
        if key == "plenty_offline" || key == "plenty_proxy" {
            if let Some(problem) = apply_outside(&st.shared) {
                say(win, st, &problem, false);
            }
        }
    } else {
        match pages::set(&mut st.k, st.phone.as_ref(), key, v) {
            // the equaliser's switch or preset: heard straight away, as 0.20.4's applyEq
            Ok(true) if key.starts_with("eq_") => sound::apply_eq(&st.k, st.phone.as_ref()),
            Ok(true) => {}
            Ok(false) => say(win, st, &w("mu_value_cant_be_used"), false),
            Err(e) => say(win, st, &e, false),
        }
    }
    show_settings(win, st);
}

fn settings_action(win: &MusicWindow, st: &mut Ui, id: &str) {
    // What this app sent's Clear this list
    if plenty_shell::privacy_round::action(id) {
        return;
    }
    if glue::action(win, st, id) || connect::action(win, st, id) || othersync::action(win, st, id) {
        return;
    }
    if let Some(d) = plenty_ui::actions::action(id, &pages::app(), &st.phone.android()) {
        match d {
            plenty_ui::actions::Do::Open(u) => st.phone.open_link(&u),
            plenty_ui::actions::Do::Copy(t) => {
                st.phone.copy(&t);
                say(win, st, &w("mu_copied"), false);
            }
            plenty_ui::actions::Do::System(sys) => st.phone.open_system(match sys {
                plenty_ui::actions::System::Accessibility => "accessibility",
                plenty_ui::actions::System::Notifications => "notifications",
                plenty_ui::actions::System::AppDetails => "app",
            }),
            plenty_ui::actions::Do::Confirm {
                title,
                body,
                button,
                danger,
                then,
            } => confirm(win, st, &title, &body, &button, danger, &then),
            plenty_ui::actions::Do::Help => open_help(win, st),
            plenty_ui::actions::Do::Feedback => open_feedback(win, st),
            plenty_ui::actions::Do::ResetSettings => {
                st.shared = Shared::default();
                let _ = music_logic::data::reset(&mut st.k);
                st.save();
                apply_look(win, st);
                show_settings(win, st);
            }
        }
        return;
    }
    if let Some(i) = pages::SOURCE_IDS.iter().position(|x| *x == id) {
        if let Some(a) = st.k.accounts.get(i).cloned() {
            source_menu(win, st, &a);
        }
        return;
    }
    match id {
        // Permissions: ask, or open Android's page for it once it's allowed
        "microphone" | "audio" | "nearby" | "notifications" => {
            if st.phone.permission_allowed(id) {
                st.phone.open_system(if id == "notifications" {
                    "notifications"
                } else {
                    "app"
                });
            } else {
                st.phone.ask(id);
            }
        }
        "bin" => show_bin(win, st),
        "add_source" => open_add_source(win, st),
        "add_from_connect" => fromconnect::start(win, st),
        "pc_manual" => fromconnect::sign_in_myself(win, st),
        "smart_playlists" => more::pick_playlists(win, st),
        "eq_custom" => more::open_eq(win, st),
        "refresh_all" => {
            let ids: Vec<String> =
                st.k.accounts
                    .iter()
                    .filter(|a| a.enabled)
                    .map(|a| a.id.clone())
                    .collect();
            for i in ids {
                work::refresh_source(st, &i);
            }
            say(win, st, &w("mu_refreshing"), false);
        }
        "home_reset" => {
            let _ = pages::home_reset(&mut st.k);
            say(win, st, &w("mu_home_reset_done"), false);
            show_settings(win, st);
        }
        "remove_downloads" => confirm(
            win,
            st,
            &w("mu_remove_all_q"),
            &w("mu_remove_all_body"),
            &w("mu_remove"),
            true,
            "remove_downloads_now",
        ),
        "clear_finds" => ask_clear_finds(win, st),
        "clear_finds_now" => clear_finds(win, st),
        "audd_token" | "acr_key" | "acr_secret" | "odesli_key" | "ma_token" => {
            let key: &'static str = match id {
                "audd_token" => "audd_token",
                "acr_key" => "acr_key",
                "acr_secret" => "acr_secret",
                "odesli_key" => "odesli_key",
                _ => "ma_token",
            };
            ask_text(win, st, Asking::Secret(key), &r_title(key), "", "", true);
        }
        "acr_host" => {
            let now = st.k.prefs.text("acr_host");
            ask_text(
                win,
                st,
                Asking::Text("acr_host"),
                &w("mu_acr_host"),
                "",
                &now,
                false,
            );
        }
        "ma_url" => {
            let now = st.k.prefs.text("ma_url");
            ask_text(
                win,
                st,
                Asking::Text("ma_url"),
                &w("mu_ma_address"),
                &w("mu_ma_address_example"),
                &now,
                false,
            );
        }
        "add_np_widget" | "add_listen_widget" => {
            if !st.phone.add_widget(id) {
                say(win, st, &w("mu_add_widget_how"), true);
            }
        }
        "car_now" => more::open_car(win, st),
        "app_lock" => {
            let lock = lock_of(&st.k);
            let purpose = if lock.on {
                plenty_ui::lock::Purpose::TurnOff
            } else {
                plenty_ui::lock::Purpose::TurnOn
            };
            open_lock(win, purpose, &lock);
        }
        "add_tile" => say(win, st, &w("mu_add_tile_how"), true),
        "ma_forget" => {
            st.k.set_secret(st.phone.as_ref(), "ma_token", "");
            st.k.prefs.put("ma_url", Val::Text(String::new()));
            let _ = st.k.save_state();
            show_settings(win, st);
        }
        // Space used only shows how much the downloads take
        _ => {}
    }
}

/// What the deck heard, on the screen's thread: the queue moves on, a play is counted, the list ended.
pub fn heard(win: &MusicWindow, st: &mut Ui, h: &sound::Heard) {
    let http = st.http.clone();
    let phone = st.phone.clone();
    match sound::react(&mut st.k, &mut st.player, phone.as_ref(), &http, h) {
        sound::After::Nothing => {}
        sound::After::Changed => started(win, st),
        sound::After::CantPlay => {
            say(win, st, &w("mu_cant_play"), false);
            started(win, st);
        }
    }
}

/// Listen starts listening (the tile and Music's own widget).
fn start_listening(win: &MusicWindow, st: &mut Ui) {
    if st.listening.is_none() {
        listen::start(win, st);
    }
}

fn r_title(key: &str) -> String {
    w(match key {
        "audd_token" => "mu_audd_token",
        "acr_key" => "mu_acr_key",
        "acr_secret" => "mu_acr_secret",
        "odesli_key" => "mu_odesli_key",
        _ => "mu_ma_token",
    })
}

fn source_menu(win: &MusicWindow, st: &mut Ui, a: &Account) {
    let items = vec![
        (w("mu_source_menu_change"), false, "change"),
        (w("mu_refresh_now"), false, "refresh"),
        (
            if a.enabled {
                w("mu_turn_off_source")
            } else {
                w("mu_turn_on_source")
            },
            false,
            "toggle",
        ),
        (w("mu_move_up"), false, "up"),
        (w("mu_move_down"), false, "down"),
        (w("mu_remove"), true, "remove"),
    ];
    let items: Vec<(String, bool, &str)> = if a.kind == "local" {
        items
            .into_iter()
            .filter(|i| i.2 != "remove" && i.2 != "change")
            .collect()
    } else {
        items
    };
    open_menu(
        win,
        st,
        MenuFor::Source(a.id.clone()),
        items
            .iter()
            .map(|(t, d, id)| (t.clone(), *d, id.to_string()))
            .collect(),
        false,
    );
}

fn show_bin(win: &MusicWindow, st: &mut Ui) {
    st.k.tidy_bin(now_ms());
    win.set_bin_title(s(&w("plenty_bin")));
    win.set_bin_explain(s(&if st.k.bin_explained {
        String::new()
    } else {
        w("mu_bin_line")
    }));
    win.set_bin_nothing(s(&w("mu_bin_nothing")));
    win.set_bin_empty_label(s(&w("plenty_bin_empty")));
    win.set_bin_restore(s(&w("plenty_bin_restore")));
    let items: Vec<BinItem> =
        st.k.bin
            .iter()
            .map(|b| BinItem {
                title: s(&b.title),
                line: s(&b.line),
            })
            .collect();
    win.set_bin_items(model(items));
    win.set_bin_use(st.shared.use_bin);
    if !st.k.bin_explained {
        st.k.bin_explained = true;
        st.save();
    }
    win.set_screen(5);
}

fn apply_look(win: &MusicWindow, st: &Ui) {
    apply_theme(win, &st.shared.choices, st.phone.dark(), BAR, ACCENT);
    st.phone.secure_screen(st.shared.hide_screens);
}

// ------------------------------------------------------------------ menus, dialogs, messages

fn open_menu(
    win: &MusicWindow,
    st: &mut Ui,
    what: MenuFor,
    items: Vec<(String, bool, String)>,
    at_action: bool,
) {
    st.menu = what;
    st.menu_ids = items.iter().map(|(_, _, id)| id.clone()).collect();
    let m: Vec<MenuItem> = items
        .iter()
        .map(|(t, d, _)| MenuItem {
            title: s(t),
            line: s(""),
            ticked: false,
            danger: *d,
        })
        .collect();
    win.set_menu_items(model(m));
    win.set_menu_at_action(at_action);
    win.set_menu(1);
}

fn open_ticked_menu(
    win: &MusicWindow,
    st: &mut Ui,
    what: MenuFor,
    items: Vec<(String, bool, String)>,
) {
    st.menu = what;
    st.menu_ids = items.iter().map(|(_, _, id)| id.clone()).collect();
    let m: Vec<MenuItem> = items
        .iter()
        .map(|(t, ticked, _)| MenuItem {
            title: s(t),
            line: s(""),
            ticked: *ticked,
            danger: false,
        })
        .collect();
    win.set_menu_items(model(m));
    win.set_menu_at_action(true);
    win.set_menu(1);
}

fn say(win: &MusicWindow, st: &mut Ui, text: &str, undo: bool) {
    if !undo {
        st.undo = None;
    }
    win.set_can_undo(undo && st.undo.is_some());
    if win.get_screen() == 1 {
        win.set_settings_message(s(text));
    } else {
        win.set_message(s(text));
    }
}

/// Clearing the whole list of finds asks first (a big delete, Standard §6.5), saying how many go to the bin.
fn ask_clear_finds(win: &MusicWindow, st: &mut Ui) {
    let n = st.k.finds.len() as i64;
    if n == 0 {
        return;
    }
    confirm(
        win,
        st,
        &fill("mu_clear_finds_q", &[&count("mu_finds_n", n)]),
        &w("mu_clear_finds_body"),
        &w("mu_clear"),
        true,
        "clear_finds_now",
    );
}

/// The finds to the bin, with Undo.
fn clear_finds(win: &MusicWindow, st: &mut Ui) {
    let keys: Vec<String> = st.k.finds.iter().map(|f| f.key()).collect();
    let before = st.k.bin.len();
    let _ = music_logic::listen::remove(&mut st.k, &keys, now_ms());
    st.undo = Some(
        st.k.bin
            .iter()
            .take(st.k.bin.len().saturating_sub(before))
            .cloned()
            .collect(),
    );
    say(win, st, &w("mu_moved_to_bin"), true);
    if win.get_screen() == 12 {
        show_listen(win, st);
    } else {
        show_settings(win, st);
    }
}

fn confirm(
    win: &MusicWindow,
    st: &mut Ui,
    title: &str,
    body: &str,
    button: &str,
    danger: bool,
    then: &str,
) {
    st.asking = Asking::Confirm(then.to_string());
    win.set_confirm_title(s(title));
    win.set_confirm_body(s(body));
    win.set_confirm_button(s(button));
    win.set_confirm_danger(danger);
    win.set_dialog(5);
}

fn ask_text(
    win: &MusicWindow,
    st: &mut Ui,
    what: Asking,
    title: &str,
    body: &str,
    text: &str,
    secret: bool,
) {
    st.asking = what;
    win.set_text_title(s(title));
    win.set_text_body(s(body));
    win.set_text_label(s(title));
    win.set_text_main(s(&w("mu_save")));
    win.set_text_secret(secret);
    win.set_text_text(s(text));
    win.set_dialog(22);
}

/// What the household's server said for Requests: (when it was asked, the answer; None when it couldn't be reached).
type RequestsAnswer = (
    i64,
    Option<(music::connect::Config, Vec<music::connect::Request>)>,
);

thread_local! {
    /// Requests' check of the server: asked when the page opens (again after a minute), the page drawn again with it.
    static REQUESTS: RefCell<(bool, Option<RequestsAnswer>)> = const { RefCell::new((false, None)) };
}

/// Settings › Requests, with what the household's server says (asked away from the screen when it's opened).
fn requests_page(st: &Ui, joined: bool) -> Page {
    let (asking, got) = REQUESTS.with(|r| r.borrow().clone());
    let fresh = got.as_ref().is_some_and(|(at, _)| now_ms() - at < 60_000);
    if joined && !asking && !fresh {
        if let Some(c) = st.phone.client().filter(|c| c.is_joined()) {
            REQUESTS.with(|r| r.borrow_mut().0 = true);
            std::thread::spawn(move || {
                let server = connect::ClientServer(&c);
                let answer = music_logic::connect::config(&server)
                    .map(|cfg| (cfg, music_logic::connect::requests(&server)));
                work::back(move |w, u| {
                    REQUESTS.with(|r| *r.borrow_mut() = (false, Some((now_ms(), answer))));
                    if w.get_screen() == 1 {
                        show_settings(w, u);
                    }
                });
            });
        }
    }
    let check = got
        .as_ref()
        .map(|(_, a)| a.as_ref().map(|(c, l)| (c, l.as_slice())));
    pages::requests_page(&st.k, joined, if fresh || !asking { check } else { None })
}

/// Help: Music's own questions (docs/help.md), then the family's (Plenty Core 0.33.0's HelpScreen), with More help on
/// the web and Send feedback.
fn open_help(win: &MusicWindow, st: &mut Ui) {
    let items: Vec<HelpItem> = plenty_ui::help::items(&pages::help_questions())
        .into_iter()
        .map(|(q, a)| HelpItem {
            question: q.into(),
            answer: a.into(),
        })
        .collect();
    win.set_help_items(model(items));
    push_screen(win, st, 17);
}

/// Send feedback (Plenty Core 0.33.0's FeedbackScreen): Email it or Report on GitHub, from the person's own app.
fn open_feedback(win: &MusicWindow, st: &mut Ui) {
    win.set_feedback_details(s(&st.phone.feedback_details()));
    push_screen(win, st, 18);
}

fn push_screen(win: &MusicWindow, st: &mut Ui, screen: i32) {
    let now = win.get_screen();
    if now != screen || screen == 10 {
        st.screen_stack.push(now);
    }
    // an album, artist or playlist opened from the tabs (or from one beside them) shows beside them on a wide screen
    if screen == 10 {
        win.set_from_tabs(now == 0 || (now == 10 && win.get_from_tabs()));
    }
    win.set_screen(screen);
}

fn screen_back(win: &MusicWindow, st: &mut Ui) {
    if win.get_screen() == 10 {
        st.opened.pop();
    }
    if win.get_screen() == 12 {
        listen::stop(win, st);
        st.shown = listen::Shown::default();
    }
    let to = st.screen_stack.pop().unwrap_or(0);
    win.set_screen(to);
    // the bottom bar follows Back to the right tab
    if to == 0 {
        win.set_tab(st.tab as i32);
    }
    refresh(win, st);
}

// ------------------------------------------------------------------ add a music source

/// The kinds Add a music source offers, in order (the form's fields follow the place in this list). A Network folder
/// (SMB) comes last and is offered once Plenty Core's SMB client is in (family answer 81; `sources::SMB_READY`).
const KIND_IDS: [&str; 6] = ["jellyfin", "emby", "subsonic", "webdav", "local", "smb"];

/// The kinds offered now.
fn kinds_offered() -> &'static [&'static str] {
    if music_logic::sources::SMB_READY {
        &KIND_IDS
    } else {
        KIND_IDS.get(..5).unwrap_or(&KIND_IDS)
    }
}

/// Whether a kind has an away-from-home address (the servers; a WebDAV or network folder has one address).
fn kind_has_away(kind: &str) -> bool {
    matches!(kind, "jellyfin" | "emby" | "subsonic")
}

/// The away-from-home address's example (the family's server-form example).
const AWAY_EXAMPLE: &str = "https://music.example.com";

/// The address box's example for a kind: the server's own port at home.
fn home_example(kind: &str) -> &'static str {
    match kind {
        "jellyfin" | "emby" => "http://192.168.1.20:8096",
        "subsonic" => "http://192.168.1.20:4533",
        "webdav" => "https://files.example.com/dav",
        _ => "",
    }
}

fn open_add_source(win: &MusicWindow, st: &mut Ui) {
    win.set_as_title(s(&w("mu_add_source")));
    let kinds: Vec<String> = kinds_offered()
        .iter()
        .map(|k| w(&format!("mu_kind_{k}")))
        .collect();
    win.set_as_kinds(strings(&kinds));
    win.set_as_kind(0);
    let setters: [fn(&MusicWindow, SharedString); 6] = [
        MusicWindow::set_as_name,
        MusicWindow::set_as_url,
        MusicWindow::set_as_away,
        MusicWindow::set_as_user,
        MusicWindow::set_as_password,
        MusicWindow::set_as_path,
    ];
    for f in setters {
        f(win, s(""));
    }
    win.set_as_note(s(""));
    win.set_as_phone_note(s(&w("mu_phone_songs_in")));
    let per_kind = |f: &dyn Fn(&str) -> String| -> slint::ModelRc<SharedString> {
        strings(&kinds_offered().iter().map(|k| f(k)).collect::<Vec<_>>())
    };
    win.set_as_home_labels(per_kind(&|k: &str| {
        w(match k {
            "smb" => "mu_smb_computer",
            k if kind_has_away(k) => "mu_address",
            _ => "mu_server_address",
        })
    }));
    win.set_as_name_hints(per_kind(&|k: &str| {
        if k == "local" {
            String::new()
        } else {
            w(&format!("mu_as_name_hint_{k}"))
        }
    }));
    win.set_as_home_hints(per_kind(&|k: &str| {
        if k == "smb" {
            w("mu_as_smb_hint")
        } else {
            home_example(k).to_string()
        }
    }));
    win.set_as_folder_labels(per_kind(&|k: &str| match k {
        "webdav" => w("mu_webdav_folder"),
        "smb" => w("mu_smb_share"),
        _ => String::new(),
    }));
    win.set_as_folder_hints(per_kind(&|k: &str| match k {
        "webdav" => w("mu_as_folder_hint"),
        "smb" => w("mu_as_share_hint"),
        _ => String::new(),
    }));
    win.set_as_editing(false);
    win.set_as_password_hint(s(""));
    st.editing_source = None;
    win.set_as_away_hint(s(AWAY_EXAMPLE));
    win.set_as_user_hint(s(&w("mu_as_user_hint")));
    win.set_as_either(s(&w("mu_as_either")));
    win.set_as_problem(s(""));
    win.set_as_busy(false);
    push_screen(win, st, 14);
}

/// Change in a source's menu: Add a music source filled in with it (its kind fixed; the password left empty, and kept
/// when nothing is typed), as 0.20.4's SourceActivity did. It's where an away-from-home address is added later.
fn open_change_source(win: &MusicWindow, st: &mut Ui, a: Account) {
    open_add_source(win, st);
    win.set_as_title(s(&w("mu_change_source")));
    let at = kinds_offered()
        .iter()
        .position(|k| *k == a.kind)
        .unwrap_or(0);
    win.set_as_kind(at as i32);
    win.set_as_name(s(&a.name));
    win.set_as_url(s(a.url.trim_end_matches('/')));
    win.set_as_away(s(a.away_url.trim_end_matches('/')));
    win.set_as_user(s(&a.user));
    win.set_as_path(s(&a.path));
    win.set_as_editing(true);
    win.set_as_password_hint(s(&w("mu_as_password_keep")));
    st.editing_source = Some(a);
}

// ------------------------------------------------------------------ the start

/// Starts the app on the window.
/// The shared settings Music keeps in its state (as a JSON text under "shared").
pub(crate) fn shared_of(k: &Kept) -> Shared {
    k.state
        .get("shared")
        .and_then(|v| v.as_text().map(str::to_string))
        .and_then(|t| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&t).ok())
        .map(|m| Shared::from_prefs(&m))
        .unwrap_or_default()
}

pub fn run(win: &MusicWindow, phone: Rc<dyn AppPhone>) {
    let app_dir = phone
        .app_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let mut k = Kept::load(&app_dir, phone.as_ref());
    if let Err(e) = music_logic::takeover::run(&mut k, phone.as_ref()) {
        phone.log(&format!("takeover problem ({} words)", e.0.len()));
    }
    let shared = shared_of(&k);
    let mut player = Player::restore(&k);
    // the media service may be playing already (a widget, Plenty Clock): the screens take it as it is
    if let Some(d) = sound::status() {
        if d.current.is_some() && d.current.as_deref() == player.queue.current() {
            player.playing = d.playing;
            player.position_ms = d.position_ms as i64;
        }
    }
    UI_EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let start = ["home", "search", "library", "discover"]
        .iter()
        .position(|t| *t == k.prefs.text("start_tab"))
        .unwrap_or(0);
    let lib_chip = views::LIBRARY_TABS
        .iter()
        .position(|t| *t == k.prefs.text("library_tab"))
        .unwrap_or(0);
    let opened_before = k.opened || (k.taken_over && !k.accounts.iter().all(|a| a.kind == "local"));
    let st = Rc::new(RefCell::new(Ui {
        genuine: phone.genuine(),
        http: phone.http(),
        phone: phone.clone(),
        k,
        player,
        nav: Nav::default(),
        shared,
        tab: start,
        lib_chip,
        disc_chip: 0,
        query: String::new(),
        refreshing: Vec::new(),
        lists: HashMap::new(),
        opened: Vec::new(),
        opened_keys: Vec::new(),
        opened_from: String::new(),
        opened_pin: None,
        screen_stack: Vec::new(),
        menu: MenuFor::None,
        menu_ids: Vec::new(),
        asking: Asking::None,
        undo: None,
        covers: HashMap::new(),
        wanted_covers: Vec::new(),
        story: Period::Year,
        lyrics: Vec::new(),
        sleep_fading: false,
        listening: None,
        shown: listen::Shown::default(),
        playlist_songs: HashMap::new(),
        more: more::More::default(),
        editing_source: None,
    }));
    // offline mode, the proxy, What this app sent and the sharing switches, from the start
    let _ = apply_outside(&st.borrow().shared);
    work::set(win, &st);
    UI_ALIVE.store(true, std::sync::atomic::Ordering::SeqCst);
    words(win);
    let tabs: Vec<Tab> = TAB_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| Tab {
            label: s(&w(k)),
            icon: tab_icon(i),
            action: false,
        })
        .collect();
    win.set_tabs(model(tabs));
    win.set_tab(start as i32);
    win.set_start_tab(start as i32);
    if let Ok(mut u) = st.try_borrow_mut() {
        apply_look(win, &u);
        if opened_before {
            win.set_screen(0);
            show_tabs(win, &mut u);
        } else {
            first_open_words(win);
            win.set_screen(2);
            connect::offer_at_first_open(win, &mut u);
        }
        connect::schedule(&u);
        othersync::schedule(&u);
        for id in music_logic::sources::old(&u.k, now_ms()) {
            work::refresh_source(&mut u, &id);
        }
        let now = u.player.now_playing(&u.k);
        if !now.id.is_empty() {
            u.phone.media(&now, None);
        }
        more::smart(&mut u);
        more::start_downloads(win, &mut u);
    }
    wire(win, &st);
    wire_app_lock(win, &st);
    let lock = st.try_borrow().map(|u| lock_of(&u.k)).ok();
    if let Some(lock) = lock.filter(|l| l.on) {
        open_lock(win, plenty_ui::lock::Purpose::Open, &lock);
    }
}

/// App lock: the lock screen's answers kept, and locking when the app comes back after its time.
fn wire_app_lock(win: &MusicWindow, st: &Rc<RefCell<Ui>>) {
    let (st_get, st_put, st_life) = (st.clone(), st.clone(), st.clone());
    let w2 = win.as_weak();
    let phone = st.try_borrow().map(|u| u.phone.clone()).ok();
    wire_lock(
        win,
        move || {
            st_get
                .try_borrow()
                .map(|u| lock_of(&u.k))
                .unwrap_or_default()
        },
        move |lock, outcome| {
            let Ok(mut u) = st_put.try_borrow_mut() else {
                return;
            };
            keep_lock(&mut u.k, &lock);
            if let Some(w) = w2.upgrade() {
                if let Some(plenty_ui::lock::Outcome::On(said)) = outcome {
                    w.set_message(said.as_str().into());
                }
                if w.get_screen() == 1 {
                    show_settings(&w, &mut u);
                }
            }
        },
        move |then| {
            if let Some(p) = phone.as_ref() {
                p.ask_fingerprint(Box::new(move |a| then(a == 1)));
            }
        },
    );
    let w3 = win.as_weak();
    LIFE.with(|l| {
        *l.borrow_mut() = Some(Box::new(move |back| {
            let Some(w) = w3.upgrade() else {
                return;
            };
            let Ok(mut u) = st_life.try_borrow_mut() else {
                return;
            };
            let now = now_ms();
            let mut lock = lock_of(&u.k);
            if back {
                if !w.get_lock_shown() && lock.locks(now) {
                    open_lock(&w, plenty_ui::lock::Purpose::Open, &lock);
                }
            } else if !w.get_lock_shown() {
                lock.left(now);
                keep_lock(&mut u.k, &lock);
            }
        }));
    });
}

fn first_open_words(win: &MusicWindow) {
    win.set_fo_title(s(&w("app_name")));
    win.set_fo_body(s(&w("mu_first_body")));
    win.set_fo_main(s(&w("plenty_welcome_backup_no")));
    win.set_fo_second(s(&w("plenty_welcome_backup_yes")));
    win.set_fo_third(s(&w("mu_fo_join")));
    win.set_fo_link(s(&w("mu_fo_privacy")));
}

fn words(win: &MusicWindow) {
    win.set_w_settings(s(&w("settings")));
    win.set_w_more(s(&w("mu_more")));
    win.set_w_listen(s(&w("mu_listen")));
    win.set_w_filter(s(&w("mu_filter")));
    win.set_w_sort(s(&w("mu_sort")));
    win.set_w_story(s(&w("mu_listening_story")));
    win.set_w_see_all(s(&w("mu_see_all")));
    win.set_w_play(s(&w("mu_play")));
    win.set_w_pause(s(&w("mu_pause")));
    win.set_w_next(s(&w("mu_next")));
    win.set_w_previous(s(&w("mu_previous")));
    win.set_w_shuffle(s(&w("mu_shuffle")));
    win.set_w_close(s(&w("mu_close")));
    win.set_w_use(s(&w("mu_use")));
    win.set_w_turn_off(s(&w("mu_turn_off")));
    win.set_w_pin(s(&w("mu_pin")));
    win.set_w_like(s(&w("mu_like")));
    win.set_w_sleep(s(&w("mu_sleep_timer")));
    win.set_w_lyrics(s(&w("mu_lyrics")));
    win.set_w_up_next(s(&w("mu_up_next")));
    win.set_w_now_playing(s(&w("mu_now_playing")));
    win.set_w_add_playlist(s(&w("mu_add_to_playlist")));
    win.set_w_download_all(s(&w("mu_download")));
    win.set_w_request(s(&w("mu_request")));
    win.set_w_listen_again(s(&w("mu_listen_again")));
    win.set_w_add_to(s(&w("mu_add_to")));
    win.set_w_name(s(&w("mu_name")));
    win.set_w_address(s(&w("mu_address")));
    win.set_w_away(s(&w("mu_away_address")));
    win.set_w_user(s(&w("mu_user")));
    win.set_w_password(s(&w("mu_password")));
    win.set_w_folder(s(&w("mu_folder")));
    win.set_w_save(s(&w("mu_save")));
    win.set_w_done(s(&w("mu_done")));
    win.set_w_plus(s(&w("mu_plus")));
    win.set_w_minus(s(&w("mu_minus")));
    win.set_w_decibels(s(&w("mu_decibels")));
    win.set_l_links_label(s(&w("mu_also_open")));
    win.set_ss_title(s(&w("mu_blocked_for_privacy")));
    win.set_ss_body(s(""));
}

/// Runs `f` on the state when it isn't already in use (a callback never borrows twice).
macro_rules! on {
    ($win:expr, $st:expr, |$w:ident, $u:ident $(, $a:ident: $t:ty)*| $body:block) => {{
        let weak = $win.as_weak();
        let st = $st.clone();
        move |$($a: $t),*| {
            let (Some($w), Ok(mut guard)) = (weak.upgrade(), st.try_borrow_mut()) else {
                return;
            };
            let $u: &mut Ui = &mut guard;
            $body
        }
    }};
}

fn wire(win: &MusicWindow, st: &Rc<RefCell<Ui>>) {
    win.on_tab_chosen(on!(win, st, |w, u, i: i32| {
        // a tab chosen beside an open album (two columns): the album closes, the tab shows
        if w.get_screen() == 10 {
            u.screen_stack.clear();
            u.opened.clear();
            w.set_screen(0);
        }
        u.tab = i.max(0) as usize;
        w.set_main_search(s(""));
        u.query.clear();
        show_tabs(&w, u);
    }));
    win.on_chip_chosen(on!(win, st, |w, u, i: i32| {
        if u.tab == 2 {
            u.lib_chip = i.max(0) as usize;
            let tab = views::LIBRARY_TABS
                .get(u.lib_chip)
                .copied()
                .unwrap_or("playlists");
            u.k.prefs.put("library_tab", Val::Text(tab.into()));
            let _ = u.k.save_state();
        } else {
            u.disc_chip = i.max(0) as usize;
        }
        show_tabs(&w, u);
    }));
    win.on_main_searched(on!(win, st, |w, u, t: SharedString| {
        u.query = t.to_string();
        show_tabs(&w, u);
    }));
    win.on_open_settings(on!(win, st, |w, u| {
        u.nav = Nav::default();
        push_screen(&w, u, 1);
        show_settings(&w, u);
    }));
    win.on_settings_back(on!(win, st, |w, u| {
        if u.nav.back() {
            show_settings(&w, u);
        } else {
            screen_back(&w, u);
        }
    }));
    win.on_settings_searched(on!(win, st, |w, u, t: SharedString| {
        u.nav.query = t.to_string();
        show_settings(&w, u);
    }));
    win.on_settings_tapped(on!(win, st, |w, u, sec: i32, row: i32| {
        settings_tapped(&w, u, sec.max(0) as usize, row.max(0) as usize);
    }));
    win.on_settings_toggled(on!(win, st, |w, u, sec: i32, row: i32, _on: bool| {
        settings_tapped(&w, u, sec.max(0) as usize, row.max(0) as usize);
    }));
    win.on_screen_back(on!(win, st, |w, u| {
        screen_back(&w, u);
    }));
    win.on_offline_off(on!(win, st, |w, u| {
        let _ = pages::set(
            &mut u.k,
            u.phone.as_ref(),
            "downloaded_only",
            &Value::Bool(false),
        );
        show_tabs(&w, u);
    }));
    win.on_empty_tapped(on!(win, st, |w, u| {
        open_add_source(&w, u);
    }));
    win.on_empty_second_tapped(on!(win, st, |w, u| {
        u.phone.ask("audio");
        work::refresh_source(u, "local");
        show_tabs(&w, u);
    }));
    win.on_foot_tapped(on!(win, st, |w, u| {
        u.nav = Nav::default();
        u.nav.open(pages::HOME);
        push_screen(&w, u, 1);
        show_settings(&w, u);
    }));
    win.on_listen_tapped(on!(win, st, |w, u| {
        push_screen(&w, u, 12);
        show_listen(&w, u);
    }));
    win.on_story_tapped(on!(win, st, |w, u| {
        open_story(&w, u);
    }));
    win.on_st_chosen(on!(win, st, |w, u, i: i32| {
        u.story = match i {
            0 => Period::Month,
            1 => Period::Year,
            _ => Period::All,
        };
        show_story(&w, u);
    }));
    win.on_filter_tapped(on!(win, st, |w, u| {
        let chosen = views::chosen_source(&u.k).unwrap_or_default();
        let mut items = vec![(w_all(), chosen.is_empty(), String::new())];
        items.extend(
            u.k.accounts
                .iter()
                .filter(|a| a.enabled)
                .map(|a| (a.name.clone(), a.id == chosen, a.id.clone())),
        );
        open_ticked_menu(&w, u, MenuFor::Filter, items);
    }));
    win.on_sort_tapped(on!(win, st, |w, u| {
        let added = u.k.prefs.text("library_sort") == "added";
        open_ticked_menu(
            &w,
            u,
            MenuFor::Sort,
            vec![
                (w_("mu_a_to_z"), !added, "name".into()),
                (w_("mu_recently_added_sort"), added, "added".into()),
            ],
        );
    }));
    win.on_more_tapped(on!(win, st, |w, u| {
        let off = u.k.offline();
        open_ticked_menu(
            &w,
            u,
            MenuFor::LibraryMore,
            vec![
                (w_("mu_import_playlist"), false, "import".into()),
                (w_("mu_offline_mode"), off, "offline".into()),
                (w_("mu_start_jam"), false, "jam".into()),
            ],
        );
    }));
    win.on_add_tapped(on!(win, st, |w, u| {
        more::new_playlist(&w, u);
    }));
    win.on_tile_tapped(on!(win, st, |w, u, id: SharedString, i: i32| {
        let open = u
            .lists
            .get(id.as_str())
            .and_then(|(t, _)| t.get(i.max(0) as usize).cloned());
        if let Some(o) = open {
            tile_open(&w, u, &o);
        }
    }));
    win.on_tile_held(on!(win, st, |w, u, id: SharedString, i: i32| {
        if id.as_str() == "pinned" {
            if let Some(p) = u.k.pins.get(i.max(0) as usize).cloned() {
                u.k.pins.retain(|x| x.key() != p.key());
                let _ = u.k.save_state();
                show_tabs(&w, u);
            }
        }
    }));
    win.on_see_all(on!(win, st, |w, u, _id: SharedString| {
        u.tab = 3;
        u.disc_chip = 2;
        w.set_tab(3);
        show_tabs(&w, u);
    }));
    win.on_song_tapped(on!(win, st, |w, u, id: SharedString, i: i32| {
        let Some((_, keys)) = u.lists.get(id.as_str()).cloned() else {
            return;
        };
        let Some(key) = keys.get(i.max(0) as usize).cloned() else {
            return;
        };
        if let Some(q) = key.strip_prefix("search:") {
            w.set_main_search(s(q));
            u.query = q.to_string();
            show_tabs(&w, u);
            return;
        }
        if key.starts_with("find:") {
            push_screen(&w, u, 12);
            show_listen(&w, u);
            return;
        }
        if u.tab == 1 && !u.query.trim().is_empty() {
            let q = u.query.clone();
            prefs::add_search(&mut u.k.searches, &q);
            let _ = u.k.save_state();
        }
        let from = if w.get_screen() == 10 {
            u.opened_from.clone()
        } else {
            w_(TAB_KEYS.get(u.tab).copied().unwrap_or("mu_tab_home"))
        };
        let all = if w.get_screen() == 10 {
            u.opened_keys.clone()
        } else {
            keys.clone()
        };
        let start = all.iter().position(|k| *k == key).unwrap_or(0);
        play_keys(&w, u, all, start, &from, false);
    }));
    win.on_song_more(on!(win, st, |w, u, id: SharedString, i: i32| {
        let key = u
            .lists
            .get(id.as_str())
            .and_then(|(_, k)| k.get(i.max(0) as usize).cloned());
        if let Some(key) = key {
            let liked = u.k.track(&key).map(|t| t.liked).unwrap_or(false);
            let downloaded = u.k.downloads.iter().any(|d| d.key == key);
            let items = vec![
                (w_("mu_play_next"), false, "play_next".to_string()),
                (w_("mu_add_queue"), false, "add_queue".into()),
                (
                    w_(if liked { "mu_unlike" } else { "mu_like" }),
                    false,
                    "like".into(),
                ),
                (w_("mu_song_radio"), false, "radio".into()),
                (
                    w_(
                        if downloaded || u.k.pending.iter().any(|(p, _)| *p == key) {
                            "mu_remove_download"
                        } else {
                            "mu_download"
                        },
                    ),
                    downloaded,
                    "download".into(),
                ),
                (w_("mu_go_album"), false, "album".into()),
                (w_("mu_go_artist"), false, "artist".into()),
                (w_("mu_share"), false, "share".into()),
            ];
            let mut items = items;
            let extra = more::song_items(u, &key);
            for (i, x) in extra.into_iter().enumerate() {
                items.insert(3 + i, x);
            }
            open_menu(&w, u, MenuFor::Song(key), items, true);
        }
    }));
    win.on_menu_picked(on!(win, st, |w, u, i: i32| {
        w.set_menu(0);
        let id = u
            .menu_ids
            .get(i.max(0) as usize)
            .cloned()
            .unwrap_or_default();
        let what = std::mem::replace(&mut u.menu, MenuFor::None);
        menu_picked(&w, u, what, &id);
    }));
    win.on_chose(on!(win, st, |w, u, i: i32| {
        let asking = std::mem::replace(&mut u.asking, Asking::None);
        match asking {
            Asking::Setting => {
                if let Some((key, v)) = u.nav.chose(if i < 0 { None } else { Some(i as usize) }) {
                    set_setting(&w, u, &key, &v);
                }
            }
            Asking::Own(what) => more::chose(&w, u, &what, i),
            Asking::Sleep if i >= 0 => {
                let mins = SLEEP_CHOICES.get(i as usize).map(|(m, _)| *m);
                u.player.set_sleep(
                    if (i as usize) >= SLEEP_CHOICES.len() {
                        None
                    } else {
                        mins
                    },
                    now_ms(),
                );
                show_now_playing(&w, u);
            }
            _ => {}
        }
    }));
    win.on_text_done(on!(win, st, |w, u, t: SharedString| {
        let asking = std::mem::replace(&mut u.asking, Asking::None);
        let phone = u.phone.clone();
        match asking {
            Asking::Secret(key) => {
                u.k.set_secret(phone.as_ref(), key, t.trim());
                let _ = u.k.save_state();
                show_settings(&w, u);
            }
            Asking::Text(key) => {
                if prefs::text_rule(key, t.trim()).unwrap_or(true) {
                    u.k.prefs.put(key, Val::Text(t.trim().to_string()));
                    let _ = u.k.save_state();
                }
                show_settings(&w, u);
            }
            Asking::Own(what) => more::typed(&w, u, &what, &t),
            _ => {}
        }
    }));
    win.on_confirm_cancelled(on!(win, st, |_w, u| {
        let asking = std::mem::replace(&mut u.asking, Asking::None);
        if let Asking::Confirm(then) = asking {
            if let Some(what) = then.strip_prefix("sync:") {
                othersync::cancelled(what);
            }
        }
    }));
    win.on_qr_closed(othersync::code_closed);
    win.on_tick_toggled(on!(win, st, |w, u, i: i32| {
        more::tick_toggled(&w, u, i);
    }));
    win.on_ticks_saved(on!(win, st, |w, u| {
        more::ticks_saved(&w, u);
    }));
    win.on_eq_band_set(on!(win, st, |w, u, i: i32, v: f32| {
        more::eq_band_set(&w, u, i, v);
    }));
    win.on_confirmed(on!(win, st, |w, u| {
        let asking = std::mem::replace(&mut u.asking, Asking::None);
        if let Asking::Confirm(then) = asking {
            match then.as_str() {
                "remove_downloads_now" => {
                    for d in std::mem::take(&mut u.k.downloads) {
                        let _ = std::fs::remove_file(&d.file);
                    }
                    u.k.pending.clear();
                    let _ = u.k.save_downloads();
                    show_settings(&w, u);
                }
                id if id.starts_with("remove_source:") => {
                    let sid = id.trim_start_matches("remove_source:").to_string();
                    u.k.accounts.retain(|a| a.id != sid);
                    u.k.libraries.retain(|l| l.source_id != sid);
                    let phone = u.phone.clone();
                    let _ = u.k.save_accounts(phone.as_ref());
                    show_settings(&w, u);
                }
                id if id.starts_with("sync:") => {
                    othersync::confirmed(&w, u, id.strip_prefix("sync:").unwrap_or(""))
                }
                "connect:leave" => connect::leave(&w, u, false),
                "connect:leave_all" => connect::leave(&w, u, true),
                id if id.starts_with("more:") => {
                    more::confirmed(&w, u, id.strip_prefix("more:").unwrap_or(""))
                }
                other => settings_action(&w, u, other),
            }
        }
    }));
    win.on_bin_restored(on!(win, st, |w, u, i: i32| {
        if let Some(b) = u.k.bin.get(i.max(0) as usize).cloned() {
            if b.kind == "music_find" {
                let _ = music_logic::listen::restore(&mut u.k, &b.id);
            } else {
                more::restore(&w, u, &b);
            }
            show_bin(&w, u);
        }
    }));
    win.on_bin_emptied(on!(win, st, |w, u| {
        u.k.bin.clear();
        let _ = u.k.save_state();
        show_bin(&w, u);
    }));
    win.on_bin_use_toggled(on!(win, st, |_w, u, on: bool| {
        u.shared.use_bin = on;
        u.save();
    }));
    win.on_undo(on!(win, st, |w, u| {
        if let Some(items) = u.undo.take() {
            for b in items {
                if b.kind == "music_find" {
                    let _ = music_logic::listen::restore(&mut u.k, &b.id);
                } else {
                    more::restore(&w, u, &b);
                }
            }
        }
        w.set_message(s(""));
        refresh(&w, u);
    }));
    win.on_message_gone(on!(win, st, |w, u| {
        u.undo = None;
        w.set_message(s(""));
    }));
    // the player
    win.on_toggle_play(on!(win, st, |w, u| {
        if u.player.queue.keys.is_empty() {
            return;
        }
        u.player.playing = !u.player.playing;
        started(&w, u);
    }));
    win.on_next(on!(win, st, |w, u| {
        if u.player.queue.next(false) {
            u.player.position_ms = 0;
            started(&w, u);
        }
    }));
    win.on_previous(on!(win, st, |w, u| {
        // past the first 3 seconds, Previous starts the song again; else it goes back a song
        if u.player.position_ms <= 3_000 {
            u.player.queue.previous();
        }
        u.player.position_ms = 0;
        started(&w, u);
    }));
    win.on_open_now_playing(on!(win, st, |w, u| {
        push_screen(&w, u, 11);
        if let Some(t) = u.player.current(&u.k).cloned() {
            work::fetch_lyrics(u, &t);
        }
        show_now_playing(&w, u);
    }));
    win.on_np_close(on!(win, st, |w, u| {
        screen_back(&w, u);
    }));
    win.on_np_seeked(on!(win, st, |w, u, v: f32| {
        if let Some(t) = u.player.current(&u.k) {
            u.player.position_ms = (f64::from(v) * t.duration_ms as f64) as i64;
        }
        started(&w, u);
    }));
    win.on_np_shuffled(on!(win, st, |w, u| {
        let on = !u.player.queue.shuffle;
        u.player.queue.set_shuffle(on, now_ms() as u64);
        show_modes(&w, u);
        show_now_playing(&w, u);
    }));
    win.on_np_repeated(on!(win, st, |w, u| {
        u.player.cycle_repeat();
        show_modes(&w, u);
        show_now_playing(&w, u);
    }));
    win.on_np_sleep_tapped(on!(win, st, |w, u| {
        sleep_choices(&w, u);
    }));
    win.on_np_like(on!(win, st, |w, u| {
        if let Some(t) = u.player.current(&u.k).cloned() {
            work::like(u, t);
        }
        show_now_playing(&w, u);
    }));
    win.on_np_artist_tapped(on!(win, st, |w, u| {
        if let Some(t) = u.player.current(&u.k).cloned() {
            open_thing(&w, u, &format!("artist:{}|{}", t.source_id, t.artist_id));
        }
    }));
    win.on_np_more(on!(win, st, |w, u| {
        let items = vec![
            (w_("mu_sleep_timer"), false, "sleep".to_string()),
            (w_("mu_sound_eq"), false, "sound".into()),
            (w_("mu_song_radio"), false, "radio".into()),
            (w_("mu_go_album"), false, "album".into()),
            (w_("mu_play_on"), false, "play_on".into()),
            (w_("mu_start_jam"), false, "jam".into()),
            (w_("mu_car_mode"), false, "car".into()),
        ];
        open_menu(&w, u, MenuFor::NowPlaying, items, true);
    }));
    win.on_np_queue_tapped(on!(win, st, |w, u, i: i32| {
        let up = u.player.queue.up_next();
        if let Some((at, _)) = up.get(i.max(0) as usize) {
            u.player.queue.jump(*at);
            u.player.position_ms = 0;
            started(&w, u);
        }
    }));
    win.on_np_queue_remove(on!(win, st, |w, u, i: i32| {
        let up = u.player.queue.up_next();
        if let Some((at, _)) = up.get(i.max(0) as usize) {
            u.player.queue.remove(*at);
            started(&w, u);
        }
    }));
    win.on_np_lyric_tapped(on!(win, st, |w, u, i: i32| {
        if let Some(ms) = u.lyrics.get(i.max(0) as usize).and_then(|l| l.start_ms) {
            u.player.position_ms = ms;
            show_now_playing(&w, u);
        }
    }));
    win.on_np_output_tapped(on!(win, st, |w, u| {
        more::open_play_on(&w, u);
    }));
    // an opened album, artist, playlist
    win.on_o_play(on!(win, st, |w, u| {
        let (keys, from) = (u.opened_keys.clone(), u.opened_from.clone());
        play_keys(&w, u, keys, 0, &from, false);
    }));
    win.on_o_shuffle(on!(win, st, |w, u| {
        let (keys, from) = (u.opened_keys.clone(), u.opened_from.clone());
        play_keys(&w, u, keys, 0, &from, true);
    }));
    win.on_o_pin(on!(win, st, |w, u| {
        if let Some(p) = u.opened_pin.clone() {
            if !prefs::toggle_pin(&mut u.k.pins, p) {
                say(&w, u, &w_("mu_pins_full"), false);
            }
            let _ = u.k.save_state();
            show_opened(&w, u);
        }
    }));
    win.on_o_download(on!(win, st, |w, u| {
        more::download_opened(&w, u);
    }));
    win.on_o_more(on!(win, st, |w, u| {
        let items = more::opened_items(u);
        open_menu(&w, u, MenuFor::Opened, items, true);
    }));
    // Listen
    win.on_l_tapped(on!(win, st, |w, u| {
        listen::tap(&w, u);
    }));
    win.on_l_play(on!(win, st, |w, u| {
        listen::play(&w, u);
    }));
    win.on_l_request(on!(win, st, |w, u| {
        listen::request(&w, u);
    }));
    win.on_l_again(on!(win, st, |w, u| {
        listen::stop(&w, u);
        listen::start(&w, u);
    }));
    win.on_l_link(on!(win, st, |w, u, i: i32| {
        listen::link(&w, u, i.max(0) as usize);
    }));
    win.on_l_find_tapped(on!(win, st, |w, u, i: i32| {
        listen::show_find(&w, u, i.max(0) as usize);
    }));
    win.on_l_more(on!(win, st, |w, u| {
        open_menu(
            &w,
            u,
            MenuFor::Listen,
            vec![
                (w_("mu_listen_settings"), false, "settings".to_string()),
                (w_("mu_clear_finds"), true, "clear".into()),
            ],
            true,
        );
    }));
    win.on_l_find_held(on!(win, st, |w, u, i: i32| {
        if let Some(f) = u.k.finds.get(i.max(0) as usize).cloned() {
            let _ = music_logic::listen::remove(&mut u.k, &[f.key()], now_ms());
            u.undo = u.k.bin.first().cloned().map(|b| vec![b]);
            say(&w, u, &w_("mu_moved_to_bin"), true);
            show_listen(&w, u);
        }
    }));
    // add a source
    win.on_as_save(on!(win, st, |w, u| {
        let kind = kinds_offered()
            .get(w.get_as_kind().max(0) as usize)
            .copied()
            .unwrap_or("jellyfin");
        if kind == "local" {
            u.phone.ask("audio");
            work::refresh_source(u, "local");
            screen_back(&w, u);
            return;
        }
        let was = u.editing_source.clone();
        let mut a = Account {
            id: was
                .as_ref()
                .map(|e| e.id.clone())
                .unwrap_or_else(|| music_logic::phone::uuid(u.phone.as_ref())),
            kind: kind.into(),
            name: {
                let n = w.get_as_name().trim().to_string();
                if n.is_empty() {
                    Account::kind_name(kind).to_string()
                } else {
                    n
                }
            },
            url: music_logic::net::typed_address(kind, &w.get_as_url()),
            away_url: if kind_has_away(kind) {
                music_logic::net::typed_address(kind, &w.get_as_away())
            } else {
                String::new()
            },
            user: w.get_as_user().trim().to_string(),
            password: w.get_as_password().to_string(),
            path: w.get_as_path().trim().to_string(),
            enabled: true,
            ..Account::default()
        };
        // either address alone is enough (the away one only, when away from home)
        if a.url.is_empty() && a.away_url.is_empty() {
            w.set_as_problem(s(&w_(if kind_has_away(kind) {
                "mu_as_need_address"
            } else {
                "mu_as_need_one_address"
            })));
            return;
        }
        w.set_as_problem(s(""));
        if let Some(e) = &was {
            // a change keeps what wasn't typed again: the sign-in (unless the password or username changed, or
            // neither address is one it had), on or off, and the server's own name
            a.enabled = e.enabled;
            a.server_name = e.server_name.clone();
            if a.password.is_empty() {
                a.password = e.password.clone();
                let old = e.bases();
                if a.user == e.user && a.bases().iter().any(|b| old.contains(b)) {
                    a.token = e.token.clone();
                    a.user_id = e.user_id.clone();
                }
            }
        }
        w.set_as_busy(true);
        work::add_source(u, a);
    }));
    // first open
    win.on_fo_start(on!(win, st, |w, u| {
        u.k.opened = true;
        let _ = u.k.save_state();
        w.set_screen(0);
        show_tabs(&w, u);
    }));
    win.on_fo_backup(on!(win, st, |w, u| {
        u.k.opened = true;
        let _ = u.k.save_state();
        w.set_screen(0);
        show_tabs(&w, u);
        glue::action(&w, u, "move_from_file");
    }));
    win.on_pw_done(on!(win, st, |w, u, t: SharedString| {
        glue::password(&w, u, Some(t.to_string()));
    }));
    win.on_pw_cancelled(on!(win, st, |w, u| {
        glue::password(&w, u, None);
    }));
    // Help's More help on the web (the app's page on plentysoftware.org), and Send feedback's Email it and Report on
    // GitHub
    win.on_help_web(on!(win, st, |_w, u| {
        u.phone.open_link(&plenty_ui::help::web_page(&pages::app()));
    }));
    win.on_help_feedback(on!(win, st, |w, u| {
        open_feedback(&w, u);
    }));
    win.on_feedback_send(on!(
        win,
        st,
        |w, u, email: bool, message: SharedString, details: bool| {
            let form = plenty_ui::feedback::Form::new(&pages::app(), &u.phone.feedback_details());
            let link = if email {
                form.email(message.as_str(), details)
            } else {
                form.github(message.as_str(), details)
            };
            match link {
                Some(l) => u.phone.open_link(&l),
                None => say(
                    &w,
                    u,
                    plenty_ui::words::word("plenty_core_feedback_empty"),
                    false,
                ),
            }
        }
    ));
    win.on_fo_join(on!(win, st, |w, u| {
        // Join Plenty Connect: Plenty Core's one join flow, over first open (Back closes it, back here)
        connect::open_join(&w, u);
    }));
    win.on_join_back(on!(win, st, |w, u| {
        connect::join_back(&w, u);
    }));
    win.on_join_pressed(on!(win, st, |w, u| {
        connect::join_pressed(&w, u);
    }));
    win.on_fo_link_pressed(on!(win, st, |_w, u| {
        u.phone.open_link(plenty_ui::actions::PRIVACY);
    }));
    win.on_tick(on!(win, st, |w, u| {
        work::tick(&w, u);
        more::tick(&w, u);
    }));
    win.on_pg_back(on!(win, st, |w, u| {
        more::page_back(&w, u);
    }));
    win.on_pg_more(on!(win, st, |w, u| {
        more::page_more(&w, u);
    }));
    win.on_pg_tapped(on!(win, st, |w, u, sec: i32, row: i32| {
        more::page_tapped(&w, u, sec.max(0) as usize, row.max(0) as usize);
    }));
    win.on_pg_toggled(on!(win, st, |w, u, sec: i32, row: i32, _on: bool| {
        more::page_tapped(&w, u, sec.max(0) as usize, row.max(0) as usize);
    }));
    win.on_pg_button(on!(win, st, |w, u, i: i32| {
        more::page_button(&w, u, i.max(0) as usize);
    }));
    win.on_car_exit_pressed(on!(win, st, |w, u| {
        screen_back(&w, u);
    }));
    win.on_car_tile(on!(win, st, |w, u, i: i32| {
        more::car_tile(&w, u, i.max(0) as usize);
    }));
    wire_colour(win, {
        let weak = win.as_weak();
        let st = st.clone();
        move |key, colour| {
            if let (Some(w), Ok(mut u)) = (weak.upgrade(), st.try_borrow_mut()) {
                set_setting(&w, &mut u, key, &Value::Int(i64::from(colour)));
            }
        }
    });
}

fn w_(key: &str) -> String {
    w(key)
}

fn w_all() -> String {
    w("mu_all_sources")
}

fn tile_open(win: &MusicWindow, st: &mut Ui, open: &str) {
    if let Some(id) = open.strip_prefix("mix:") {
        let keys = views::mix_keys(&st.k, id, now_ms());
        let from = fill(
            "mu_from_mix",
            &[&w(match id {
                "liked" => "mu_liked_mix",
                "fresh" => "mu_fresh",
                "rediscover" => "mu_rediscover",
                _ => "mu_everything",
            })],
        );
        play_keys(win, st, keys, 0, &from, true);
    } else if open == "listen" {
        push_screen(win, st, 12);
        show_listen(win, st);
    } else if open == "story" {
        open_story(win, st);
    } else if let Some(key) = open.strip_prefix("radio:") {
        if let Some(t) = st.k.track(key).cloned() {
            work::song_radio(st, t);
        }
    } else if let Some(g) = open.strip_prefix("genre:") {
        let o = views::open(&st.k, &format!("genre:{g}"), None, None);
        play_keys(win, st, o.keys, 0, g, true);
    } else {
        open_thing(win, st, open);
    }
}

fn open_story(win: &MusicWindow, st: &mut Ui) {
    let chips = vec![
        w("mu_story_month"),
        w("mu_story_year"),
        w("mu_story_all_time"),
    ];
    win.set_st_chips(strings(&chips));
    win.set_st_chip(1);
    st.story = Period::Year;
    push_screen(win, st, 13);
    show_story(win, st);
}

fn show_story(win: &MusicWindow, st: &mut Ui) {
    let s_ = views::story(&st.k, st.phone.as_ref(), st.story);
    win.set_st_hours(s(&fill(
        "mu_hours",
        &[&format!("{}", s_.hours.round() as i64)],
    )));
    win.set_st_line(s(&format!(
        "{} · {}",
        count("mu_plays_n", s_.plays as i64),
        count("mu_songs_n", s_.songs as i64)
    )));
    win.set_st_artist(s(&if s_.top_artist.is_empty() {
        String::new()
    } else {
        fill("mu_story_top_artist", &[&s_.top_artist])
    }));
    win.set_st_busiest(s(&if s_.plays == 0 {
        String::new()
    } else {
        fill("mu_story_busiest", &[&hour_words(s_.busiest_hour)])
    }));
    let rows: Vec<VRow> = s_
        .top
        .iter()
        .map(|(p, n)| VRow {
            key: p.key.clone(),
            title: p.title.clone(),
            line: format!("{} · {}", p.artist, count("mu_plays_n", *n as i64)),
            ..VRow::default()
        })
        .collect();
    let made: Vec<MRow> = rows.iter().map(|r| song(st, r)).collect();
    win.set_st_top(model(made));
    win.set_st_note(s(&w("mu_story_note")));
}

fn hour_words(h: usize) -> String {
    match h {
        0 => w("mu_midnight"),
        12 => w("mu_midday"),
        h if h < 12 => fill("mu_hour_am", &[&h.to_string()]),
        h => fill("mu_hour_pm", &[&(h - 12).to_string()]),
    }
}

fn sleep_choices(win: &MusicWindow, st: &mut Ui) {
    st.asking = Asking::Sleep;
    let mut options: Vec<String> = SLEEP_CHOICES.iter().map(|(_, k)| w(k)).collect();
    if st.player.sleep.is_some() {
        options.push(w("mu_sleep_off"));
    }
    win.set_choice_title(s(&w("mu_sleep_timer")));
    win.set_choice_options(strings(&options));
    win.set_choice_index(1);
    win.set_dialog(1);
}

fn menu_picked(win: &MusicWindow, st: &mut Ui, what: MenuFor, id: &str) {
    match what {
        MenuFor::Filter => {
            st.k.prefs.put("home_source", Val::Text(id.to_string()));
            let _ = st.k.save_state();
            show_tabs(win, st);
        }
        MenuFor::Sort => {
            st.k.prefs.put("library_sort", Val::Text(id.to_string()));
            let _ = st.k.save_state();
            show_tabs(win, st);
        }
        MenuFor::LibraryMore => match id {
            "offline" => {
                let on = !st.k.offline();
                let _ = pages::set(
                    &mut st.k,
                    st.phone.as_ref(),
                    "downloaded_only",
                    &Value::Bool(on),
                );
                show_tabs(win, st);
            }
            "jam" => more::open_jam(win, st),
            _ => more::pick_import(st),
        },
        MenuFor::Song(key) if more::song_picked(win, st, &key, id) => {}
        MenuFor::Song(key) => match id {
            "play_next" => {
                st.player.queue.play_next(vec![key]);
                started(win, st);
            }
            "add_queue" => {
                st.player.queue.add(vec![key]);
                started(win, st);
            }
            "like" => {
                if let Some(t) = st.k.track(&key).cloned() {
                    work::like(st, t);
                }
            }
            "radio" => {
                if let Some(t) = st.k.track(&key).cloned() {
                    work::song_radio(st, t);
                }
            }
            "album" => {
                if let Some(t) = st.k.track(&key).cloned() {
                    open_thing(win, st, &format!("album:{}|{}", t.source_id, t.album_id));
                }
            }
            "artist" => {
                if let Some(t) = st.k.track(&key).cloned() {
                    open_thing(win, st, &format!("artist:{}|{}", t.source_id, t.artist_id));
                }
            }
            "share" => {
                if let Some(t) = st.k.track(&key).cloned() {
                    let a = st.k.account(&t.source_id);
                    let link = music::carry::server_link(a, "song", &t.id)
                        .or_else(|| music::carry::server_link(a, "album", &t.album_id));
                    let on: Vec<String> = st.k.prefs.set("link_services").into_iter().collect();
                    let text = music::carry::share_message(
                        &t.title,
                        &t.artist,
                        link.map(|l| (a.map(|a| a.name.clone()).unwrap_or_default(), l)),
                        music::carry::service_link(&on, &format!("{} {}", t.title, t.artist)),
                    );
                    st.phone.share_text(&t.title, &text);
                }
            }
            _ => {}
        },
        MenuFor::Opened => match id {
            "play_next" => {
                let keys = st.opened_keys.clone();
                st.player.queue.play_next(keys);
                started(win, st);
            }
            "add_queue" => {
                let keys = st.opened_keys.clone();
                st.player.queue.add(keys);
                started(win, st);
            }
            other => more::opened_picked(win, st, other),
        },
        MenuFor::Page => more::page_menu(win, st, id),
        MenuFor::NowPlaying => match id {
            "play_on" => more::open_play_on(win, st),
            "jam" => more::open_jam(win, st),
            "car" => more::open_car(win, st),
            "sleep" => sleep_choices(win, st),
            "sound" => {
                st.nav = Nav::default();
                st.nav.open(pages::SOUND);
                push_screen(win, st, 1);
                show_settings(win, st);
            }
            "radio" => {
                if let Some(t) = st.player.current(&st.k).cloned() {
                    work::song_radio(st, t);
                }
            }
            "album" => {
                if let Some(t) = st.player.current(&st.k).cloned() {
                    open_thing(win, st, &format!("album:{}|{}", t.source_id, t.album_id));
                }
            }
            _ => {}
        },
        MenuFor::Listen => match id {
            "settings" => {
                st.nav = Nav::default();
                st.nav.open(pages::LISTEN);
                push_screen(win, st, 1);
                show_settings(win, st);
            }
            _ => ask_clear_finds(win, st),
        },
        MenuFor::Source(sid) => {
            let i = st.k.accounts.iter().position(|a| a.id == sid);
            match (id, i) {
                ("change", Some(i)) => {
                    if let Some(a) = st.k.accounts.get(i).cloned() {
                        open_change_source(win, st, a);
                    }
                    return;
                }
                ("refresh", _) => work::refresh_source(st, &sid),
                ("toggle", Some(i)) => {
                    if let Some(a) = st.k.accounts.get_mut(i) {
                        a.enabled = !a.enabled;
                    }
                    let phone = st.phone.clone();
                    let _ = st.k.save_accounts(phone.as_ref());
                }
                ("up", Some(i)) | ("down", Some(i)) => {
                    prefs::move_in(&mut st.k.accounts, i, id == "up");
                    let phone = st.phone.clone();
                    let _ = st.k.save_accounts(phone.as_ref());
                }
                ("remove", Some(i)) => {
                    let name =
                        st.k.accounts
                            .get(i)
                            .map(|a| a.name.clone())
                            .unwrap_or_default();
                    confirm(
                        win,
                        st,
                        &fill("mu_remove_source_q", &[&name]),
                        &w("mu_remove_source_body"),
                        &w("mu_remove"),
                        true,
                        &format!("remove_source:{sid}"),
                    );
                    return;
                }
                _ => {}
            }
            show_settings(win, st);
        }
        MenuFor::None => {}
    }
}

/// Android Auto's lists and the media session's buttons (the shell's `media` hook).
pub fn media_items(k: &Kept, phone: &dyn Phone, id: &str) -> Vec<Item> {
    music_logic::player::auto_children(k, phone, id)
}

// ---------------------------------------------------------------- the privacy round

/// The privacy round's pieces Music turns on (Plenty Core 0.33.0's `privacy_round`): offline mode, a proxy or Tor and
/// What this app sent (Music goes online for your music servers, lyrics, Listen and Plenty Connect); it shares no
/// files, so no Share privately or plain file names.
fn privacy_pieces() -> plenty_ui::privacy::Pieces {
    plenty_shell::privacy_round::online_pieces(false)
}

/// The privacy round started: where What this app sent's list is kept (the app's files folder), and Music's pieces.
pub(crate) fn sent_dir(dir: Option<std::path::PathBuf>) {
    plenty_shell::privacy_round::start(dir, privacy_pieces());
}

/// Offline mode and the proxy from the settings, and What this app sent's recorder: at the start, when they change,
/// and before a background job. A proxy that can't be used is refused and said.
pub(crate) fn apply_outside(shared: &plenty_ui::shared::Shared) -> Option<String> {
    plenty_shell::privacy_round::apply(shared)
}

/// What Settings › Privacy and security and About show: Music's pieces, Is this app genuine? and What this app sent.
fn privacy_now(genuine: Option<bool>) -> plenty_ui::privacy::Privacy {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0);
    let offset = jiff::Timestamp::from_millisecond(now)
        .ok()
        .and_then(|t| {
            zone_name()
                .and_then(|z| jiff::tz::TimeZone::get(&z).ok())
                .map(|tz| t.to_zoned(tz))
        })
        .map(|z| i64::from(z.offset().seconds()) * 1000)
        .unwrap_or(0);
    plenty_shell::privacy_round::privacy(privacy_pieces(), genuine, now, offset)
}

#[allow(non_snake_case)]
fn zone_name() -> Option<String> {
    None
}
