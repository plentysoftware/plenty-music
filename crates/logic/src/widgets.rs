//! The widgets and the Listen tile (handover §5.10), drawn by plenty-shell from Music's layouts with what these say.
//! Their classes keep 0.20.4's names, so widgets already on a home screen and the tile already in Quick Settings stay.
//!
//! - **Now playing** (`NowPlayingWidget`, layout `widget_now_playing`): the song, its artist, Previous, Play or Pause,
//!   Next, in the app's colours and Widget style. Tapping the song opens Now playing.
//! - **Listen** (`ListenWidget`, layout `widget_listen`): one button that opens Listen and starts listening, carrying
//!   the widget's key (0.20.4's `listen_widget_key`), so only Music's own widget starts the microphone.
//! - **The tile** (`ListenTile`): "Listen", opening Listen and starting it.

use plenty_shell::widget::WidgetView;
use plenty_ui::shared::Shared;

use crate::keep::Kept;
use crate::phone::Phone;
use crate::player::Player;

/// The Now playing widget's class.
pub const NOW_PLAYING: &str = "org.plentysoftware.music.NowPlayingWidget";
/// The Listen widget's class.
pub const LISTEN: &str = "org.plentysoftware.music.ListenWidget";
/// Where the app opens for Now playing.
pub const OPEN_NOW_PLAYING: &str = "now_playing";
/// Where the app opens to start listening: `listen_start:<key>` from the widget, `listen_tile` from the tile.
pub const OPEN_LISTEN: &str = "listen_start:";
/// The tile's place (its manifest meta-data).
pub const OPEN_TILE: &str = "listen_tile";

fn argb(c: u32) -> u32 {
    0xFF00_0000 | (c & 0xFF_FFFF)
}

/// The person's shared look, as kept.
pub fn shared(k: &Kept) -> Shared {
    k.state
        .get("shared")
        .and_then(|v| v.as_text().map(str::to_string))
        .and_then(|t| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&t).ok())
        .map(|m| Shared::from_prefs(&m))
        .unwrap_or_default()
}

/// The widget's background, words and accent, by Widget style (the app colour, light, dark).
pub fn colours(k: &Kept) -> (u32, u32, u32) {
    let c = shared(k).choices;
    let bar = c.bar.unwrap_or(crate::BAR);
    let accent = c.accent.unwrap_or(crate::ACCENT);
    match c.widget_style {
        1 => (argb(0xFFFFFF), argb(0x1C1B1F), argb(bar)),
        2 => (argb(0x1E1E1E), argb(0xFFFFFF), argb(accent)),
        _ => (argb(bar), argb(0xFFFFFF), argb(accent)),
    }
}

/// The Listen widget's key (made once, kept with this phone's state, as 0.20.4's `listen_widget_key`).
pub fn listen_key(k: &mut Kept, phone: &dyn Phone) -> String {
    let have = k.state_text("listen_widget_key");
    if !have.is_empty() {
        return have;
    }
    let key = crate::phone::uuid(phone);
    k.state.insert(
        "listen_widget_key".into(),
        music::prefs::Val::Text(key.clone()),
    );
    let _ = k.save_state();
    key
}

/// Whether an opening place may start the microphone.
pub fn may_listen(k: &Kept, place: &str) -> bool {
    if place == OPEN_TILE {
        return true;
    }
    let key = k.state_text("listen_widget_key");
    place
        .strip_prefix(OPEN_LISTEN)
        .is_some_and(|given| !key.is_empty() && given == key)
}

/// The Now playing widget now.
pub fn now_playing(k: &Kept, playing: bool) -> WidgetView {
    let (back, ink, accent) = colours(k);
    let p = Player::restore(k);
    let (title, artist) = match p.current(k) {
        Some(t) => (t.title.clone(), t.artist.clone()),
        None => (crate::w("app_name"), crate::w("mu_widget_tap_play")),
    };
    WidgetView::new("widget_now_playing")
        .tint("w_bg", back)
        .text("w_title", &title)
        .text_colour("w_title", ink)
        .text("w_artist", &artist)
        .text_colour("w_artist", (ink & 0x00FF_FFFF) | 0xB300_0000)
        .tint("w_prev", ink)
        .tint("w_next", ink)
        .tint("w_play", accent)
        .image("w_play", if playing { "mu_ic_pause" } else { "mu_ic_play" })
        .spoken(
            "w_play",
            &crate::w(if playing { "mu_pause" } else { "mu_play" }),
        )
        .tap("w_play", "play")
        .tap("w_prev", "previous")
        .tap("w_next", "next")
        .open("w_cover", OPEN_NOW_PLAYING)
        .open("w_title", OPEN_NOW_PLAYING)
}

/// The Listen widget.
pub fn listen(k: &mut Kept, phone: &dyn Phone) -> WidgetView {
    let (back, _, accent) = colours(k);
    let key = listen_key(k, phone);
    WidgetView::new("widget_listen")
        .tint("w_bg", back)
        .tint("w_icon", accent)
        .open("w_root", &format!("{OPEN_LISTEN}{key}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;

    #[test]
    fn only_musics_own_widget_starts_listening() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        let v = listen(&mut k, &phone).encode().join("\n");
        let key = k.state_text("listen_widget_key");
        assert!(!key.is_empty());
        assert!(v.contains(&format!("listen_start:{key}")));
        assert!(may_listen(&k, &format!("listen_start:{key}")));
        assert!(!may_listen(&k, "listen_start:guess"));
        assert!(may_listen(&k, OPEN_TILE));
        let np = now_playing(&k, false).encode().join("\n");
        assert!(np.contains("Tap play to start"));
        assert!(np.contains("mu_ic_play"));
    }
}
