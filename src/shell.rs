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

pub fn volume_icon(level: f64) -> &'static str {
    if level <= 0.1 {
        "volume-x"
    } else if level < 34. {
        "volume"
    } else if level < 67. {
        "volume-1"
    } else {
        "volume-2"
    }
}

pub fn format_badge(song: &V, radio: bool) -> String {
    if radio {
        return "LIVE".into();
    }
    if song.is_null() {
        return String::new();
    }
    let suffix = field(song, "suffix").to_ascii_uppercase();
    if suffix.is_empty() {
        return String::new();
    }
    if let Some(depth) = song["bitDepth"].as_u64().filter(|&d| d >= 24) {
        return format!("{suffix} · {depth}b");
    }
    if let Some(br) = song["bitRate"].as_u64().filter(|&b| b > 0) {
        return format!("{suffix} · {br}k");
    }
    suffix
}

/// Applies Orbit frosted-glass or clear-glass island material with consistent border,
/// top specular inset rim, and floating drop shadow.
pub fn glass_island(d: Div, p: skin::Paint, radius: f32) -> Div {
    let base = d.rounded(px(radius)).border_1().border_color(p.glass_edge);
    if p.frost {
        base.bg(linear_gradient(
            180.,
            linear_color_stop(p.glass_top, 0.),
            linear_color_stop(p.glass_bot, 1.),
        ))
        .shadow(vec![
            BoxShadow {
                color: p.shade,
                offset: point(px(0.), px(10.)),
                blur_radius: px(28.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: p.rim,
                offset: point(px(0.), px(1.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: true,
            },
        ])
    } else if p.transparent {
        base.bg(p.nav).shadow(vec![BoxShadow {
            color: p.shade,
            offset: point(px(0.), px(6.)),
            blur_radius: px(18.),
            spread_radius: px(0.),
            inset: false,
        }])
    } else {
        base.bg(p.nav).shadow(vec![BoxShadow {
            color: p.shade,
            offset: point(px(0.), px(4.)),
            blur_radius: px(14.),
            spread_radius: px(0.),
            inset: false,
        }])
    }
}

/// Animated spring toggle switch pill for Settings rows.
pub fn toggle_switch(
    id: impl Into<ElementId>,
    on: bool,
    p: skin::Paint,
    reduce_motion: bool,
) -> Div {
    let knob_target = if on { 16.0 } else { 2.0 };
    let knob_color = if on {
        p.on
    } else if p.dark {
        white().opacity(0.90)
    } else {
        white()
    };
    let knob = if reduce_motion {
        div()
            .absolute()
            .top(px(2.))
            .left(px(knob_target))
            .size(px(16.))
            .rounded_full()
            .bg(knob_color)
            .shadow_xs()
            .into_any_element()
    } else {
        div()
            .absolute()
            .top(px(2.))
            .size(px(16.))
            .rounded_full()
            .bg(knob_color)
            .shadow_xs()
            .with_spring(
                id,
                SpringAnimation::new(SpringConfig::new(420., 32., 1.)).to(knob_target),
                |el, x| el.left(px(x)),
            )
            .into_any_element()
    };
    div()
        .relative()
        .w(px(34.))
        .h(px(20.))
        .flex_shrink_0()
        .rounded_full()
        .bg(if on {
            p.accent
        } else {
            p.fg.opacity(if p.dark { 0.16 } else { 0.18 })
        })
        .border_1()
        .border_color(if on { p.accent.opacity(0.3) } else { p.line })
        .child(knob)
}

/// Compact 3-bar animated live audio equalizer (14x14px).
pub fn equalizer(
    id: impl Into<ElementId>,
    playing: bool,
    color: Hsla,
    reduce_motion: bool,
) -> AnyElement {
    let id = id.into();
    let static_bars = || {
        row()
            .w(px(14.))
            .h(px(14.))
            .gap(px(2.))
            .items_end()
            .justify_center()
            .child(
                div()
                    .w(px(2.5))
                    .h(px(5.))
                    .rounded_full()
                    .bg(color.opacity(0.75)),
            )
            .child(div().w(px(2.5)).h(px(10.)).rounded_full().bg(color))
            .child(
                div()
                    .w(px(2.5))
                    .h(px(7.))
                    .rounded_full()
                    .bg(color.opacity(0.75)),
            )
    };
    if !playing || reduce_motion {
        return static_bars().into_any_element();
    }
    row()
        .w(px(14.))
        .h(px(14.))
        .gap(px(2.))
        .items_end()
        .justify_center()
        .with_animation(
            id,
            Animation::new(Duration::from_millis(950))
                .repeat_synced()
                .with_max_fps(30.),
            move |container, delta| {
                let phase = delta * std::f32::consts::TAU;
                let h1 = 4.0 + ((phase).sin() * 0.5 + 0.5) * 9.0;
                let h2 = 4.0 + ((phase + 2.1).sin() * 0.5 + 0.5) * 10.0;
                let h3 = 4.0 + ((phase + 4.2).sin() * 0.5 + 0.5) * 8.5;
                container
                    .child(div().w(px(2.5)).h(px(h1)).rounded_full().bg(color))
                    .child(div().w(px(2.5)).h(px(h2)).rounded_full().bg(color))
                    .child(div().w(px(2.5)).h(px(h3)).rounded_full().bg(color))
            },
        )
        .into_any_element()
}

/// Crisp keyboard shortcut keycap pill (`kbd` style).
pub fn keycap(label: &str, p: skin::Paint) -> Div {
    div()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(6.))
        .bg(p.card)
        .border_1()
        .border_color(p.glass_edge)
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.fg)
        .shadow(vec![BoxShadow {
            color: black().opacity(if p.dark { 0.3 } else { 0.08 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: false,
        }])
        .child(label.to_owned())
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
            p.accent.opacity(0.14)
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
        .hover(move |s| s.bg(p.accent.opacity(0.88)).text_color(p.on))
        .active(move |s| s.bg(p.accent.opacity(0.76)).text_color(p.on))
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

    pub fn skeleton_line(
        &self,
        id: impl Into<ElementId>,
        width_frac: f32,
        height: f32,
        color: Hsla,
    ) -> AnyElement {
        let base = div()
            .w(relative(width_frac))
            .h(px(height))
            .rounded(px(8.))
            .bg(color);
        if self.reduce_motion() {
            return base.into_any_element();
        }
        base.with_animation(
            id,
            Animation::new(Duration::from_millis(1400))
                .repeat_synced()
                .with_easing(pulsating_between(0.45, 0.95))
                .with_max_fps(24.),
            |d, alpha| d.opacity(alpha),
        )
        .into_any_element()
    }

    pub fn toggle_mute(&mut self) {
        let Some(m) = self.music.as_mut() else { return };
        m.volume(if m.volume == 0. {
            self.prefs["volume"]
                .as_f64()
                .filter(|v| *v > 0.)
                .unwrap_or(72.)
        } else {
            0.
        });
    }

    pub fn toggle_favorite_current(&mut self, cx: &mut Cx) {
        let Some(m) = self.music.as_mut() else { return };
        if m.radio {
            return;
        }
        if let Some(v) = m.queue.get_mut(m.index) {
            let star = v["starred"].is_null() || v["starred"] == false;
            v["starred"] = json!(star);
            let id = v["id"].clone();
            for t in Arc::make_mut(&mut self.tracks) {
                if t["id"] == id {
                    t["starred"] = json!(star)
                }
            }
            self.like_pulse = self.like_pulse.wrapping_add(1);
            self.post(if star { "star" } else { "unstar" }, json!({"id":id}), cx);
        }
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
            .border_color(rgb(0x383841))
            .shadow(vec![BoxShadow {
                color: black().opacity(0.42),
                offset: point(px(8.), px(14.)),
                blur_radius: px(32.),
                spread_radius: px(0.),
                inset: false,
            }]);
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
        let disc_mark = svg()
            .path("icons/disc-3.svg")
            .size(px(44.))
            .text_color(p.on.opacity(0.7));
        let label_content = if self.reduce_motion() {
            disc_mark.into_any_element()
        } else {
            disc_mark
                .with_timed_transformation(TimedTransformation::rotation(
                    Duration::from_millis(8000),
                    Transformation::default(),
                ))
                .into_any_element()
        };
        disc = disc.child(
            row()
                .size(px(100.))
                .rounded_full()
                .bg(p.accent)
                .justify_center()
                .child(label_content),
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
            .rounded(px(14.))
            .border_1()
            .border_color(white().opacity(0.20))
            .shadow(vec![
                BoxShadow {
                    color: black().opacity(0.38),
                    offset: point(px(0.), px(16.)),
                    blur_radius: px(36.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: p.accent.opacity(if p.glow { 0.28 } else { 0.0 }),
                    offset: point(px(0.), px(4.)),
                    blur_radius: px(30.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]);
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
        let mut modes = row()
            .w_full()
            .p_1()
            .rounded(px(10.))
            .bg(p.card)
            .border_1()
            .border_color(p.line)
            .gap_1();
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
                .flex_1()
                .h(px(30.)),
            )
        }
        let form = col()
            .w(px(372.))
            .gap_3()
            .when(p.orbit, |c| glass_island(c.p_6(), p, 18.))
            .child(self.brand(52.).mb_3())
            .child(bold("Вход в медиатеку", 22., p.fg))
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
                .h(px(40.))
                .rounded(px(10.)),
            )
            .when(!self.message.is_empty(), |c| {
                c.child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.accent)
                        .child(self.message.clone()),
                )
            });
        row()
            .flex_1()
            .justify_center()
            .gap(px(72.))
            .px_6()
            .when(width > 920., |r| r.child(self.record(cx)))
            .child(form)
    }

    fn sidebar(&self, narrow: bool, cx: &Cx) -> Div {
        let p = paint(cx);
        let orbit = self.layout() == 2;
        let mut nav = col()
            .id("navigation")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .gap(px(3.))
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
            .relative()
            .w_full()
            .h(px(36.))
            .rounded(px(10.))
            .gap_3()
            .when(narrow, |b| {
                b.justify_center()
                    .px_0()
                    .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(label).build(w, cx))
            })
            .when(!narrow, |b| b.justify_start().px_3())
            .when(!selected, |b| b.text_color(p.fg.opacity(0.84)))
            .when(selected, |b| {
                b.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(8.))
                        .bottom(px(8.))
                        .w(px(3.))
                        .rounded_full()
                        .bg(p.accent)
                        .when(p.glow, |d| {
                            d.shadow(vec![BoxShadow {
                                color: p.accent.opacity(0.65),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(8.),
                                spread_radius: px(0.),
                                inset: false,
                            }])
                        }),
                )
            });
            nav = nav.child(b)
        }

        let username = field(&self.api.as_ref().unwrap().user, "username").to_owned();
        let tip_name = if username.is_empty() {
            "Настройки".to_string()
        } else {
            username.clone()
        };
        let profile = div()
            .px_2()
            .pb_2()
            .pt_2()
            .border_t_1()
            .border_color(p.line)
            .child(
                btn(
                    cx,
                    "profile",
                    "circle-user-round",
                    if narrow { "" } else { &username },
                    self.drawer == "settings",
                    |s, w, cx| s.toggle_panel("settings", w, cx),
                )
                .w_full()
                .h(px(36.))
                .rounded(px(10.))
                .gap_3()
                .when(narrow, |b| {
                    b.justify_center().px_0().tooltip(move |w, cx| {
                        gpui_component::tooltip::Tooltip::new(tip_name.clone()).build(w, cx)
                    })
                })
                .when(!narrow, |b| b.justify_start().px_3()),
            );

        let shell = col()
            .flex_shrink_0()
            .w(px(if narrow { 58. } else { 200. }))
            .child(nav)
            .child(profile);
        if orbit {
            glass_island(shell.m_3().mr_0(), p, 14.)
        } else {
            shell.bg(p.nav).border_r_1().border_color(p.line)
        }
    }

    pub fn toggle_panel(&mut self, key: &str, w: &mut Window, cx: &mut Cx) {
        if self.drawer == key {
            self.drawer.clear()
        } else {
            self.panel(key, w, cx)
        }
    }

    fn header(&self, width: f32, narrow: bool, cx: &Cx) -> impl IntoElement {
        let p = paint(cx);
        let apple = self.layout() == 0;
        let orbit = self.layout() == 2;
        let logged = self.api.is_some();
        let compact = width < if apple { 1060. } else { 860. };
        let mut bar = row()
            .flex_1()
            .min_w_0()
            .gap_1()
            .pr(px(12.))
            .text_size(px(13.));
        if !compact && logged {
            let mut b = self.brand(30.);
            if !narrow {
                b = b.w(px(188.));
            } else {
                b = b.mr_3();
            }
            bar = bar.child(b)
        } else if width >= 600. || !logged {
            bar = bar
                .child(self.logo(28.).into_any_element())
                .child(div().w(px(4.)))
        }
        if logged {
            let reload_icon = svg()
                .path("icons/refresh-cw.svg")
                .size(px(16.))
                .text_color(if self.busy { p.accent } else { p.dim });
            let reload_glyph = if self.busy && !self.reduce_motion() {
                reload_icon
                    .with_timed_transformation(TimedTransformation::rotation(
                        Duration::from_millis(850),
                        Transformation::default(),
                    ))
                    .into_any_element()
            } else {
                reload_icon.into_any_element()
            };
            bar = bar
                .child(
                    btn(cx, "back", "chevron-left", "", false, |s, _, cx| s.back(cx)).tooltip(
                        |w, cx| gpui_component::tooltip::Tooltip::new("Назад").build(w, cx),
                    ),
                )
                .when(width >= 600., |b| {
                    b.child(
                        row()
                            .id("reload")
                            .justify_center()
                            .rounded(px(8.))
                            .size(px(32.))
                            .flex_shrink_0()
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.card))
                            .active(move |s| s.bg(p.accent.opacity(0.24)))
                            .tooltip(|w, cx| {
                                gpui_component::tooltip::Tooltip::new("Обновить (Ctrl+R)")
                                    .build(w, cx)
                            })
                            .child(reload_glyph)
                            .on_mouse_down(MouseButton::Left, |_, w, cx| {
                                w.prevent_default();
                                cx.stop_propagation()
                            })
                            .on_click(cx.listener(|s, _, _, cx| {
                                cx.stop_propagation();
                                s.refresh(cx);
                                cx.notify()
                            })),
                    )
                });
            if apple {
                bar = bar
                    .child(gap())
                    .child(self.controls(compact, cx))
                    .child(self.now(width.min(1450.) * 0.27, true, cx))
                    .child(gap())
            } else {
                bar = bar
                    .child(gap())
                    .child(
                        div().w(px((width * 0.30).clamp(210., 400.))).child(
                            Input::new(&self.search)
                                .prefix(icon("search", 15.))
                                .cleanable(true),
                        ),
                    )
                    .child(gap())
            }
            if width > 920. {
                bar = bar.child(
                    btn(
                        cx,
                        "open-fullscreen",
                        "monitor",
                        "",
                        self.fullscreen,
                        |s, w, cx| s.toggle_fullscreen(w, cx),
                    )
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new("Полноэкранный режим (V)")
                            .build(w, cx)
                    }),
                )
            }
            if !compact && width > 1080. {
                bar = bar.child(
                    btn(
                        cx,
                        "lyrics",
                        "file-text",
                        "",
                        self.drawer == "lyrics",
                        |s, w, cx| s.toggle_panel("lyrics", w, cx),
                    )
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new("Текст песни (T)").build(w, cx)
                    }),
                )
            }
            bar = bar.child(
                btn(
                    cx,
                    "queue",
                    "list-music",
                    "",
                    self.drawer == "queue",
                    |s, w, cx| s.toggle_panel("queue", w, cx),
                )
                .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new("Очередь (Q)").build(w, cx)),
            );
            if apple && !compact {
                bar = bar.child(self.volume(cx))
            }
        } else {
            bar = bar.child(gap())
        }
        bar = bar.child(
            btn(
                cx,
                "settings",
                "settings-2",
                "",
                self.drawer == "settings",
                |s, w, cx| s.toggle_panel("settings", w, cx),
            )
            .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new("Настройки").build(w, cx)),
        );
        if !cfg!(target_os = "macos") {
            let danger_bg = hsla(353. / 360., 0.78, 0.56, 0.20);
            let danger_fg = hsla(353. / 360., 0.85, 0.68, 1.0);
            bar = bar
                .child(div().w(px(1.)).h(px(16.)).bg(p.line).mx_1())
                .child(btn(cx, "minimize", "minus", "", false, |_, w, _| {
                    w.minimize_window()
                }))
                .child(btn(cx, "zoom", "maximize-2", "", false, |_, w, _| {
                    w.zoom_window()
                }))
                .child(
                    btn(cx, "close", "x", "", false, |_, w, _| w.remove_window())
                        .hover(move |s| s.bg(danger_bg).text_color(danger_fg)),
                );
        }
        TitleBar::new()
            .window_controls(false)
            .h(px(if apple && logged { 62. } else { 52. }))
            .bg(p.nav)
            .border_color(if orbit && p.transparent {
                p.glass_edge
            } else {
                p.line
            })
            .text_color(p.dim)
            .child(bar)
    }

    pub fn controls(&self, compact: bool, cx: &Cx) -> Div {
        let m = self.music.as_ref().unwrap();
        let p = paint(cx);
        let playing = m.active && !m.paused;
        let play_btn = primary(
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
        .size(px(36.))
        .rounded_full();

        let play_el = if playing && p.glow && !self.reduce_motion() {
            play_btn
                .with_animation(
                    "play-halo",
                    Animation::new(Duration::from_millis(2200))
                        .repeat_synced()
                        .with_easing(pulsating_between(0.22, 0.52))
                        .with_max_fps(24.),
                    move |el, alpha| {
                        el.shadow(vec![BoxShadow {
                            color: p.accent.opacity(alpha),
                            offset: point(px(0.), px(2.)),
                            blur_radius: px(16.),
                            spread_radius: px(1.),
                            inset: false,
                        }])
                    },
                )
                .into_any_element()
        } else if playing && p.glow {
            play_btn
                .shadow(vec![BoxShadow {
                    color: p.accent.opacity(0.35),
                    offset: point(px(0.), px(2.)),
                    blur_radius: px(14.),
                    spread_radius: px(0.),
                    inset: false,
                }])
                .into_any_element()
        } else {
            play_btn.into_any_element()
        };

        row()
            .gap(px(6.))
            .flex_shrink_0()
            .when(!compact, |r| {
                r.child(
                    btn(cx, "shuffle", "shuffle", "", m.shuffle, |s, _, _| {
                        let m = s.music.as_mut().unwrap();
                        m.shuffle = !m.shuffle
                    })
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new("Перемешать (S)").build(w, cx)
                    }),
                )
            })
            .child(
                btn(cx, "prev", "skip-back", "", false, |s, _, cx| {
                    s.step(-1, cx)
                })
                .text_color(p.fg)
                .tooltip(|w, cx| {
                    gpui_component::tooltip::Tooltip::new("Предыдущий (P)").build(w, cx)
                }),
            )
            .child(play_el)
            .child(
                btn(cx, "next", "skip-forward", "", false, |s, _, cx| {
                    s.step(1, cx)
                })
                .text_color(p.fg)
                .tooltip(|w, cx| {
                    gpui_component::tooltip::Tooltip::new("Следующий (N)").build(w, cx)
                }),
            )
            .when(!compact, |r| {
                r.child(
                    btn(
                        cx,
                        "loop",
                        if m.repeat == 2 { "repeat-1" } else { "repeat" },
                        "",
                        m.repeat != 0,
                        |s, _, _| {
                            let m = s.music.as_mut().unwrap();
                            m.repeat = (m.repeat + 1) % 3
                        },
                    )
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new("Повтор (R)").build(w, cx)
                    }),
                )
            })
    }

    pub fn bar(&self, volume: bool, cx: &Cx) -> impl IntoElement {
        let p = paint(cx);
        let m = self.music.as_ref().unwrap();
        let q = if volume {
            (m.volume / 100.).clamp(0., 1.) as f32
        } else {
            (m.position / m.duration.max(1.)).clamp(0., 1.) as f32
        };
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let capture = bounds.clone();
        let b_down = bounds.clone();
        let b_move = bounds.clone();
        let id = if volume { "level" } else { "scrub" };
        let grp: SharedString = if volume { "vol-grp" } else { "scrub-grp" }.into();
        let grp_h = grp.clone();
        let grp_k = grp.clone();

        let apply = move |s: &mut Deck, x: Pixels, b: Bounds<Pixels>, cx: &mut Cx| {
            let w = f32::from(b.size.width);
            if w <= 1.0 {
                return;
            }
            let frac = ((f32::from(x - b.origin.x)) / w).clamp(0., 1.) as f64;
            let m = s.music.as_mut().unwrap();
            if volume {
                m.volume(frac * 100.);
                s.prefs["volume"] = json!(m.volume);
                s.persist();
            } else {
                s.lyrics_manual_at = None;
                m.seek(frac * m.duration);
            }
            cx.notify();
        };

        let fill = if self.reduce_motion() {
            div()
                .h_full()
                .rounded_full()
                .bg(p.accent)
                .w(relative(q))
                .into_any_element()
        } else {
            div()
                .h_full()
                .rounded_full()
                .bg(p.accent)
                .with_spring(
                    SharedString::from(format!("bar-spring-{id}")),
                    SpringAnimation::new(SpringConfig::new(360., 34., 1.)).to(q),
                    |el, v| el.w(relative(v.clamp(0., 1.))),
                )
                .into_any_element()
        };

        row()
            .on_children_prepainted(move |r, _, _| {
                if let Some(b) = r.first() {
                    capture.set(*b)
                }
            })
            .id(id)
            .group(grp)
            .w_full()
            .h(px(15.))
            .cursor_pointer()
            .child(
                div()
                    .w_full()
                    .rounded_full()
                    .bg(p.fg.opacity(0.15))
                    .h(px(4.))
                    .group_hover(grp_h, |s| s.h(px(6.)))
                    .relative()
                    .child(fill)
                    .child(
                        div()
                            .absolute()
                            .top(px(-3.))
                            .left(relative(q))
                            .ml(px(-6.))
                            .size(px(12.))
                            .rounded_full()
                            .bg(p.fg)
                            .border_2()
                            .border_color(p.accent)
                            .opacity(0.)
                            .group_hover(grp_k, |s| s.opacity(1.))
                            .shadow(vec![BoxShadow {
                                color: black().opacity(0.32),
                                offset: point(px(0.), px(1.)),
                                blur_radius: px(4.),
                                spread_radius: px(0.),
                                inset: false,
                            }]),
                    ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation();
                    apply(s, e.position.x, b_down.get(), cx);
                }),
            )
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    apply(s, e.position.x, b_move.get(), cx);
                }
            }))
    }

    pub fn volume_compact(&self, show_bar: bool, cx: &Cx) -> Div {
        let m = self.music.as_ref().unwrap();
        row()
            .gap_1()
            .flex_shrink_0()
            .child(
                btn(cx, "mute", volume_icon(m.volume), "", false, |s, _, _| {
                    s.toggle_mute()
                })
                .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new("Звук (M)").build(w, cx)),
            )
            .when(show_bar, |r| {
                r.child(div().w(px(82.)).child(self.bar(true, cx)))
            })
    }

    pub fn volume(&self, cx: &Cx) -> Div {
        self.volume_compact(true, cx)
    }

    fn now(&self, width: f32, apple_bar: bool, cx: &Cx) -> Div {
        let p = paint(cx);
        let m = self.music.as_ref().unwrap();
        let song = m.current().unwrap_or(&V::Null);
        let playing = m.active && !m.paused;
        let fav = !song["starred"].is_null() && song["starred"] != false;
        let art_n = if apple_bar { 34. } else { 42. };
        let song_id = field(song, "id").to_owned();

        let info = col()
            .min_w_0()
            .flex_1()
            .gap(px(1.))
            .child(bold(
                if song.is_null() {
                    "Выберите трек"
                } else {
                    name(song)
                },
                13.,
                p.fg,
            ))
            .child(text(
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

        let like_el = if !song.is_null() && !m.radio && width >= 200. {
            let b = btn(cx, "now-fav", "heart", "", fav, |s, _, cx| {
                s.toggle_favorite_current(cx)
            })
            .size(px(28.))
            .px_0()
            .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new("Избранное (F)").build(w, cx));
            if self.like_pulse > 0 && !self.reduce_motion() {
                Some(
                    b.with_animation(
                        ("like-pop", self.like_pulse as usize),
                        Animation::new(Duration::from_millis(320))
                            .with_easing(heartbeat)
                            .with_max_fps(60.),
                        |el, v| el.relative().top(px(-2.5 * v)),
                    )
                    .into_any_element(),
                )
            } else {
                Some(b.into_any_element())
            }
        } else {
            None
        };

        let art_wrap = self
            .art(song, art_n, cx)
            .id("now-art")
            .cursor_pointer()
            .when(playing && p.glow, |d| {
                d.shadow(vec![BoxShadow {
                    color: p.accent.opacity(0.32),
                    offset: point(px(0.), px(2.)),
                    blur_radius: px(10.),
                    spread_radius: px(0.),
                    inset: false,
                }])
            })
            .tooltip(|w, cx| {
                gpui_component::tooltip::Tooltip::new("Полноэкранный режим (V)").build(w, cx)
            })
            .on_click(cx.listener(|s, _, w, cx| {
                if s.music.as_ref().and_then(player::Music::current).is_some() {
                    s.enter_fullscreen(w, cx);
                }
            }));

        let bar = row()
            .gap(px(10.))
            .w(px(width))
            .min_w_0()
            .when(apple_bar, |d| {
                d.mx_2()
                    .bg(p.card)
                    .border_1()
                    .border_color(p.line)
                    .rounded(px(10.))
                    .px_2()
                    .py_1()
            })
            .when(width >= 155., |r| r.child(art_wrap))
            .child(self.enter(SharedString::from(format!("now-{song_id}")), info, (0., 5.)))
            .when_some(like_el, |r, el| r.child(el))
            .when(apple_bar && m.active && width >= 220., |r| {
                r.child(text(time(m.position), 11., p.dim))
            });

        col()
            .relative()
            .flex_shrink_0()
            .child(bar)
            .when(apple_bar, |r| {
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

    pub fn enter(&self, id: impl Into<ElementId>, element: Div, offset: (f32, f32)) -> AnyElement {
        if self.reduce_motion() {
            return element.into_any_element();
        }
        element
            .with_animation(
                id,
                Animation::new(Duration::from_millis(260))
                    .with_easing(ease_out_quint())
                    .with_max_fps(60.),
                move |view, progress| {
                    let remaining = 1. - progress;
                    view.relative()
                        .left(px(offset.0 * remaining))
                        .top(px(offset.1 * remaining))
                        .opacity(0.2 + progress * 0.8)
                },
            )
            .into_any_element()
    }

    pub fn stagger_enter(
        &self,
        id: impl Into<ElementId>,
        index: usize,
        element: Div,
        offset_y: f32,
    ) -> AnyElement {
        if self.reduce_motion() || index > 8 {
            return element.into_any_element();
        }
        let delay_ms = (index as u64) * 26;
        let anim_ms = 240u64;
        let total_ms = delay_ms + anim_ms;
        let delay_frac = delay_ms as f32 / total_ms as f32;
        element
            .with_animation(
                id,
                Animation::new(Duration::from_millis(total_ms)).with_max_fps(60.),
                move |view, raw| {
                    let t = if raw <= delay_frac {
                        0.0
                    } else {
                        let u = ((raw - delay_frac) / (1.0 - delay_frac)).clamp(0., 1.);
                        1.0 - (1.0 - u).powi(5)
                    };
                    let remaining = 1.0 - t;
                    view.relative()
                        .top(px(offset_y * remaining))
                        .opacity(0.15 + t * 0.85)
                },
            )
            .into_any_element()
    }
}

impl Render for Deck {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        if self.fullscreen && self.api.is_some() {
            return self.render_fullscreen(w, cx).into_any_element();
        }

        let p = paint(cx);
        let width = f32::from(w.viewport_size().width);
        let orbit = self.layout() == 2;
        let apple = self.layout() == 0;
        let narrow = width < 880.
            || (!self.drawer.is_empty() && width < 1080.)
            || orbit
            || self.prefs["compact"] == true;

        let cover_id = self
            .music
            .as_ref()
            .and_then(player::Music::current)
            .map(|s| field(s, "coverArt").to_owned())
            .unwrap_or_default();
        let ambient = self.ambient(&cover_id, w, cx);

        let mut root = col()
            .size_full()
            .bg(p.base)
            .text_color(p.fg)
            .text_size(px(14.))
            .overflow_hidden()
            .child(self.header(width, narrow, cx));

        let mut body = row().flex_1().min_h_0().items_stretch();
        let drawer = !self.drawer.is_empty();
        let hide = drawer && (width < 860. || self.drawer == "cover");
        let drawer_w = 348.;

        if self.api.is_some() {
            if !hide {
                let nav = if narrow { 58. } else { 200. };
                let orbit_side_margin = if orbit { 12. } else { 0. };
                let drawer_space = if drawer {
                    drawer_w + if orbit { 12. } else { 0. }
                } else {
                    0.
                };
                let canvas = (width - nav - orbit_side_margin - drawer_space).max(240.);
                let mut main = col().flex_1().min_w_0();
                if apple {
                    main = main.child(
                        row()
                            .gap_3()
                            .px_6()
                            .py_2()
                            .border_b_1()
                            .border_color(p.line)
                            .child(
                                div().w(px((canvas * 0.58).min(366.))).child(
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
                    let toast = row()
                        .mx_4()
                        .mt_2()
                        .px_3()
                        .py_2()
                        .gap_2()
                        .rounded(px(10.))
                        .bg(p.accent.opacity(0.14))
                        .border_1()
                        .border_color(p.accent.opacity(0.28))
                        .child(div().size(px(6.)).rounded_full().bg(p.accent))
                        .child(text(self.message.clone(), 13., p.fg).flex_1())
                        .child(btn(cx, "dismiss", "x", "", false, |s, _, _| {
                            s.message.clear()
                        }));
                    main = main.child(self.enter(
                        ("toast", self.toast_seq as usize),
                        toast,
                        (0., -8.),
                    ));
                }
                body = body
                    .child(self.sidebar(narrow, cx))
                    .child(main.child(self.enter(
                        ("library", self.revision as usize),
                        self.content(canvas, ambient, cx),
                        (0., 10.),
                    )));
            }
        } else if !hide {
            body = body.child(self.enter(
                "signin",
                self.signin(width - if drawer { drawer_w } else { 0. }, cx),
                (0., 12.),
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
                        .gap_4()
                        .child(
                            self.art(&self.detail, n, cx)
                                .id("full-cover")
                                .cursor_pointer()
                                .shadow(vec![BoxShadow {
                                    color: black().opacity(0.45),
                                    offset: point(px(0.), px(20.)),
                                    blur_radius: px(44.),
                                    spread_radius: px(0.),
                                    inset: false,
                                }])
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
                    (0., 12.),
                ),
            );
        } else if drawer {
            let panel_el =
                self.draw_panel(hide, ambient, w, cx)
                    .w(px(if hide { width } else { drawer_w }));
            body = body.child(self.enter(
                SharedString::from(format!("panel-{}", self.drawer)),
                panel_el,
                (18., 0.),
            ));
        }

        root = root.child(body);

        if self.api.is_some() && !apple {
            let m = self.music.as_ref().unwrap();
            let song = m.current().unwrap_or(&V::Null);
            let badge = format_badge(song, m.radio);
            let side_w = (width * 0.24).clamp(138., 296.);

            let mut dock = row()
                .relative()
                .overflow_hidden()
                .px_4()
                .py(px(10.))
                .gap_3()
                .items_center();

            if orbit && p.glow && m.active {
                dock = dock.child(div().absolute().inset_0().bg(linear_gradient(
                    92.,
                    linear_color_stop(ambient.opacity(if p.dark { 0.16 } else { 0.10 }), 0.),
                    linear_color_stop(transparent_black(), 0.45),
                )));
            }

            dock = dock
                .justify_between()
                .child(self.now(side_w, false, cx))
                .child(
                    col()
                        .flex_1()
                        .max_w(px(560.))
                        .items_center()
                        .gap(px(3.))
                        .child(self.controls(width < 760., cx))
                        .child(
                            row()
                                .w_full()
                                .gap_2()
                                .items_center()
                                .child(row().w(px(36.)).justify_end().child(text(
                                    time(m.position),
                                    11.,
                                    p.dim,
                                )))
                                .child(div().flex_1().child(self.bar(false, cx)))
                                .child(row().w(px(36.)).justify_start().child(text(
                                    time(m.duration),
                                    11.,
                                    p.dim,
                                ))),
                        ),
                )
                .child(
                    row()
                        .w(px(side_w))
                        .justify_end()
                        .gap_2()
                        .items_center()
                        .when(!badge.is_empty() && width >= 980., |r| {
                            r.child(
                                div()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(p.line)
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.dim)
                                    .child(badge),
                            )
                        })
                        .child(self.volume_compact(width >= 680., cx))
                        .child(
                            btn(
                                cx,
                                "dock-fullscreen",
                                "maximize-2",
                                "",
                                false,
                                |s, w, cx| s.enter_fullscreen(w, cx),
                            )
                            .tooltip(|w, cx| {
                                gpui_component::tooltip::Tooltip::new("Полноэкранный режим (V)")
                                    .build(w, cx)
                            }),
                        ),
                );

            let dock = if orbit {
                glass_island(dock.mx_3().mb_3(), p, 14.)
            } else {
                dock.bg(p.nav).border_t_1().border_color(p.line)
            };
            root = root.child(dock);
        }

        root.into_any_element()
    }
}

impl Deck {
    pub fn shortcut(&mut self, k: &Keystroke, w: &mut Window, cx: &mut Cx) {
        let ctrl = k.modifiers.control || k.modifiers.platform;
        if k.key == "escape" {
            if self.fullscreen {
                self.exit_fullscreen(w, cx);
                cx.stop_propagation();
                return;
            }
            self.drawer.clear();
            self.form.clear();
            w.blur(cx);
        } else if self.api.is_none() || k.modifiers.alt {
            return;
        } else if k.key == "f11" {
            self.toggle_fullscreen(w, cx);
        } else if ctrl && k.key == "f" {
            self.exit_fullscreen(w, cx);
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
                    self.lyrics_manual_at = None;
                    m.seek((m.position + offset).min(m.duration))
                }
                "up" | "down" => {
                    m.volume(m.volume + if k.key == "up" { 5. } else { -5. });
                    self.prefs["volume"] = json!(m.volume);
                    self.persist()
                }
                "m" => self.toggle_mute(),
                "s" => m.shuffle = !m.shuffle,
                "r" => m.repeat = (m.repeat + 1) % 3,
                "v" => self.toggle_fullscreen(w, cx),
                "q" => {
                    if self.fullscreen {
                        self.fullscreen_queue = !self.fullscreen_queue;
                    } else {
                        self.toggle_panel("queue", w, cx);
                    }
                }
                "t" => {
                    if self.fullscreen {
                        self.fullscreen_queue = false;
                    } else {
                        self.toggle_panel("lyrics", w, cx);
                    }
                }
                "?" | "/" if k.modifiers.shift || k.key == "?" => {
                    self.exit_fullscreen(w, cx);
                    self.toggle_panel("keys", w, cx);
                }
                "/" => {
                    self.exit_fullscreen(w, cx);
                    self.drawer.clear();
                    self.search.read(cx).focus_handle(cx).focus(w, cx)
                }
                "f" => self.toggle_favorite_current(cx),
                key if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() => {
                    self.lyrics_manual_at = None;
                    m.seek(m.duration * (key.as_bytes()[0] - b'0') as f64 / 10.)
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        cx.notify()
    }
}
