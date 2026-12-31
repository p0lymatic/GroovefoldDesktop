use super::*;
pub fn row() -> Div {
    div().flex().flex_row().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
#[derive(IntoElement)]
pub struct Glyph(String, f32, f32);
impl RenderOnce for Glyph {
    fn render(self, w: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .path(self.0)
            .w(px(self.1))
            .h(px(self.2))
            .text_color(w.text_style().color)
            .flex_shrink_0()
    }
}
pub fn icon(key: &str, size: f32) -> Glyph {
    Glyph(format!("icons/{key}.svg"), size, size)
}
pub fn text(t: impl Into<SharedString>, size: f32, c: Hsla) -> Div {
    div()
        .text_size(px(size))
        .text_color(c)
        .truncate()
        .child(t.into())
}
pub fn bold(t: impl Into<SharedString>, size: f32, c: Hsla) -> Div {
    text(t, size, c).font_weight(FontWeight::SEMIBOLD)
}
pub fn btn(
    cx: &Cx,
    id: impl Into<ElementId>,
    glyph: &str,
    label: &str,
    chosen: bool,
    click: impl Fn(&mut Deck, &mut Window, &mut Cx) + 'static,
) -> Stateful<Div> {
    let p = paint(cx);
    row()
        .id(id)
        .justify_center()
        .gap_2()
        .rounded(px(8.))
        .h(px(32.))
        .flex_shrink_0()
        .px(px(if label.is_empty() { 7. } else { 11. }))
        .cursor_pointer()
        .text_color(if chosen { p.accent } else { p.dim })
        .bg(if chosen {
            p.accent.opacity(0.13)
        } else {
            transparent_black()
        })
        .hover(move |s| s.bg(p.card).text_color(p.fg))
        .active(move |s| s.bg(p.accent.opacity(0.24)))
        .when(!glyph.is_empty(), |d| {
            d.child(icon(glyph, if glyph == "soulseek" { 20. } else { 16. }))
        })
        .when(!label.is_empty(), |d| d.child(label.to_string()))
        .on_mouse_down(MouseButton::Left, |_, w, cx| {
            w.prevent_default();
            cx.stop_propagation()
        })
        .on_click(cx.listener(move |s, _, w, cx| {
            cx.stop_propagation();
            click(s, w, cx);
            cx.notify()
        }))
}
pub fn primary(b: Stateful<Div>, p: skin::Paint) -> Stateful<Div> {
    b.bg(p.accent)
        .text_color(p.on)
        .font_weight(FontWeight::SEMIBOLD)
}
pub fn gap() -> Div {
    div().flex_1().min_w_0()
}
const MENU: &[(&str, &str, &str)] = &[
    ("house", "Главная", "home"),
    ("activity", "Слушают", "getNowPlaying"),
    ("shuffle", "Микс", "getRandomSongs?size=60"),
    ("disc-3", "Альбомы", "albums"),
    ("music-2", "Треки", "songs"),
    ("mic-2", "Артисты", "artists"),
    ("heart", "Избранное", "getStarred2"),
    ("tag", "Жанры", "getGenres"),
    ("folder", "Папки", "folders"),
    ("list-music", "Плейлисты", "getPlaylists"),
    ("radio", "Радио", "nd/radio"),
    ("share-2", "Ссылки", "nd/share"),
    ("soulseek", "Soulseek", "soul"),
    ("shield", "Админ", "admin"),
];
impl Deck {
    pub fn logo(&self, size: f32) -> impl IntoElement {
        img(self.logo.clone()).size(px(size)).flex_shrink_0()
    }
    fn brand(&self, n: f32) -> Div {
        row().gap(px(n * 0.16)).child(self.logo(n)).child(Glyph(
            "wordmark.svg".into(),
            n * 3.22,
            n * 0.5,
        ))
    }
    fn record(&self, cx: &Cx) -> Div {
        let p = paint(cx);
        let mut disc = row()
            .absolute()
            .right_0()
            .size(px(318.))
            .justify_center()
            .rounded_full()
            .bg(rgb(0x09090d))
            .border_1()
            .border_color(rgb(0x383841));
        for i in 0..31 {
            disc = disc.child(
                div()
                    .absolute()
                    .size(px(306. - i as f32 * 6.))
                    .rounded_full()
                    .border_1()
                    .border_color(white().opacity(if i % 6 == 0 { 0.16 } else { 0.07 })),
            )
        }
        disc = disc.child(
            row()
                .size(px(100.))
                .rounded_full()
                .bg(p.accent)
                .justify_center()
                .child(div().size(px(14.)).rounded_full().bg(p.base)),
        );
        let mut jacket = col()
            .relative()
            .size(px(330.))
            .overflow_hidden()
            .bg(linear_gradient(
                145.,
                linear_color_stop(p.accent, 0.),
                linear_color_stop(p.accent.opacity(0.38), 1.),
            ))
            .rounded_lg()
            .border_1()
            .border_color(white().opacity(0.16))
            .shadow_xl();
        for i in 0..25 {
            jacket = jacket.child(
                div()
                    .absolute()
                    .top(px(62. + i as f32 * 6.))
                    .left(px(-174. + i as f32 * 6.))
                    .size(px(554. - i as f32 * 12.))
                    .rounded_full()
                    .border_2()
                    .border_color(p.on.opacity(0.85)),
            )
        }
        row().w(px(430.)).h(px(330.)).relative().child(disc).child(
            jacket.child(
                row()
                    .p_5()
                    .text_color(p.on)
                    .justify_between()
                    .child(Glyph("wordmark.svg".into(), 143., 22.))
                    .child(Glyph("mark.svg".into(), 31., 31.)),
            ),
        )
    }
    fn signin(&self, width: f32, cx: &Cx) -> Div {
        let p = paint(cx);
        let mut modes = row().w_full().p_1().rounded_lg().bg(p.card).gap_1();
        for (i, (mode, name)) in [
            (LoginMode::Auto, "Авто"),
            (LoginMode::Groovefold, "Groovefold"),
            (LoginMode::Navidrome, "Navidrome"),
        ]
        .into_iter()
        .enumerate()
        {
            modes = modes.child(
                btn(
                    cx,
                    ("mode", i),
                    "",
                    name,
                    self.mode == mode,
                    move |s, _, _| {
                        s.mode = mode;
                        s.message.clear()
                    },
                )
                .flex_1(),
            )
        }
        row()
            .flex_1()
            .justify_center()
            .gap(px(74.))
            .when(width > 920., |r| r.child(self.record(cx)))
            .child(
                col()
                    .w(px(362.))
                    .gap_3()
                    .child(self.brand(55.).mb_4())
                    .child(bold("Вход в медиатеку", 24., p.fg))
                    .child(modes)
                    .child(Input::new(&self.server).prefix(icon("globe", 15.)))
                    .child(Input::new(&self.user).prefix(icon("user-round", 15.)))
                    .child(
                        Input::new(&self.password)
                            .prefix(icon("lock", 15.))
                            .mask_toggle(),
                    )
                    .child(
                        primary(
                            btn(
                                cx,
                                "login",
                                "arrow-right",
                                if self.login_pending {
                                    "Подключение…"
                                } else {
                                    "Войти"
                                },
                                false,
                                Deck::login,
                            ),
                            p,
                        )
                        .h(px(40.)),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(p.accent)
                            .child(self.message.clone()),
                    ),
            )
    }
    fn sidebar(&self, narrow: bool, cx: &Cx) -> Div {
        let p = paint(cx);
        let orbit = self.layout() == 2;
        let mut nav = col()
            .id("navigation")
            .size_full()
            .overflow_y_scroll()
            .gap_1()
            .px_2()
            .py_3();
        for (i, &(glyph, label, path)) in MENU.iter().enumerate() {
            if path == "admin" && self.api.as_ref().unwrap().user["isAdmin"] != true {
                continue;
            }
            if path == "soul" && self.api.as_ref().unwrap().user["soulseek"] != true {
                continue;
            }
            if i == 3 || i == 9 {
                nav = nav.child(div().mx_2().my_2().h(px(1.)).bg(p.line).flex_shrink_0())
            }
            let selected = self.route == path || self.route.starts_with(&format!("{path}?"));
            let b = btn(
                cx,
                ("side", i),
                glyph,
                if narrow { "" } else { label },
                selected,
                move |s, _, cx| s.go(label, path, cx),
            )
            .h(px(36.))
            .when(narrow, |b| {
                b.tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(label).build(w, cx))
            })
            .gap_3()
            .when(!narrow, |b| b.justify_start())
            .when(!selected, |b| b.text_color(p.fg.opacity(0.84)));
            nav = nav.child(b)
        }
        col()
            .flex_shrink_0()
            .w(px(if narrow { 58. } else { 196. }))
            .bg(p.nav)
            .border_r_1()
            .border_color(p.line)
            .when(orbit, |s| s.m_3().mr_0().rounded_xl().border_1())
            .child(nav)
            .child(
                btn(
                    cx,
                    "profile",
                    "circle-user-round",
                    if narrow {
                        ""
                    } else {
                        field(&self.api.as_ref().unwrap().user, "username")
                    },
                    false,
                    |s, w, cx| s.panel("settings", w, cx),
                )
                .m_2()
                .justify_start(),
            )
    }
    pub fn toggle_panel(&mut self, key: &str, w: &mut Window, cx: &mut Cx) {
        if self.drawer == key {
            self.drawer.clear()
        } else {
            self.panel(key, w, cx)
        }
    }
    fn header(&self, width: f32, cx: &Cx) -> impl IntoElement {
        let p = paint(cx);
        let apple = self.layout() == 0;
        let logged = self.api.is_some();
        let compact = width < if apple { 1060. } else { 860. };
        let mut bar = row().flex_1().min_w_0().gap_1().pr_2().text_size(px(13.));
        if !compact && logged {
            bar = bar.child(self.brand(31.).pl_1().w(px(182.)))
        } else if width >= 600. || !logged {
            bar = bar.child(self.logo(28.).into_any_element())
        }
        if logged {
            bar = bar
                .child(btn(cx, "back", "chevron-left", "", false, |s, _, cx| {
                    s.back(cx)
                }))
                .when(width >= 600., |b| {
                    b.child(btn(cx, "reload", "refresh-cw", "", false, |s, _, cx| {
                        s.refresh(cx)
                    }))
                });
            if apple {
                bar = bar
                    .child(gap())
                    .child(self.controls(compact, cx))
                    .child(self.now(width.min(1450.) * 0.26, cx))
                    .child(gap())
            } else {
                bar = bar
                    .child(gap())
                    .child(
                        div().w(px((width * 0.3).min(390.))).child(
                            Input::new(&self.search)
                                .prefix(icon("search", 16.))
                                .cleanable(true),
                        ),
                    )
                    .child(gap())
            }
            if !compact && width > 1130. {
                bar = bar.child(btn(
                    cx,
                    "lyrics",
                    "file-text",
                    "",
                    self.drawer == "lyrics",
                    |s, w, cx| s.toggle_panel("lyrics", w, cx),
                ))
            }
            bar = bar.child(btn(
                cx,
                "queue",
                "list-music",
                "",
                self.drawer == "queue",
                |s, w, cx| s.toggle_panel("queue", w, cx),
            ));
            if apple && !compact {
                bar = bar.child(self.volume(cx))
            }
        } else {
            bar = bar.child(gap())
        }
        bar = bar.child(btn(
            cx,
            "settings",
            "settings-2",
            "",
            self.drawer == "settings",
            |s, w, cx| s.toggle_panel("settings", w, cx),
        ));
        if !cfg!(target_os = "macos") {
            bar = bar
                .child(div().w(px(1.)).h(px(15.)).bg(p.line).mx_1())
                .child(btn(cx, "minimize", "minus", "", false, |_, w, _| {
                    w.minimize_window()
                }))
                .child(btn(cx, "zoom", "maximize-2", "", false, |_, w, _| {
                    w.zoom_window()
                }))
                .child(btn(cx, "close", "x", "", false, |_, w, _| {
                    w.remove_window()
                }));
        }
        TitleBar::new()
            .window_controls(false)
            .h(px(if apple && logged { 62. } else { 50. }))
            .bg(p.nav)
            .border_color(p.line)
            .text_color(p.dim)
            .child(bar)
    }
    fn controls(&self, compact: bool, cx: &Cx) -> Div {
        let m = self.music.as_ref().unwrap();
        let p = paint(cx);
        row()
            .gap_1()
            .flex_shrink_0()
            .when(!compact, |r| {
                r.child(btn(cx, "shuffle", "shuffle", "", m.shuffle, |s, _, _| {
                    let m = s.music.as_mut().unwrap();
                    m.shuffle = !m.shuffle
                }))
            })
            .child(
                btn(cx, "prev", "skip-back", "", false, |s, _, cx| {
                    s.step(-1, cx)
                })
                .text_color(p.fg),
            )
            .child(
                primary(
                    btn(
                        cx,
                        "play",
                        if m.paused { "play" } else { "pause" },
                        "",
                        false,
                        |s, _, cx| s.toggle(cx),
                    ),
                    p,
                )
                .size(px(34.))
                .rounded_full(),
            )
            .child(
                btn(cx, "next", "skip-forward", "", false, |s, _, cx| {
                    s.step(1, cx)
                })
                .text_color(p.fg),
            )
            .when(!compact, |r| {
                r.child(btn(
                    cx,
                    "loop",
                    if m.repeat == 2 { "repeat-1" } else { "repeat" },
                    "",
                    m.repeat != 0,
                    |s, _, _| {
                        let m = s.music.as_mut().unwrap();
                        m.repeat = (m.repeat + 1) % 3
                    },
                ))
            })
    }
    fn bar(&self, volume: bool, cx: &Cx) -> impl IntoElement {
        let p = paint(cx);
        let m = self.music.as_ref().unwrap();
        let q = if volume {
            m.volume / 100.
        } else {
            m.position / m.duration.max(1.)
        };
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let capture = bounds.clone();
        row()
            .on_children_prepainted(move |r, _, _| {
                if let Some(b) = r.first() {
                    capture.set(*b)
                }
            })
            .id(if volume { "level" } else { "scrub" })
            .w_full()
            .h(px(13.))
            .cursor_pointer()
            .child(
                div()
                    .w_full()
                    .rounded_full()
                    .bg(p.fg.opacity(0.15))
                    .h(px(4.))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(p.accent)
                            .w(relative(q.clamp(0., 1.) as f32)),
                    ),
            )
            .on_mouse_down(MouseButton::Left, |_, w, cx| {
                w.prevent_default();
                cx.stop_propagation()
            })
            .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                let frac = ((e.position().x - bounds.get().origin.x) / bounds.get().size.width)
                    .clamp(0., 1.) as f64;
                let m = s.music.as_mut().unwrap();
                if volume {
                    m.volume(frac * 100.);
                    s.prefs["volume"] = json!(m.volume);
                    s.persist()
                } else {
                    m.seek(frac * m.duration)
                }
                cx.notify()
            }))
    }
    fn volume(&self, cx: &Cx) -> Div {
        let m = self.music.as_ref().unwrap();
        row()
            .mr_2()
            .child(btn(
                cx,
                "mute",
                if m.volume == 0. {
                    "volume-x"
                } else {
                    "volume-2"
                },
                "",
                false,
                |s, _, _| {
                    let m = s.music.as_mut().unwrap();
                    m.volume(if m.volume == 0. {
                        s.prefs["volume"]
                            .as_f64()
                            .filter(|v| *v > 0.)
                            .unwrap_or(72.)
                    } else {
                        0.
                    })
                },
            ))
            .child(div().w(px(76.)).child(self.bar(true, cx)))
    }
    fn now(&self, width: f32, cx: &Cx) -> Div {
        let p = paint(cx);
        let m = self.music.as_ref().unwrap();
        let song = m.current().unwrap_or(&V::Null);
        let mut info = col().min_w_0().flex_1().child(bold(
            if song.is_null() {
                "Выберите трек"
            } else {
                name(song)
            },
            13.,
            p.fg,
        ));
        info = info.child(text(
            if m.radio {
                "Прямой эфир"
            } else if song.is_null() {
                "Groovefold"
            } else {
                field(song, "artist")
            },
            11.,
            p.dim,
        ));
        let bar = row()
            .gap_2()
            .mx_2()
            .w(px(width))
            .min_w_0()
            .when(self.layout() == 0, |d| {
                d.bg(p.card).rounded(px(8.)).px_2().py_1()
            })
            .when(width >= 155., |r| r.child(self.art(song, 34., cx)))
            .child(self.enter(
                SharedString::from(format!("now-{}", field(song, "id"))),
                info,
                (0., 4.),
            ))
            .when(m.active && width >= 205., |r| {
                r.child(text(time(m.position), 11., p.dim))
            });
        col()
            .relative()
            .flex_shrink_0()
            .child(bar)
            .when(self.layout() == 0, |r| {
                r.child(
                    div()
                        .absolute()
                        .left(px(14.))
                        .right(px(14.))
                        .bottom(px(-7.))
                        .child(self.bar(false, cx)),
                )
            })
    }
}
impl Deck {
    fn enter(&self, id: impl Into<ElementId>, element: Div, offset: (f32, f32)) -> AnyElement {
        if self.prefs["reduce_motion"] == true {
            return element.into_any_element();
        }
        element
            .with_animation(
                id,
                Animation::new(Duration::from_millis(220))
                    .with_easing(|t| 1. - (1. - t).powi(3))
                    .with_max_fps(60.),
                move |view, progress| {
                    let remaining = 1. - progress;
                    view.relative()
                        .left(px(offset.0 * remaining))
                        .top(px(offset.1 * remaining))
                        .opacity(0.35 + progress * 0.65)
                },
            )
            .into_any_element()
    }
}
impl Render for Deck {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let p = paint(cx);
        let width = f32::from(w.viewport_size().width);
        let narrow = width < 870.
            || (!self.drawer.is_empty() && width < 1050.)
            || self.layout() == 2
            || self.prefs["compact"] == true;
        let apple = self.layout() == 0;
        let mut root = col()
            .size_full()
            .bg(p.base)
            .text_color(p.fg)
            .text_size(px(14.))
            .overflow_hidden()
            .child(self.header(width, cx));
        let mut body = row().flex_1().min_h_0().items_stretch();
        let drawer = !self.drawer.is_empty();
        let hide = drawer && (width < 850. || self.drawer == "cover");
        if self.api.is_some() {
            if !hide {
                let nav = if narrow { 58. } else { 196. };
                let canvas = width
                    - nav
                    - if drawer { 340. } else { 0. }
                    - if self.layout() == 2 { 12. } else { 0. };
                let mut main = col().flex_1().min_w_0();
                if apple {
                    main = main.child(
                        row()
                            .gap_3()
                            .px_5()
                            .py_2()
                            .border_b_1()
                            .border_color(p.line)
                            .child(
                                div().w(px((canvas * 0.6).min(366.))).child(
                                    Input::new(&self.search)
                                        .prefix(icon("search", 15.))
                                        .cleanable(true),
                                ),
                            )
                            .child(gap())
                            .child(btn(
                                cx,
                                "recent",
                                "clock-3",
                                "Недавние",
                                false,
                                |s, _, cx| s.go("Недавние", "albums?sort=play_date&order=desc", cx),
                            ))
                            .when(canvas > 560., |r| {
                                r.child(btn(
                                    cx,
                                    "fav",
                                    "heart",
                                    "Избранное",
                                    false,
                                    |s, _, cx| s.go("Избранное", "getStarred2", cx),
                                ))
                            }),
                    )
                }
                if !self.message.is_empty() {
                    main = main.child(
                        row()
                            .px_4()
                            .bg(p.accent.opacity(0.12))
                            .child(text(self.message.clone(), 13., p.fg).flex_1())
                            .child(btn(cx, "dismiss", "x", "", false, |s, _, _| {
                                s.message.clear()
                            })),
                    )
                }
                body = body
                    .child(self.sidebar(narrow, cx))
                    .child(main.child(self.enter(
                        ("library", self.revision as usize),
                        self.content(canvas, cx),
                        (0., 8.),
                    )));
            }
        } else if !hide {
            body = body.child(self.enter(
                "signin",
                self.signin(width - if drawer { 340. } else { 0. }, cx),
                (0., 10.),
            ));
        }
        if self.drawer == "cover" {
            let n = (f32::from(w.viewport_size().height) - 190.)
                .min(width - 64.)
                .max(120.);
            body = row().flex_1().justify_center().child(
                self.enter(
                    "cover-preview",
                    col()
                        .items_center()
                        .gap_3()
                        .child(
                            self.art(&self.detail, n, cx)
                                .id("full-cover")
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.drawer.clear();
                                    cx.notify()
                                })),
                        )
                        .child(btn(
                            cx,
                            "hide-art",
                            "x",
                            "Закрыть",
                            false,
                            |s, _, _| s.drawer.clear(),
                        )),
                    (0., 8.),
                ),
            );
        } else if drawer {
            body = body.child(
                self.enter(
                    SharedString::from(format!("panel-{}", self.drawer)),
                    self.draw_panel(w, cx)
                        .w(px(if hide { width } else { 340. })),
                    (12., 0.),
                ),
            );
        }
        root = root.child(body);
        if self.api.is_some() && !apple {
            let orbit = self.layout() == 2;
            root = root.child(
                row()
                    .px_4()
                    .py_2()
                    .bg(p.nav)
                    .border_color(p.line)
                    .border_t_1()
                    .when(orbit, |r| r.mx_3().mb_3().border_1().rounded_xl())
                    .child(self.now((width * 0.22).min(300.), cx))
                    .child(gap())
                    .child(
                        col()
                            .w(px((width * 0.38).min(540.)))
                            .items_center()
                            .child(self.controls(width < 760., cx))
                            .child(self.bar(false, cx)),
                    )
                    .child(gap())
                    .child(self.volume(cx)),
            )
        }
        root
    }
}
impl Deck {
    pub fn shortcut(&mut self, k: &Keystroke, w: &mut Window, cx: &mut Cx) {
        let ctrl = k.modifiers.control || k.modifiers.platform;
        if k.key == "escape" {
            self.drawer.clear();
            self.form.clear();
            w.blur(cx);
        } else if self.api.is_none() || k.modifiers.alt {
            return;
        } else if ctrl && k.key == "f" {
            self.drawer.clear();
            self.search.read(cx).focus_handle(cx).focus(w, cx);
        } else if self.search.read(cx).focus_handle(cx).is_focused(w) || self.drawer == "editor" {
            return;
        } else {
            let m = self.music.as_mut().unwrap();
            match k.key.as_str() {
                "left" if ctrl => self.step(-1, cx),
                "right" if ctrl => self.step(1, cx),
                "r" if ctrl => self.refresh(cx),
                _ if ctrl => return,
                "space" | "k" => self.toggle(cx),
                "n" | "]" => self.step(1, cx),
                "p" | "[" => self.step(-1, cx),
                "left" | "right" | "j" | "l" => {
                    let d = if k.modifiers.shift { 30. } else { 10. };
                    let offset = if matches!(k.key.as_str(), "left" | "j") {
                        -d
                    } else {
                        d
                    };
                    m.seek((m.position + offset).min(m.duration))
                }
                "up" | "down" => {
                    m.volume(m.volume + if k.key == "up" { 5. } else { -5. });
                    self.prefs["volume"] = json!(m.volume);
                    self.persist()
                }
                "m" => m.volume(if m.volume == 0. {
                    self.prefs["volume"]
                        .as_f64()
                        .filter(|v| *v > 0.)
                        .unwrap_or(72.)
                } else {
                    0.
                }),
                "s" => m.shuffle = !m.shuffle,
                "r" => m.repeat = (m.repeat + 1) % 3,
                "q" => self.toggle_panel("queue", w, cx),
                "t" => self.toggle_panel("lyrics", w, cx),
                "?" | "/" if k.modifiers.shift || k.key == "?" => self.toggle_panel("keys", w, cx),
                "/" => {
                    self.drawer.clear();
                    self.search.read(cx).focus_handle(cx).focus(w, cx)
                }
                "f" if !m.radio => {
                    if let Some(v) = m.queue.get_mut(m.index) {
                        let star = v["starred"].is_null() || v["starred"] == false;
                        v["starred"] = json!(star);
                        let id = v["id"].clone();
                        for t in Arc::make_mut(&mut self.tracks) {
                            if t["id"] == id {
                                t["starred"] = json!(star)
                            }
                        }
                        self.post(if star { "star" } else { "unstar" }, json!({"id":id}), cx)
                    }
                }
                key if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() => {
                    m.seek(m.duration * (key.as_bytes()[0] - b'0') as f64 / 10.)
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        cx.notify()
    }
}
