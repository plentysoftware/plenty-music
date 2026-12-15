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
        format!("plenty-music-{}", plenty_shell::phone::install(self.0))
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
        other => {
            let ev = other.clone();
            let _ = slint::invoke_from_event_loop(move || crate::work::media_event(&ev));
            None
        }
    }
}

fn background_hook(_job: &str, _p: &ShellPhone) -> bool {
    true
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
        let _ = slint::ComponentHandle::run(&w);
    }
}

plenty_shell::app_hooks! {
    background: background_hook,
    door: door_hook,
    notification: notification_hook,
    media: media_hook,
}
