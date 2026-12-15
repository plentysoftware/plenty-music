//! On Android: the app's start, the shell's hooks (the media session's buttons and Android Auto's browsing, Bluetooth
//! devices, background jobs) and the phone's side of [`music_logic::phone::Phone`] and [`crate::AppPhone`], all through
//! Plenty Core's shell.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use music_logic::keep::Kept;
use music_logic::phone::Phone;
use plenty_shell::media::{Event, NowPlaying};
use plenty_shell::phone::Phone as ShellPhone;
use plenty_sync::calendar_bridge::Zone as _;
use plenty_sync::http::Http;
use plenty_sync::phone::keep::Sealer;

use crate::MusicWindow;

/// The network, made once.
static HTTP: OnceLock<Arc<dyn Http>> = OnceLock::new();

fn http() -> Arc<dyn Http> {
    HTTP.get_or_init(|| Arc::new(plenty_sync::http::UreqHttp::new()))
        .clone()
}

/// Random bytes from the system.
fn random(b: &mut [u8]) {
    use std::io::Read;
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(b);
    }
}

/// The shell's phone, as Music's screens and hooks ask of it.
struct Android<'a>(&'a ShellPhone);

impl Phone for Android<'_> {
    fn now(&self) -> i64 {
        crate::now_ms()
    }
    fn zone(&self) -> String {
        plenty_shell::zone::PhoneZone::new(self.0).id()
    }
    fn seed(&self) -> Vec<u8> {
        let mut b = [0u8; 16];
        random(&mut b);
        b.to_vec()
    }
    fn app_dir(&self) -> Option<PathBuf> {
        self.0.files().and_then(|f| f.parent().map(PathBuf::from))
    }
    fn open_sealed(&self, alias: &str, sealed: &[u8]) -> Option<Vec<u8>> {
        plenty_shell::secret::KeystoreSealer::named(self.0, alias)
            .ok()?
            .open(sealed)
    }
    fn seal(&self, alias: &str, plain: &[u8]) -> Option<Vec<u8>> {
        plenty_shell::secret::KeystoreSealer::named(self.0, alias)
            .ok()?
            .seal(plain)
            .ok()
    }
    fn device_id(&self) -> String {
        // 0.20.4's Jellyfin device id, `plenty-music-<ANDROID_ID>`: Android gives the same ID to an app with the same
        // signing key, so the server sees the same device after the update
        format!(
            "plenty-music-{}",
            plenty_shell::phone::android_id(self.0).unwrap_or_else(|| "phone".into())
        )
    }
    fn on_mobile_data(&self) -> bool {
        plenty_shell::net::local_address(self.0).is_none()
    }
    fn run_job(&self, job: &str, network: bool) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(0),
            network,
        );
    }
    fn model(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn output(&self) -> String {
        plenty_shell::media::output(self.0)
    }
    fn log(&self, line: &str) {
        self.0.log(line);
    }
}

impl crate::AppPhone for Android<'static> {
    fn http(&self) -> Arc<dyn Http> {
        http()
    }
    fn open_link(&self, url: &str) {
        let _ = plenty_shell::files::open_link(self.0, url);
    }
    fn open_system(&self, page: &str) {
        let _ = plenty_shell::files::open_system(self.0, page);
    }
    fn secure_screen(&self, on: bool) {
        let _ = plenty_shell::files::secure_screen(self.0, on);
    }
    fn copy(&self, text: &str) {
        let _ = plenty_shell::files::copy_text(self.0, "Plenty Music", text);
    }
    fn share_text(&self, title: &str, words: &str) {
        let _ = plenty_shell::files::share_text(self.0, title, words);
    }
    fn ask(&self, permission: &str) {
        let p = match permission {
            "notifications" => plenty_shell::permission::NOTIFICATIONS,
            "camera" => plenty_shell::permission::CAMERA,
            "microphone" => "android.permission.RECORD_AUDIO",
            "audio" if plenty_shell::phone::sdk(self.0) >= 33 => {
                "android.permission.READ_MEDIA_AUDIO"
            }
            "audio" => "android.permission.READ_EXTERNAL_STORAGE",
            "nearby" if plenty_shell::phone::sdk(self.0) >= 31 => {
                "android.permission.BLUETOOTH_CONNECT"
            }
            _ => return,
        };
        let _ = plenty_shell::permission::ask(self.0, &[p]);
    }
    fn media(&self, now: &NowPlaying, cover: Option<&[u8]>) {
        if let Err(e) = plenty_shell::media::update(self.0, now, cover) {
            self.0.log(&format!("media session: {} words", e.len()));
        }
    }
    fn media_stop(&self) {
        plenty_shell::media::stop(self.0);
    }
    fn phone_songs(&self) -> Vec<plenty_shell::media::PhoneSong> {
        plenty_shell::media::phone_songs(self.0)
    }
    fn android(&self) -> String {
        format!("API {}", plenty_shell::phone::sdk(self.0))
    }
    fn add_widget(&self, which: &str) -> bool {
        let receiver = if which == "add_listen_widget" {
            music_logic::widgets::LISTEN
        } else {
            music_logic::widgets::NOW_PLAYING
        };
        plenty_shell::widget::can_pin(self.0) && plenty_shell::widget::request_pin(self.0, receiver)
    }
    fn schedule_smart(&self, on: bool) {
        schedule_smart(self.0, on);
    }
    fn wifi_address(&self) -> Option<std::net::IpAddr> {
        plenty_shell::net::local_address(self.0)
    }
    fn widgets_changed(&self) {
        let _ = plenty_shell::widget::refresh_all(self.0);
    }
    fn country(&self) -> String {
        plenty_shell::phone::country(self.0).unwrap_or_else(|| "AU".into())
    }
    fn save_file(
        &self,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        let p = self.0;
        let pick = plenty_shell::files::Pick::Create(mime.into(), name.into());
        let _ = plenty_shell::files::pick(p, &pick, move |got| {
            then(
                got.is_some_and(|address| plenty_shell::files::write(p, &address, &bytes).is_ok()),
            );
        });
    }
    fn pick_file(&self, mime: &str, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        let p = self.0;
        let _ = plenty_shell::files::pick(
            p,
            &plenty_shell::files::Pick::Open(mime.into()),
            move |got| {
                then(got.and_then(|address| {
                    plenty_shell::files::read(p, &address)
                        .ok()
                        .filter(|b| b.len() <= music::playlists::MAX_BYTES)
                }));
            },
        );
    }
}

/// What the media hook reads Android Auto's lists from (loaded again after 30 seconds: the app may have changed it).
static AUTO: Mutex<Option<(i64, Kept)>> = Mutex::new(None);

fn kept_for_auto(p: &Android<'_>) -> Option<Kept> {
    let mut g = AUTO.lock().unwrap_or_else(|e| e.into_inner());
    let now = crate::now_ms();
    let fresh = matches!(g.as_ref(), Some((at, _)) if now - at < 30_000);
    if !fresh {
        let dir = p.app_dir()?;
        *g = Some((now, Kept::load(&dir, p)));
    }
    g.as_ref().map(|(_, k)| k.clone())
}

/// The media session's buttons, Android Auto's browsing and voice, focus, unplugging and Bluetooth devices.
fn media_hook(event: &Event, p: &ShellPhone) -> Option<String> {
    let phone = Android(p);
    match event {
        Event::Browse(id) => {
            let k = kept_for_auto(&phone)?;
            Some(plenty_shell::media::items_json(&crate::media_items(
                &k, &phone, id,
            )))
        }
        Event::Find(q) => {
            let k = kept_for_auto(&phone)?;
            let r = music::library::search(&k.merged(None), q);
            let items: Vec<plenty_shell::media::Item> = r
                .tracks
                .iter()
                .take(20)
                .map(|t| plenty_shell::media::Item {
                    id: format!("song:{}", t.key()),
                    title: t.title.clone(),
                    sub: t.artist.clone(),
                    playable: true,
                    ..Default::default()
                })
                .collect();
            Some(plenty_shell::media::items_json(&items))
        }
        Event::WakeChoices => {
            let k = Kept::load(&phone.app_dir()?, &phone);
            Some(crate::more::wake_choices(&k))
        }
        Event::WakePause => {
            let _ = slint::invoke_from_event_loop(|| crate::work::back(crate::more::wake_pause));
            Some("ok".into())
        }
        Event::Wake { what, .. } => {
            if what == "stop" || what == "pause" {
                let _ =
                    slint::invoke_from_event_loop(|| crate::work::back(crate::more::wake_pause));
                return Some("ok".into());
            }
            let k = Kept::load(&phone.app_dir()?, &phone);
            let keys = crate::more::wake_keys(&k, &phone, &http(), what);
            if keys.is_empty() {
                return None;
            }
            // kept as the queue too, so opening Music shows it
            let mut player = music_logic::player::Player::restore(&k);
            player.play(
                keys.clone(),
                0,
                &music_logic::w("mu_wake_music"),
                true,
                crate::now_ms() as u64,
            );
            let _ = k.save_queue(&player.save());
            let _ = slint::invoke_from_event_loop(move || {
                crate::work::back(move |w, u| crate::more::wake_play(w, u, keys))
            });
            Some("ok".into())
        }
        other => {
            let ev = other.clone();
            let _ = slint::invoke_from_event_loop(move || crate::work::media_event(&ev));
            None
        }
    }
}

/// Background jobs: downloads waiting, and smart downloads worked out again (every 6 hours while it's on).
fn background_hook(job: &str, p: &ShellPhone) -> bool {
    let phone = Android(p);
    let Some(dir) = phone.app_dir() else {
        return true;
    };
    let mut k = Kept::load(&dir, &phone);
    let check: fn(&str) -> bool = music_logic::net::allowed;
    let h = http();
    let n = music_logic::sources::Net {
        http: &h,
        check: &check,
    };
    if job.starts_with(music_logic::downloads::SMART_JOB) {
        let songs: Vec<music::model::Track> = music_logic::downloads::smart_playlists(&k)
            .iter()
            .filter_map(|pl| music_logic::sources::playlist_tracks(&k, &phone, &n, pl).ok())
            .flatten()
            .collect();
        music_logic::downloads::plan_smart(&mut k, songs, crate::now_ms());
    }
    if job.starts_with(music_logic::downloads::JOB)
        || job.starts_with(music_logic::downloads::SMART_JOB)
    {
        let folder = crate::more::download_folder(&k);
        while let Some((t, manual)) = music_logic::downloads::next(&mut k) {
            match music_logic::downloads::fetch(&k, &phone, &n, &t, &folder, None, manual) {
                Ok(e) => music_logic::downloads::done(&mut k, e),
                Err(music_logic::downloads::Stopped::Skip(_)) => {
                    music_logic::downloads::skip(&mut k, &t.key())
                }
                Err(music_logic::downloads::Stopped::Wait(_)) => break,
            }
        }
    }
    true
}

/// Smart downloads come round every 6 hours while they're on.
pub fn schedule_smart(p: &ShellPhone, on: bool) {
    let job = format!("{}_every", music_logic::downloads::SMART_JOB);
    if on {
        let _ = plenty_shell::background::schedule(
            p,
            &job,
            plenty_shell::background::When::Every(360),
            true,
        );
    } else {
        let _ = plenty_shell::background::cancel(p, &job);
    }
}

/// The widgets: Now playing (a tap on its buttons goes to the player) and Listen.
fn widget_hook(
    widget: i32,
    tap: Option<&str>,
    p: &ShellPhone,
) -> Option<plenty_shell::widget::WidgetView> {
    let phone = Android(p);
    let mut k = Kept::load(&phone.app_dir()?, &phone);
    let provider = plenty_shell::widget::provider_of(p, widget).unwrap_or_default();
    if provider.ends_with("ListenWidget") {
        return Some(music_logic::widgets::listen(&mut k, &phone));
    }
    if let Some(t) = tap {
        let ev = match t {
            "play" => Some(Event::Play),
            "next" => Some(Event::Next),
            "previous" => Some(Event::Previous),
            _ => None,
        };
        if let Some(ev) = ev {
            let _ = slint::invoke_from_event_loop(move || crate::work::media_event(&ev));
        }
    }
    let playing = crate::PLAYING.load(std::sync::atomic::Ordering::Relaxed);
    Some(music_logic::widgets::now_playing(&k, playing))
}

/// Where the app was asked to open (the widgets, the tile, Android's app-settings button), or None.
fn opened_place(phone: &ShellPhone) -> Option<String> {
    plenty_shell::widget::opened_at(phone, &[]).or_else(|| {
        (plenty_shell::widget::opened_action(phone).as_deref()
            == Some(plenty_shell::widget::SETTINGS_ACTION))
        .then(|| "settings".to_string())
    })
}

/// A playlist shared in as text, or an M3U or XSPF file opened with Music.
fn opened_file(phone: &ShellPhone) -> Option<(Vec<u8>, Option<String>)> {
    if let Some(f) = plenty_shell::inbound::handed(phone).into_iter().next() {
        let bytes =
            plenty_shell::inbound::read_handed(phone, &f, music::playlists::MAX_BYTES as u64)
                .ok()?;
        return Some((bytes, Some(f.name)));
    }
    plenty_shell::widget::opened_text(phone).map(|t| (t.into_bytes(), None))
}

/// Hands where the app was opened to the screens (once the window runs).
fn hand_opened(phone: &'static ShellPhone) {
    if let Some(place) = opened_place(phone) {
        let _ = slint::invoke_from_event_loop(move || {
            crate::work::back(move |w, u| crate::more::open_at(w, u, &place))
        });
    }
    if let Some((bytes, name)) = opened_file(phone) {
        let _ = slint::invoke_from_event_loop(move || {
            crate::work::back(move |w, u| crate::more::import_bytes(w, u, &bytes, name.as_deref()))
        });
    }
}

fn notification_hook(_action: &str, _note: i32, _p: &ShellPhone) {}

fn door_hook(_p: &ShellPhone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    None
}

// The name android-activity's NativeActivity looks for (reviewed: it only starts the app).
#[allow(unsafe_code)]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let app2 = app.clone();
    if slint::android::init(app).is_err() {
        return;
    }
    let Ok(phone) = ShellPhone::kept(&app2) else {
        return;
    };
    let _ = plenty_shell::notify::channel(phone, "music_downloads", "Downloads", false);
    if let Ok(w) = MusicWindow::new() {
        crate::run(&w, Rc::new(Android(phone)));
        hand_opened(phone);
        let _ = slint::ComponentHandle::run(&w);
    }
}

plenty_shell::app_hooks! {
    background: background_hook,
    door: door_hook,
    notification: notification_hook,
    widget: widget_hook,
    media: media_hook,
}
