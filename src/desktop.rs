mod api;
mod audio;
#[cfg(target_os = "linux")]
mod bus;
mod catalog;
mod export;
mod fullscreen;
mod library;
mod lyrics;
#[cfg(target_os = "linux")]
mod media;
mod panels;
mod player;
mod resources;
mod shell;
mod skin;
use api::{Api, LoginMode, encode};
use audio::Audio;
use catalog::*;
use gpui::{prelude::*, *};
use gpui_component::{
    Root, Theme, ThemeMode, TitleBar,
    input::{Input, InputEvent, InputState},
};
use serde_json::{Value as V, json};
use shell::*;
use skin::{COLORS, LAYOUTS, paint};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};
type Cx<'a> = Context<'a, Deck>;
type Edit = Entity<InputState>;

#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if let Some(f) = Self::get(path) {
            return Ok(Some(f.data));
        }
        if path == "mark.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../design/icons/monogram/groovefold-symbolic.svg"
            ))));
        }
        if path == "wordmark.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../design/icons/monogram/wordmark.svg"
            ))));
        }
        gpui_kit_assets::Assets.load(path)
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter(|s| s.starts_with(path))
            .map(|s| s.to_string().into())
            .collect())
    }
}

struct Deck {
    prefs: V,
    light: bool,
    api: Option<Api>,
    session: u64,
    server: Edit,
    user: Edit,
    password: Edit,
    search: Edit,
    mode: LoginMode,
    login_pending: bool,
    logo: Arc<Image>,
    message: String,
    route: String,
    title: String,
    history: Vec<(String, String)>,
    revision: u64,
    busy: bool,
    data: V,
    offsets: HashMap<String, usize>,
    cards: Vec<(&'static str, Vec<V>)>,
    tracks: Arc<Vec<V>>,
    drawer: String,
    detail: V,
    form: Vec<(String, Edit)>,
    action: String,
    covers: HashMap<String, Arc<Image>>,
    cover_tints: HashMap<String, Option<Hsla>>,
    order: VecDeque<String>,
    pending: VecDeque<String>,
    loading: HashSet<String>,
    music: Option<player::Music>,
    lyrics: lyrics::TrackLyrics,
    lyrics_for: String,
    lyrics_loading: bool,
    lyrics_cache: HashMap<String, lyrics::TrackLyrics>,
    lyrics_offset: f64,
    lyrics_scroll: ScrollHandle,
    lyrics_manual_at: Option<Instant>,
    last_lyric_line: Option<usize>,
    fullscreen: bool,
    fullscreen_queue: bool,
    fs_entered_os: bool,
    follow: String,
    toast_seq: u64,
}
fn edit(placeholder: &str, value: &str, secret: bool, w: &mut Window, cx: &mut App) -> Edit {
    cx.new(|cx| {
        InputState::new(w, cx)
            .placeholder(placeholder.to_owned())
            .masked(secret)
            .default_value(value.to_owned())
    })
}
fn value(e: &Edit, cx: &App) -> String {
    e.read(cx).value().to_string()
}
fn time(s: f64) -> String {
    let total = s.max(0.) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let sec = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m}:{sec:02}")
    }
}
fn work<T: Send + 'static>(
    cx: &mut Cx,
    job: impl FnOnce() -> T + Send + 'static,
    then: impl FnOnce(&mut Deck, T, &mut Cx) + 'static,
) {
    let result = cx.background_spawn(async move { job() });
    cx.spawn(async move |this, cx| {
        let v = result.await;
        let _ = this.update(cx, |s, cx| {
            then(s, v, cx);
            cx.notify()
        });
    })
    .detach()
}
impl Deck {
    fn new(w: &mut Window, cx: &mut Cx) -> Self {
        let prefs = skin::read();
        let server = edit(
            "https://music.example.org/",
            &std::env::var("GROOVEFOLD_URL").unwrap_or_else(|_| field(&prefs, "server").into()),
            false,
            w,
            cx,
        );
        let user = edit("Имя пользователя", field(&prefs, "user"), false, w, cx);
        let password = edit("Пароль", "", true, w, cx);
        let search = edit("Поиск", "", false, w, cx);
        let weak = cx.weak_entity();
        cx.intercept_keystrokes(move |e, w, cx| {
            let _ = weak.update(cx, |s, cx| s.shortcut(&e.keystroke, w, cx));
        })
        .detach();
        cx.subscribe_in(&password, w, |s, _, e, w, cx| {
            if matches!(e, InputEvent::PressEnter { .. }) {
                s.login(w, cx)
            }
        })
        .detach();
        cx.subscribe_in(&search, w, |s, _, e, w, cx| {
            if matches!(e, InputEvent::PressEnter { .. }) {
                w.blur(cx);
                s.find(cx)
            }
        })
        .detach();
        cx.observe_window_appearance(w, |s, w, cx| {
            s.restyle(w, cx);
            cx.notify()
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let mut fast_ticks = 0u8;
            loop {
                let fast = this
                    .read_with(cx, |s, _| {
                        (s.fullscreen || s.drawer == "lyrics")
                            && s.music.as_ref().is_some_and(|m| m.active && !m.paused)
                    })
                    .unwrap_or(false);
                cx.background_executor()
                    .timer(Duration::from_millis(if fast { 50 } else { 250 }))
                    .await;
                if fast {
                    fast_ticks = fast_ticks.wrapping_add(1);
                    if this
                        .update(cx, |s, cx| {
                            if fast_ticks % 5 == 0 {
                                s.tick(cx);
                            } else {
                                s.tick_fast(cx);
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                } else {
                    fast_ticks = 0;
                    if this.update(cx, |s, cx| s.tick(cx)).is_err() {
                        break;
                    }
                }
            }
        })
        .detach();
        let mode = match field(&prefs, "mode") {
            "Groovefold" => LoginMode::Groovefold,
            "Navidrome" => LoginMode::Navidrome,
            _ => LoginMode::Auto,
        };
        let mut s = Self {
            prefs,
            light: false,
            server,
            user,
            password,
            search,
            mode,
            login_pending: false,
            logo: skin::mark(rgb(0xff4968).into()),
            api: None,
            session: 0,
            message: String::new(),
            title: String::new(),
            route: String::new(),
            history: vec![],
            revision: 0,
            busy: false,
            data: V::Null,
            offsets: HashMap::new(),
            cards: vec![],
            tracks: Arc::default(),
            drawer: String::new(),
            detail: V::Null,
            form: vec![],
            action: String::new(),
            covers: HashMap::new(),
            cover_tints: HashMap::new(),
            order: VecDeque::new(),
            pending: VecDeque::new(),
            loading: HashSet::new(),
            music: None,
            lyrics: lyrics::TrackLyrics::default(),
            lyrics_for: String::new(),
            lyrics_loading: false,
            lyrics_cache: HashMap::new(),
            lyrics_offset: 0.0,
            lyrics_scroll: ScrollHandle::new(),
            lyrics_manual_at: None,
            last_lyric_line: None,
            fullscreen: false,
            fullscreen_queue: false,
            fs_entered_os: false,
            follow: String::new(),
            toast_seq: 0,
        };
        s.restyle(w, cx);
        s
    }
    pub fn online_lyrics(&self) -> bool {
        self.prefs["online_lyrics"].as_bool().unwrap_or(true)
    }
    /// Fullscreen style: 0 = Apple Music, 1 = Spotify, 2 = Orbit.
    /// `prefs["fs_style"]` stores 0 = Auto (follow active layout), 1 = Apple, 2 = Spotify, 3 = Orbit.
    pub fn fs_override(&self) -> usize {
        (self.prefs["fs_style"].as_u64().unwrap_or(0) as usize).min(3)
    }
    pub fn fs_style(&self) -> usize {
        match self.fs_override() {
            1 => 0,
            2 => 1,
            3 => 2,
            _ => self.layout(),
        }
    }
    pub fn fs_window(&self) -> bool {
        self.prefs["fs_window"].as_bool().unwrap_or(true)
    }
    pub fn enter_fullscreen(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.api.is_none() || self.fullscreen {
            return;
        }
        self.fullscreen = true;
        self.drawer.clear();
        self.fullscreen_queue = false;
        self.lyrics_manual_at = None;
        self.last_lyric_line = None;
        if self.fs_window() && !w.is_fullscreen() {
            self.fs_entered_os = true;
            w.toggle_fullscreen();
        }
        self.load_lyrics(cx);
        cx.notify();
    }
    pub fn exit_fullscreen(&mut self, w: &mut Window, cx: &mut Cx) {
        if !self.fullscreen {
            return;
        }
        self.fullscreen = false;
        if self.fs_entered_os {
            self.fs_entered_os = false;
            if w.is_fullscreen() {
                w.toggle_fullscreen();
            }
        }
        cx.notify();
    }
    pub fn toggle_fullscreen(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.fullscreen {
            self.exit_fullscreen(w, cx);
        } else {
            self.enter_fullscreen(w, cx);
        }
    }
    pub fn notify_message(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
        if !self.message.is_empty() {
            self.toast_seq = self.toast_seq.wrapping_add(1);
        }
    }
    pub fn ambient(&mut self, cover_id: &str, w: &mut Window, cx: &mut App) -> Hsla {
        let p = paint(cx);
        if !p.album_tint || cover_id.is_empty() {
            return p.accent;
        }
        if let Some(cached) = self.cover_tints.get(cover_id) {
            return cached.unwrap_or(p.accent);
        }
        if let Some(image) = self.covers.get(cover_id).cloned()
            && let Some(render) = image.get_render_image(w, cx)
        {
            let tint = skin::extract_tint(&render, p.dark);
            self.cover_tints.insert(cover_id.to_owned(), tint);
            return tint.unwrap_or(p.accent);
        }
        p.accent
    }
    fn find(&mut self, cx: &mut Cx) {
        let q = value(&self.search, cx);
        if !q.trim().is_empty() {
            self.go(&format!("Поиск · {}", q.trim()), &search(q.trim(), 0), cx)
        }
    }
    fn login(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.login_pending {
            return;
        }
        let (url, user, pass, mode) = (
            value(&self.server, cx),
            value(&self.user, cx),
            value(&self.password, cx),
            self.mode,
        );
        self.login_pending = true;
        self.message = String::new();
        self.password.update(cx, |e, cx| e.set_value("", w, cx));
        cx.notify();
        work(
            cx,
            move || Api::connect(url, user, pass, mode),
            move |s, r, cx| {
                s.login_pending = false;
                match r.and_then(|api| Ok((player::Music::new(&api, &s.prefs)?, api))) {
                    Ok((p, api)) => {
                        s.prefs["server"] = json!(api.site());
                        s.prefs["user"] = json!(value(&s.user, cx));
                        s.prefs["mode"] = json!(match mode {
                            LoginMode::Auto => "Auto",
                            LoginMode::Groovefold => "Groovefold",
                            LoginMode::Navidrome => "Navidrome",
                        });
                        s.persist();
                        s.session += 1;
                        s.api = Some(api);
                        s.music = Some(p);
                        s.drawer.clear();
                        s.go("Главная", "home", cx);
                    }
                    Err(e) => s.message = e,
                }
            },
        )
    }
    fn logout(&mut self, w: &mut Window, cx: &mut Cx) {
        if let Some(api) = self.api.take() {
            cx.background_spawn(async move {
                let _ = api.request("logout", Some(json!({})));
            })
            .detach()
        }
        self.search.update(cx, |e, cx| e.set_value("", w, cx));
        self.session += 1;
        self.revision += 1;
        self.music = None;
        self.history.clear();
        self.drawer.clear();
        self.route.clear();
        self.detail = V::Null;
        self.data = V::Null;
        self.form.clear();
        self.follow.clear();
        self.lyrics = lyrics::TrackLyrics::default();
        self.lyrics_for.clear();
        self.lyrics_loading = false;
        self.lyrics_cache.clear();
        self.lyrics_offset = 0.0;
        self.lyrics_manual_at = None;
        self.last_lyric_line = None;
        self.fullscreen = false;
        self.fullscreen_queue = false;
        if self.fs_entered_os {
            self.fs_entered_os = false;
            if w.is_fullscreen() {
                w.toggle_fullscreen();
            }
        }
        self.tracks = Arc::default();
        self.cards.clear();
        self.message.clear();
        self.covers.clear();
        self.cover_tints.clear();
        self.order.clear();
        self.pending.clear();
        self.loading.clear()
    }
}
fn main() {
    let initial_prefs = skin::read();
    let initial_background = skin::window_background_for(&initial_prefs);
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            gpui_component::init(cx);
            #[cfg(target_os = "linux")]
            if let Err(e) = bus::init() {
                eprintln!("MPRIS: {e}")
            }
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1260.), px(800.)), cx);
            cx.open_window(
                WindowOptions {
                    app_id: Some("io.github.p0lymatic.Groovefold".into()),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(520.), px(470.))),
                    window_background: initial_background,
                    window_decorations: Some(WindowDecorations::Client),
                    ..TitleBar::window_options()
                },
                |w, cx| {
                    w.set_window_title("Groovefold");
                    let deck = cx.new(|cx| Deck::new(w, cx));
                    cx.new(|cx| Root::new(deck, w, cx))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true)
        })
}

#[cfg(test)]
mod ui_audit {
    use super::*;

    #[::core::prelude::v1::test]
    fn helpers_and_badges_are_consistent() {
        assert_eq!(volume_icon(0.0), "volume-x");
        assert_eq!(volume_icon(20.0), "volume");
        assert_eq!(volume_icon(50.0), "volume-1");
        assert_eq!(volume_icon(85.0), "volume-2");
        assert_eq!(format_badge(&V::Null, true), "Эфир");
        assert_eq!(
            format_badge(
                &json!({"suffix": "flac", "bitDepth": 24, "bitRate": 1100}),
                false
            ),
            "FLAC · 24 bit"
        );
        assert_eq!(
            format_badge(&json!({"suffix": "opus", "bitRate": 160}), false),
            "OPUS · 160 kbps"
        );
        assert_eq!(fullscreen::FS_STYLES.len(), 4);
    }
}
