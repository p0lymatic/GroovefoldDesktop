mod api;
mod audio;
mod catalog;
mod media;
mod mpris;
mod theme;
use api::{Api, encode};
use audio::Audio;
use catalog::*;
use gtk::{Box as Panel, Button, Label, Orientation::*, Scale, gio, glib, prelude::*};
use serde_json::{Value as V, json};
use std::{cell::RefCell, rc::Rc, time::Duration};

thread_local! {static PLAYER:RefCell<Option<Player>>=const{RefCell::new(None)};}
fn with(f: impl FnOnce(&mut Player)) {
    PLAYER.with_borrow_mut(|p| {
        if let Some(p) = p {
            f(p)
        }
    })
}
fn task<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T) + 'static,
) {
    glib::spawn_future_local(async move {
        if let Ok(r) = gio::spawn_blocking(job).await {
            done(r)
        }
    });
}
fn panel(horizontal: bool, gap: i32) -> Panel {
    Panel::new(if horizontal { Horizontal } else { Vertical }, gap)
}
fn label(s: &str, class: &str) -> Label {
    let l = Label::new(Some(s));
    l.add_css_class(class);
    l.set_xalign(0.);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}
fn button(s: &str, f: impl Fn(&mut Player) + 'static) -> Button {
    let b = Button::with_label(s);
    b.connect_clicked(move |_| with(&f));
    b
}
fn icon(s: &str, hint: &str, f: impl Fn(&mut Player) + 'static) -> Button {
    let b = button("", f);
    b.set_icon_name(s);
    b.set_tooltip_text(Some(hint));
    b
}
fn clear(b: &Panel) {
    while let Some(w) = b.first_child() {
        b.remove(&w)
    }
}
fn time(t: f64) -> String {
    let t = t as u64;
    format!("{}:{:02}", t / 60, t % 60)
}
struct Player {
    api: Api,
    audio: Audio,
    page: Panel,
    scroll: gtk::ScrolledWindow,
    status: Label,
    title: Label,
    info: Label,
    play: Button,
    seek: Scale,
    clock: Label,
    art: gtk::Picture,
    history: Vec<(String, String)>,
    generation: u64,
    queue: Rc<Vec<V>>,
    index: usize,
    paused: bool,
    active: bool,
    repeat: bool,
    shuffle: bool,
    submitted: bool,
    heartbeat: Option<std::time::Instant>,
}
impl Player {
    fn post(&self, path: &'static str, data: V) {
        let api = self.api.clone();
        task(
            move || api.request(path, Some(data)),
            |r| {
                if let Err(e) = r {
                    with(|p| p.status.set_text(&e))
                }
            },
        )
    }
    fn start(&mut self, i: usize) {
        let Some(v) = self.queue.get(i) else { return };
        self.index = i;
        self.active = true;
        self.submitted = false;
        self.heartbeat = None;
        self.art.set_widget_name("empty");
        self.title.set_text(name(v));
        self.info.set_text(&format!(
            "{}   ·   {}",
            field(v, "artist"),
            field(v, "album")
        ));
        self.art.set_paintable(None::<&gtk::gdk::Paintable>);
        cover(&self.api, &self.art, v, 80);
        self.audio.cmd(&[
            "loadfile",
            &self
                .api
                .url(&format!("stream?id={}", encode(field(v, "id")))),
            "replace",
        ]);
        self.pause(false);
        self.status.set_text("");
    }
    fn pause(&mut self, value: bool) {
        self.paused = value;
        self.audio
            .cmd(&["set", "pause", if value { "yes" } else { "no" }]);
        self.play.set_icon_name(if value {
            "media-playback-start-symbolic"
        } else {
            "media-playback-pause-symbolic"
        })
    }
    fn toggle(&mut self) {
        if self.active {
            self.pause(!self.paused)
        } else {
            self.start(self.index)
        }
    }
    fn step(&mut self, delta: isize) {
        let n = self.queue.len();
        if n == 0 {
            return;
        }
        let i = if self.shuffle && n > 1 {
            (self.index + glib::random_int_range(1, n as i32) as usize) % n
        } else {
            (self.index as isize + delta).rem_euclid(n as isize) as usize
        };
        self.start(i)
    }
    fn tick(&mut self) {
        if let Some(ok) = self.audio.ended() {
            if ok && self.repeat {
                self.start(self.index)
            } else if ok && (self.shuffle || self.index + 1 < self.queue.len()) {
                self.step(1)
            } else {
                self.active = false;
                self.pause(true);
                if !ok {
                    self.status
                        .set_text("Ошибка потока · проверьте соединение и сессию")
                }
            }
            return;
        }
        if !self.active || self.paused {
            return;
        }
        let t = self.audio.number("time-pos");
        let d = self.audio.number("duration");
        if t > 0.
            && self
                .heartbeat
                .is_none_or(|last| last.elapsed().as_secs() >= 45)
        {
            self.heartbeat = Some(std::time::Instant::now());
            self.post(
                "scrobble",
                json!({"id":self.queue[self.index]["id"],"submission":false}),
            );
        }
        self.clock.set_text(&format!("{} / {}", time(t), time(d)));
        if d > 0. {
            self.seek.set_value(t / d * 100.);
            if !self.submitted && t >= (d / 2.).min(240.) {
                self.submitted = true;
                self.post(
                    "scrobble",
                    json!({"id":self.queue[self.index]["id"],"submission":true}),
                )
            }
        }
    }
    fn go(&mut self, title: &str, path: &str) {
        if self.history.last().is_none_or(|x| x.1 != path) {
            self.history.push((title.into(), path.into()))
        }
        if self.history.len() > 80 {
            self.history.remove(0);
        }
        self.generation += 1;
        let g = self.generation;
        let owner = self.page.downgrade();
        clear(&self.page);
        self.scroll.vadjustment().set_value(0.);
        self.page.append(&label(title, "heading"));
        self.status.set_text("");
        if path == "queue" {
            self.tracks(self.queue.clone(), true);
            return;
        }
        let api = self.api.clone();
        let path = path.to_string();
        self.status.set_text("Загрузка…");
        task(
            move || api.request(&path, None),
            move |r| {
                with(|p| {
                    if p.generation != g || owner.upgrade().as_ref() != Some(&p.page) {
                        return;
                    }
                    match r {
                        Ok(v) => {
                            p.status.set_text("");
                            p.render(v)
                        }
                        Err(e) => p.status.set_text(&e),
                    }
                })
            },
        )
    }
    fn render(&self, v: V) {
        if let Some(lines) = v["lyricsList"]["structuredLyrics"][0]["line"].as_array() {
            let text = lines
                .iter()
                .map(|l| field(l, "value"))
                .collect::<Vec<_>>()
                .join("\n");
            let lyrics = Label::new(Some(&text));
            lyrics.set_wrap(true);
            lyrics.set_selectable(true);
            lyrics.set_xalign(0.);
            lyrics.add_css_class("section");
            self.page.append(&lyrics);
            return;
        }
        let groups = groups(&v);
        if groups.is_empty() {
            self.page.append(&label("Здесь пока пусто", "dim"))
        }
        let (title, path) = self.history.last().unwrap();
        if title == "Главная"
            && let Some(a) = v["albumList2"]["album"].get(0)
        {
            let hero = panel(true, 26);
            hero.add_css_class("hero");
            hero.append(&picture(&self.api, a, 174));
            let col = panel(false, 10);
            col.set_valign(gtk::Align::Center);
            col.append(&label("ПОСЛЕДНИЙ РЕЛИЗ", "dim"));
            col.append(&label(name(a), "heading"));
            col.append(&label(field(a, "artist"), "dim"));
            let a = a.clone();
            let open = button("Открыть альбом", move |p| {
                p.go(
                    name(&a),
                    &format!("getAlbum?id={}", encode(field(&a, "id"))),
                )
            });
            open.add_css_class("primary");
            open.set_halign(gtk::Align::Start);
            col.append(&open);
            hero.append(&col);
            self.page.append(&hero)
        }
        for (section, items) in groups {
            self.page.append(&label(
                if title == "Главная" {
                    "Недавно добавленные"
                } else {
                    section
                },
                "section",
            ));
            if section == "Треки" {
                self.tracks(Rc::new(items), false);
                continue;
            }
            let flow = gtk::FlowBox::new();
            flow.set_selection_mode(gtk::SelectionMode::None);
            flow.set_min_children_per_line(1);
            flow.set_max_children_per_line(9);
            flow.set_homogeneous(true);
            let block = panel(false, 6);
            block.append(&flow);
            card_batch(self, &block, flow, section, Rc::new(items), 0);
            self.page.append(&block)
        }
        for (key, n, count) in [
            (
                "&offset=",
                30,
                v["albumList2"]["album"].as_array().map_or(0, Vec::len),
            ),
            (
                "&songOffset=",
                50,
                v["searchResult3"]["song"].as_array().map_or(0, Vec::len),
            ),
        ] {
            if count == n
                && let Some((base, start)) = path.split_once(key)
            {
                let offset = start
                    .split('&')
                    .next()
                    .unwrap()
                    .parse::<usize>()
                    .unwrap_or(0)
                    + n;
                let next = format!("{base}{key}{offset}");
                let title = title.clone();
                self.page
                    .append(&button("Дальше →", move |p| p.go(&title, &next)))
            }
        }
    }
    fn tracks(&self, list: Rc<Vec<V>>, queue: bool) {
        let controls = panel(true, 8);
        let l = list.clone();
        let play = button("▶   Слушать", move |p| {
            p.queue = l.clone();
            p.start(0)
        });
        play.add_css_class("primary");
        controls.append(&play);
        if !queue {
            let l = list.clone();
            controls.append(&button("+  В очередь", move |p| {
                Rc::make_mut(&mut p.queue).extend(l.iter().cloned());
                p.status.set_text("Добавлено в очередь")
            }))
        }
        if queue && !list.is_empty() {
            let title = gtk::Entry::new();
            title.set_placeholder_text(Some("Новый плейлист"));
            controls.append(&title);
            controls.append(&button("Сохранить",move|p|{
 let name=title.text();if name.trim().is_empty(){p.status.set_text("Введите название");return}
 let data=json!({"name":name.trim(),"songId":p.queue.iter().map(|v|&v["id"]).collect::<Vec<_>>()});
 let api=p.api.clone();let status=p.status.downgrade();
 task(move||api.request("createPlaylist",Some(data)),move|r|if let Some(s)=status.upgrade(){s.set_text(&r.map(|_|"Плейлист создан".to_string()).unwrap_or_else(|e|e))})
 }));
        }
        self.page.append(&controls);
        let rows = panel(false, 0);
        self.page.append(&rows);
        track_batch(rows, list, queue, 0)
    }
}
fn card_batch(
    p: &Player,
    block: &Panel,
    flow: gtk::FlowBox,
    section: &'static str,
    items: Rc<Vec<V>>,
    start: usize,
) {
    for v in items.iter().skip(start).take(60) {
        let id = encode(field(v, "id"));
        let url = match section {
            "Артисты" => format!("getArtist?id={id}"),
            "Жанры" => format!("getSongsByGenre?count=100&genre={}", encode(name(v))),
            "Плейлисты" => format!("getPlaylist?id={id}"),
            _ => format!("getAlbum?id={id}"),
        };
        let text = name(v).to_string();
        let b = button("", move |p| p.go(&text, &url));
        let col = panel(false, 5);
        col.set_size_request(134, -1);
        if section == "Альбомы" {
            col.append(&picture(&p.api, v, 132));
        }
        col.append(&label(name(v), "strong"));
        if section == "Альбомы" {
            col.append(&label(field(v, "artist"), "dim"))
        }
        b.set_child(Some(&col));
        flow.insert(&b, -1)
    }

    if start + 60 < items.len() {
        let more = Button::with_label("Показать ещё");
        more.connect_clicked(move |b| {
            let block = b.parent().unwrap().downcast::<Panel>().unwrap();
            block.remove(b);
            with(|p| card_batch(p, &block, flow.clone(), section, items.clone(), start + 60))
        });
        block.append(&more)
    }
}
fn track_batch(rows: Panel, list: Rc<Vec<V>>, queue: bool, start: usize) {
    for (i, v) in list.iter().enumerate().skip(start).take(60) {
        let row = panel(true, 6);
        row.add_css_class("track");
        let l = list.clone();
        let b = button("", move |p| {
            p.queue = l.clone();
            p.start(i)
        });
        let col = panel(false, 2);
        col.append(&label(name(v), "strong"));
        col.append(&label(field(v, "artist"), "dim"));
        b.set_child(Some(&col));
        b.set_hexpand(true);
        row.append(&b);
        row.append(&label(
            &time(v["duration"].as_f64().unwrap_or_default()),
            "dim",
        ));
        let star = gtk::ToggleButton::with_label("♡");
        star.set_active(!v["starred"].is_null());
        let id = v["id"].clone();
        star.connect_toggled(move |s| {
            with(|p| {
                p.post(
                    if s.is_active() { "star" } else { "unstar" },
                    json!({"id":id}),
                )
            })
        });
        row.append(&star);
        if queue {
            row.append(&button("−", move |p| {
                if i >= p.queue.len() {
                    return;
                }
                Rc::make_mut(&mut p.queue).remove(i);
                if i < p.index {
                    p.index -= 1
                } else if i == p.index {
                    p.audio.cmd(&["stop"]);
                    p.active = false;
                    p.pause(true);
                    p.index = 0;
                }
                p.go("Очередь", "queue")
            }))
        } else {
            let v = v.clone();
            row.append(&button("+", move |p| {
                Rc::make_mut(&mut p.queue).push(v.clone());
                p.status.set_text("Добавлено в очередь")
            }))
        }
        rows.append(&row)
    }
    if start + 60 < list.len() {
        let more = Button::with_label("Показать ещё");
        more.connect_clicked(move |b| {
            let rows = b.parent().unwrap().downcast::<Panel>().unwrap();
            rows.remove(b);
            track_batch(rows, list.clone(), queue, start + 60)
        });
        rows.append(&more)
    }
}
fn picture(api: &Api, v: &V, size: i32) -> gtk::Picture {
    let pic = gtk::Picture::new();
    pic.set_size_request(size, size);
    pic.add_css_class("art");
    pic.set_overflow(gtk::Overflow::Hidden);
    cover(api, &pic, v, size * pic.scale_factor().clamp(1, 2));
    pic
}
fn cover(api: &Api, pic: &gtk::Picture, v: &V, size: i32) {
    let id = field(v, "coverArt");
    if id.is_empty() {
        return;
    }
    let path = format!("getCoverArt?id={}&size={size}", encode(id));
    pic.set_widget_name(&path);
    COVERS.with_borrow_mut(|q| q.push_back((api.clone(), pic.downgrade(), path, size)));
    pump_covers();
}
type CoverJob = (Api, glib::WeakRef<gtk::Picture>, String, i32);
thread_local! {
 static COVERS:RefCell<std::collections::VecDeque<CoverJob>>=const{RefCell::new(std::collections::VecDeque::new())};
 static PENDING:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
}
fn pump_covers() {
    while PENDING.get() < 4 {
        let Some((api, weak, path, size)) = COVERS.with_borrow_mut(|q| q.pop_front()) else {
            break;
        };
        if weak.upgrade().is_none_or(|pic| pic.widget_name() != path) {
            continue;
        }
        PENDING.set(PENDING.get() + 1);
        let key = path.clone();
        task(
            move || api.fetch(&path, None),
            move |r| {
                PENDING.set(PENDING.get() - 1);
                pump_covers();
                if let Some(pic) = weak.upgrade()
                    && pic.widget_name() == key
                    && let Ok((data, _)) = r
                {
                    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
                    loader.set_size(size, size);
                    if loader.write(&data).is_ok()
                        && loader.close().is_ok()
                        && let Some(px) = loader.pixbuf()
                    {
                        pic.set_pixbuf(Some(&px))
                    }
                }
            },
        );
    }
}
fn scale(max: f64, width: i32) -> Scale {
    let s = Scale::with_range(Horizontal, 0., max, 1.);
    s.set_size_request(width, -1);
    s
}
fn enter(win: &gtk::ApplicationWindow, api: Api) -> Result<(), String> {
    let audio = Audio::new(&api.cookie)?;
    let root = panel(false, 0);
    let bar = panel(true, 8);
    bar.add_css_class("bar");
    let transport = panel(false, 2);
    let buttons = panel(true, 5);
    buttons.set_halign(gtk::Align::Center);
    let play = icon("media-playback-start-symbolic", "Слушать", Player::toggle);
    play.add_css_class("primary");
    buttons.append(&icon("media-skip-backward-symbolic", "Назад", |p| {
        p.step(-1)
    }));
    buttons.append(&play);
    buttons.append(&icon("media-skip-forward-symbolic", "Дальше", |p| {
        p.step(1)
    }));
    for (s, shuffle) in [
        ("media-playlist-shuffle-symbolic", true),
        ("media-playlist-repeat-song-symbolic", false),
    ] {
        let b = gtk::ToggleButton::new();
        b.set_icon_name(s);
        b.connect_toggled(move |b| {
            with(|p| {
                if shuffle {
                    p.shuffle = b.is_active()
                } else {
                    p.repeat = b.is_active()
                }
            })
        });
        buttons.append(&b)
    }
    transport.append(&buttons);
    let seek = scale(100., 230);
    seek.connect_change_value(|_, _, v| {
        with(|p| p.audio.cmd(&["seek", &v.to_string(), "absolute-percent"]));
        glib::Propagation::Proceed
    });
    transport.append(&seek);
    bar.append(&transport);
    let now = panel(true, 12);
    now.add_css_class("now");
    now.set_hexpand(true);
    let art = gtk::Picture::new();
    art.set_size_request(44, 44);
    now.append(&art);
    let details = panel(false, 4);
    details.set_valign(gtk::Align::Center);
    details.set_hexpand(true);
    let title = label("Выберите трек", "strong");
    let info = label("Groovefold", "dim");
    details.append(&title);
    details.append(&info);
    now.append(&details);
    let clock = label("0:00", "dim");
    now.append(&clock);
    bar.append(&now);
    bar.append(&icon("view-list-symbolic", "Очередь", |p| {
        p.go("Очередь", "queue")
    }));
    bar.append(&gtk::Image::from_icon_name("audio-volume-high-symbolic"));
    let volume = scale(100., 110);
    volume.set_value(75.);
    volume.connect_value_changed(|v| {
        with(|p| p.audio.cmd(&["set", "volume", &v.value().to_string()]))
    });
    bar.append(&volume);
    root.append(&bar);
    let body = panel(true, 0);
    body.set_vexpand(true);
    root.append(&body);
    let side = panel(false, 3);
    side.add_css_class("side");
    side.set_size_request(182, -1);
    let brand = theme::brand(32);
    side.append(&brand);
    body.append(&side);
    for (s, url) in [
        ("⌂    Главная", albums("newest", 0)),
        ("◎    Альбомы", albums("alphabeticalByName", 0)),
        ("♫    Треки", search("", 0)),
        ("♙    Артисты", "getArtists".into()),
        ("♡    Избранное", "getStarred2".into()),
        ("◇    Жанры", "getGenres".into()),
        ("☷    Плейлисты", "getPlaylists".into()),
        ("◷    Недавние", albums("recent", 0)),
        ("↗    Частые", albums("frequent", 0)),
        ("⤨    Микс", "getRandomSongs?size=50".into()),
        ("◉    Слушают", "getNowPlaying".into()),
    ] {
        let b = button(s, move |p| p.go(s.split_once("    ").unwrap().1, &url));
        b.child().unwrap().set_halign(gtk::Align::Start);
        side.append(&b)
    }
    let space = panel(false, 0);
    space.set_vexpand(true);
    side.append(&space);
    let logout = Button::with_label("Выйти");
    logout.connect_clicked(|b| {
        let win = b
            .root()
            .unwrap()
            .downcast::<gtk::ApplicationWindow>()
            .unwrap();
        if let Some(p) = PLAYER.take() {
            let api = p.api.clone();
            task(move || api.request("logout", Some(json!({}))), |_| {});
        }
        login(&win)
    });
    side.append(&logout);
    let content = panel(false, 0);
    content.set_hexpand(true);
    body.append(&content);
    let tools = panel(true, 8);
    tools.add_css_class("tools");
    tools.append(&icon("go-previous-symbolic", "Назад", |p| {
        if p.history.len() > 1 {
            p.history.pop();
            let (t, u) = p.history.pop().unwrap();
            p.go(&t, &u)
        }
    }));
    let query = gtk::Entry::new();
    query.set_placeholder_text(Some("Поиск по медиатеке"));
    query.set_hexpand(true);
    query.connect_activate(|q| {
        with(|p| p.go(&format!("Поиск · {}", q.text()), &search(&q.text(), 0)))
    });
    tools.append(&query);
    tools.append(&icon("view-refresh-symbolic", "Обновить", |p| {
        if let Some((t, u)) = p.history.last().cloned() {
            p.go(&t, &u)
        }
    }));
    tools.append(&icon(
        "text-x-generic-symbolic",
        "Текст текущей песни",
        |p| {
            if let Some(v) = p.queue.get(p.index) {
                let title = name(v).to_string();
                let path = format!("getLyricsBySongId?id={}", encode(field(v, "id")));
                p.go(&title, &path)
            }
        },
    ));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, state| {
        use gtk::gdk::{Key, ModifierType};
        if state.contains(ModifierType::CONTROL_MASK) {
            match key {
                Key::f | Key::Cyrillic_a => {
                    query.grab_focus();
                }
                Key::Right => with(|p| p.step(1)),
                Key::Left => with(|p| p.step(-1)),
                Key::space => with(Player::toggle),
                _ => return glib::Propagation::Proceed,
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    root.add_controller(keys);
    let status = label("", "dim");
    status.set_max_width_chars(40);
    tools.append(&status);
    tools.append(&theme::menu(&root, &bar, &brand));
    content.append(&tools);
    let page = panel(false, 14);
    page.add_css_class("page");
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&page));
    content.append(&scroll);

    audio.cmd(&["set", "volume", "75"]);
    PLAYER.set(Some(Player {
        api,
        audio,
        page,
        scroll,
        status,
        title,
        info,
        play,
        seek,
        clock,
        art,
        history: vec![],
        generation: 0,
        queue: Rc::new(vec![]),
        index: 0,
        paused: true,
        active: false,
        shuffle: false,
        repeat: false,
        submitted: false,
        heartbeat: None,
    }));
    win.set_child(Some(&root));
    with(|p| p.go("Главная", &albums("newest", 0)));
    Ok(())
}
fn login(win: &gtk::ApplicationWindow) {
    let form = panel(false, 14);
    form.set_halign(gtk::Align::Center);
    form.set_valign(gtk::Align::Center);
    form.set_size_request(360, -1);
    form.append(&theme::brand(62));
    form.append(&label("Вход в медиатеку", "dim"));
    let base = gtk::Entry::new();
    base.set_placeholder_text(Some("URL Navidrome или Groovefold"));
    base.set_text(&std::env::var("GROOVEFOLD_URL").unwrap_or_default());
    form.append(&base);
    let user = gtk::Entry::new();
    user.set_placeholder_text(Some("Имя пользователя"));
    form.append(&user);
    let pass = gtk::PasswordEntry::new();
    pass.set_placeholder_text(Some("Пароль"));
    form.append(&pass);
    let go = Button::with_label("Войти");
    go.add_css_class("primary");
    form.append(&go);
    let error = label("", "dim");
    error.set_max_width_chars(48);
    error.set_wrap(true);
    form.append(&error);
    let weak = go.downgrade();
    pass.connect_activate(move |_| {
        if let Some(b) = weak.upgrade()
            && b.is_sensitive()
        {
            b.emit_clicked()
        }
    });
    go.connect_clicked(move |b| {
        let (base, user, password) = (
            base.text().trim().to_owned(),
            user.text().to_string(),
            pass.text().to_string(),
        );
        pass.set_text("");
        b.set_sensitive(false);
        error.set_text("Подключение…");
        let error = error.clone();
        let b = b.clone();
        task(
            move || Api::login(base, user, password),
            move |r| {
                b.set_sensitive(true);
                if let Some(w) = b.root() {
                    match r {
                        Ok(api) => {
                            if let Err(e) = enter(&w.downcast().unwrap(), api) {
                                error.set_text(&e)
                            }
                        }
                        Err(e) => error.set_text(&e),
                    }
                }
            },
        )
    });
    win.set_child(Some(&form))
}
// Set the locale once before GTK or any worker threads start. libmpv requires a decimal point.
fn init_locale() {
    gtk::disable_setlocale();
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
        libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
    }
}
fn main() {
    init_locale();
    let app = gtk::Application::builder()
        .application_id("io.github.p0lymatic.Groovefold")
        .build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            w.present();
            return;
        }
        let win = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Groovefold")
            .icon_name("io.github.p0lymatic.Groovefold")
            .default_width(1140)
            .default_height(770)
            .build();
        theme::init(&win);
        if let Err(e) = mpris::register(&win) {
            eprintln!("MPRIS: {e}")
        }
        login(&win);
        win.present();
        glib::timeout_add_local(Duration::from_millis(350), || {
            with(Player::tick);
            glib::ControlFlow::Continue
        });
    });
    app.run();
}

#[cfg(test)]
mod smoke;
