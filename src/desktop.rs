mod api;
mod audio;
#[cfg(target_os = "linux")]
mod bus;
mod catalog;
mod export;
mod library;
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
    logos: [Arc<Image>; 2],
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
    order: VecDeque<String>,
    pending: VecDeque<String>,
    loading: HashSet<String>,
    music: Option<player::Music>,
    lyrics: Vec<(Option<f64>, String)>,
    follow: String,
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
    format!("{}:{:02}", s as u64 / 60, s as u64 % 60)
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
        let search = edit("Поиск по медиатеке", "", false, w, cx);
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
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if this.update(cx, |s, cx| s.tick(cx)).is_err() {
                    break;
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
            logos: [
                include_bytes!("../design/icons/monogram/groovefold.svg").as_slice(),
                include_bytes!("../design/icons/monogram/groovefold-orbit.svg").as_slice(),
            ]
            .map(|b| Arc::new(Image::from_bytes(ImageFormat::Svg, b.to_vec()))),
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
            order: VecDeque::new(),
            pending: VecDeque::new(),
            loading: HashSet::new(),
            music: None,
            lyrics: vec![],
            follow: String::new(),
        };
        s.restyle(w, cx);
        s
    }
    fn find(&mut self, cx: &mut Cx) {
        let q = value(&self.search, cx);
        if !q.trim().is_empty() {
            self.go(&format!("Поиск • {}", q.trim()), &search(q.trim(), 0), cx)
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
        self.lyrics.clear();
        self.tracks = Arc::default();
        self.cards.clear();
        self.message.clear();
        self.covers.clear();
        self.order.clear();
        self.pending.clear();
        self.loading.clear()
    }
}
fn main() {
    gpui_platform::application().with_assets(Assets).run(|cx| {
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
                window_background: WindowBackgroundAppearance::Blurred,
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
