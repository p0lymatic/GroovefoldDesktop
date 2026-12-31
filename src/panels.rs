use super::*;
use crate::fullscreen::FS_STYLES;
use crate::lyrics::word_progress;
use player::QUALITY;

fn section(p: skin::Paint) -> Div {
    col()
        .w_full()
        .gap(px(10.))
        .p_3()
        .rounded(px(12.))
        .bg(p.card.opacity(if p.transparent { 0.46 } else { 0.58 }))
        .border_1()
        .border_color(if p.transparent { p.glass_edge } else { p.line })
}

fn meta_label(key: &str) -> &'static str {
    match key {
        "year" => "Год",
        "genre" => "Жанр",
        "suffix" => "Формат",
        "bitRate" => "Битрейт",
        "sampleRate" => "Частота",
        "bitDepth" => "Разрядность",
        "channels" => "Каналы",
        "playCount" => "Прослушиваний",
        "path" => "Путь",
        "comment" => "Комментарий",
        _ => "Параметр",
    }
}

fn meta_value(key: &str, v: &V) -> String {
    let raw = v
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string());
    match key {
        "suffix" => raw.to_ascii_uppercase(),
        "bitRate" => format!("{raw} kbps"),
        "sampleRate" => v
            .as_f64()
            .map(|hz| format!("{:.1} kHz", hz / 1000.0))
            .unwrap_or(raw),
        "bitDepth" => format!("{raw} bit"),
        _ => raw,
    }
}

impl Deck {
    pub fn panel(&mut self, k: &str, _: &mut Window, cx: &mut Cx) {
        self.drawer = k.into();
        if k == "lyrics" {
            self.lyrics_manual_at = None;
            self.load_lyrics(cx);
        }
        cx.notify()
    }

    fn toggle_row(
        &self,
        cx: &Cx,
        id: &'static str,
        glyph: &str,
        label: &str,
        sub: &str,
        on: bool,
        click: impl Fn(&mut Deck, &mut Window, &mut Cx) + 'static,
    ) -> Stateful<Div> {
        let p = paint(cx);
        row()
            .id(id)
            .w_full()
            .justify_between()
            .gap_3()
            .px_2()
            .py(px(6.))
            .rounded(px(9.))
            .cursor_pointer()
            .hover(move |s| s.bg(p.fg.opacity(if p.dark { 0.06 } else { 0.05 })))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(10.))
                    .text_color(if on { p.accent } else { p.dim })
                    .child(icon(glyph, 16.))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(text(label.to_owned(), 13., p.fg))
                            .when(!sub.is_empty(), |c| {
                                c.child(text(sub.to_owned(), 11., p.dim))
                            }),
                    ),
            )
            .child(toggle_switch(
                SharedString::from(format!("sw-{id}")),
                on,
                p,
                self.reduce_motion(),
            ))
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

    fn nav_row(
        &self,
        cx: &Cx,
        id: impl Into<ElementId>,
        glyph: &str,
        label: &str,
        chosen: bool,
        trailing: &str,
        click: impl Fn(&mut Deck, &mut Window, &mut Cx) + 'static,
    ) -> Stateful<Div> {
        let p = paint(cx);
        row()
            .id(id)
            .w_full()
            .h(px(34.))
            .px_2()
            .gap(px(10.))
            .justify_between()
            .rounded(px(9.))
            .cursor_pointer()
            .text_color(if chosen { p.accent } else { p.fg })
            .bg(if chosen {
                p.accent.opacity(0.13)
            } else {
                transparent_black()
            })
            .hover(move |s| s.bg(p.fg.opacity(if p.dark { 0.07 } else { 0.05 })))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(10.))
                    .text_color(if chosen { p.accent } else { p.dim })
                    .child(icon(glyph, 15.))
                    .child(text(
                        label.to_owned(),
                        13.,
                        if chosen { p.accent } else { p.fg },
                    )),
            )
            .when(!trailing.is_empty(), |r| {
                r.child(div().text_color(p.dim).child(icon(trailing, 14.)))
            })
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

    fn opacity_slider(&self, cx: &Cx) -> impl IntoElement {
        let p = paint(cx);
        let cur = self.opacity();
        let norm = ((cur - 0.35) / (0.98 - 0.35)).clamp(0., 1.);
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let capture = bounds.clone();
        let b_down = bounds.clone();
        let b_move = bounds.clone();

        let apply =
            move |s: &mut Deck, x: Pixels, b: Bounds<Pixels>, w: &mut Window, cx: &mut Cx| {
                let bw = f32::from(b.size.width);
                if bw <= 1.0 {
                    return;
                }
                let frac = ((f32::from(x - b.origin.x)) / bw).clamp(0., 1.);
                let val = ((0.35 + frac * (0.98 - 0.35)) * 100.0).round() / 100.0;
                s.prefs["opacity"] = json!(val);
                s.persist();
                s.restyle(w, cx);
                cx.notify();
            };

        let fill = if self.reduce_motion() {
            div()
                .h_full()
                .rounded_full()
                .bg(p.accent)
                .w(relative(norm))
                .into_any_element()
        } else {
            div()
                .h_full()
                .rounded_full()
                .bg(p.accent)
                .with_spring(
                    "orbit-opacity-spring",
                    SpringAnimation::new(SpringConfig::new(360., 34., 1.)).to(norm),
                    |el, v| el.w(relative(v.clamp(0., 1.))),
                )
                .into_any_element()
        };

        row()
            .on_children_prepainted(move |r, _, _| {
                if let Some(b) = r.first() {
                    capture.set(*b);
                }
            })
            .id("orbit-opacity-slider")
            .w_full()
            .h(px(18.))
            .cursor_pointer()
            .child(
                div()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(p.fg.opacity(0.14))
                    .relative()
                    .child(fill)
                    .child(
                        div()
                            .absolute()
                            .top(px(-4.))
                            .left(relative(norm))
                            .ml(px(-7.))
                            .size(px(14.))
                            .rounded_full()
                            .bg(p.fg)
                            .border_2()
                            .border_color(p.accent)
                            .shadow_xs(),
                    ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation();
                    apply(s, e.position.x, b_down.get(), w, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, w, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    apply(s, e.position.x, b_move.get(), w, cx);
                }
            }))
    }

    fn settings(&self, cx: &Cx) -> Div {
        let p = paint(cx);
        let mut out = col().gap_3();

        // 1. Layout switcher
        let mut layouts = row()
            .w_full()
            .p(px(3.))
            .gap(px(3.))
            .rounded(px(10.))
            .bg(p.base.opacity(if p.transparent { 0.48 } else { 0.72 }))
            .border_1()
            .border_color(p.line);
        for (i, &label) in LAYOUTS.iter().enumerate() {
            let active = self.layout() == i;
            layouts = layouts.child(
                btn(cx, ("layout", i), "", label, active, move |s, w, cx| {
                    s.prefs["layout"] = json!(i);
                    if !s.prefs["explicit"].as_bool().unwrap_or(false) {
                        s.prefs["scheme"] = json!([0, 2, 3][i])
                    }
                    s.restyle(w, cx);
                    s.persist()
                })
                .h(px(30.))
                .text_size(px(12.))
                .flex_1()
                .px_1(),
            )
        }
        out = out.child(
            section(p)
                .child(bold("Раскладка", 13., p.fg))
                .child(layouts),
        );

        // 2. Orbit Transparency & Frosted Glass card (only in Orbit)
        if self.layout() == 2 {
            let transparent = self.transparent();
            let frost = self.frost();
            let pct = (self.opacity() * 100.0).round() as u32;
            let mut glass_sec = section(p)
                .child(
                    row()
                        .justify_between()
                        .child(bold("Прозрачность Orbit", 13., p.fg))
                        .child(
                            div()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded_full()
                                .bg(p.accent.opacity(if transparent { 0.16 } else { 0.08 }))
                                .text_size(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if transparent { p.accent } else { p.dim })
                                .child(if !transparent {
                                    "Выкл"
                                } else if frost {
                                    "Стекло"
                                } else {
                                    "Чистая"
                                }),
                        ),
                )
                .child(self.toggle_row(
                    cx,
                    "orbit-transparent",
                    "eye",
                    "Прозрачный фон",
                    "Полупрозрачное окно и парящие панели",
                    transparent,
                    |s, w, cx| {
                        s.prefs["transparent"] = json!(!s.transparent());
                        s.persist();
                        s.restyle(w, cx);
                    },
                ));

            if transparent {
                let mut presets = row().w_full().gap(px(4.));
                for (i, percent) in [50, 68, 80, 92].into_iter().enumerate() {
                    let selected = pct.abs_diff(percent) <= 2;
                    presets = presets.child(
                        btn(
                            cx,
                            ("alpha", i),
                            "",
                            &format!("{percent}%"),
                            selected,
                            move |s, w, cx| {
                                s.prefs["opacity"] = json!(percent as f64 / 100.);
                                s.persist();
                                s.restyle(w, cx)
                            },
                        )
                        .h(px(26.))
                        .px_1()
                        .text_size(px(11.))
                        .flex_1(),
                    )
                }

                let sub_controls = col()
                    .gap(px(8.))
                    .pt_1()
                    .border_t_1()
                    .border_color(p.line)
                    .child(self.toggle_row(
                        cx,
                        "orbit-frost",
                        "sliders-horizontal",
                        "Матовое стекло",
                        "Размытие композитора и стеклянные грани",
                        frost,
                        |s, w, cx| {
                            s.prefs["frost"] = json!(!s.frost());
                            s.persist();
                            s.restyle(w, cx);
                        },
                    ))
                    .child(
                        col()
                            .gap(px(6.))
                            .px_2()
                            .child(
                                row()
                                    .justify_between()
                                    .child(text("Плотность фона", 12., p.dim))
                                    .child(bold(format!("{pct}%"), 12., p.accent)),
                            )
                            .child(self.opacity_slider(cx))
                            .child(presets),
                    );
                glass_sec = glass_sec.child(self.enter("orbit-glass-opts", sub_controls, (0., 6.)));
            }
            out = out.child(self.enter("orbit-glass-card", glass_sec, (0., 6.)));
        }

        // 3. Fullscreen View style override + OS fullscreen toggle
        let mut fs_pills = row()
            .w_full()
            .p(px(3.))
            .gap(px(3.))
            .rounded(px(10.))
            .bg(p.base.opacity(if p.transparent { 0.48 } else { 0.72 }))
            .border_1()
            .border_color(p.line);
        for (i, label) in FS_STYLES.iter().enumerate() {
            let short = if *label == "Apple Music" {
                "Apple"
            } else {
                *label
            };
            fs_pills = fs_pills.child(
                btn(
                    cx,
                    ("fs-pref", i),
                    "",
                    short,
                    self.fs_override() == i,
                    move |s, _, _| {
                        s.prefs["fs_style"] = json!(i);
                        s.persist();
                    },
                )
                .h(px(28.))
                .text_size(px(11.))
                .flex_1()
                .px_1(),
            );
        }
        out = out.child(
            section(p)
                .child(bold("Полноэкранный режим", 13., p.fg))
                .child(text("Стиль экрана (оверрайд для любой темы)", 11., p.dim))
                .child(fs_pills)
                .child(self.toggle_row(
                    cx,
                    "fs-window-toggle",
                    "maximize-2",
                    "Разворачивать окно",
                    "Системный fullscreen при открытии (V / F11)",
                    self.fs_window(),
                    |s, _, _| {
                        s.prefs["fs_window"] = json!(!s.fs_window());
                        s.persist();
                    },
                )),
        );

        // 4. Color schemes (18 palettes = 9 perfectly symmetrical 2-column rows)
        let mut scheme_rows = col().w_full().gap(px(8.));
        for (row_idx, pair) in COLORS.chunks(2).enumerate() {
            let mut r = row().w_full().gap(px(8.));
            for (col_idx, (name, _)) in pair.iter().enumerate() {
                let i = row_idx * 2 + col_idx;
                let active = i == self.scheme() && self.prefs["custom"].is_null();
                let c = skin::palette(i, self.light);
                let mut dots = row().gap(px(4.));
                for color in [c[0], c[2], c[5], c[3]] {
                    dots = dots.child(
                        div()
                            .size(px(11.))
                            .rounded_full()
                            .bg(rgb(color))
                            .border_1()
                            .border_color(white().opacity(0.18)),
                    )
                }
                let tile = col()
                    .id(("color", i))
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .p(px(9.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .bg(p.base.opacity(if p.transparent { 0.45 } else { 0.65 }))
                    .border_1()
                    .border_color(if active { p.accent } else { p.line })
                    .when(active && p.glow, |d| {
                        d.shadow(vec![BoxShadow {
                            color: p.accent.opacity(0.24),
                            offset: point(px(0.), px(2.)),
                            blur_radius: px(10.),
                            spread_radius: px(0.),
                            inset: false,
                        }])
                    })
                    .hover(move |s| s.border_color(p.accent))
                    .child(
                        row()
                            .justify_between()
                            .h(px(14.))
                            .child(dots)
                            .when(active, |r| r.text_color(p.accent).child(icon("check", 14.))),
                    )
                    .child(text(
                        *name,
                        12.,
                        if active { p.fg } else { p.fg.opacity(0.88) },
                    ))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.prefs["scheme"] = json!(i);
                        s.prefs["explicit"] = json!(true);
                        s.prefs["custom"] = V::Null;
                        s.persist();
                        s.restyle(w, cx);
                        cx.notify()
                    }));
                r = r.child(tile);
            }
            scheme_rows = scheme_rows.child(r);
        }

        out = out.child(
            section(p)
                .child(bold("Цветовая схема", 13., p.fg))
                .child(scheme_rows)
                .child(
                    row()
                        .w_full()
                        .gap_2()
                        .child(
                            btn(
                                cx,
                                "auto-colors",
                                "refresh-cw",
                                "Авто",
                                false,
                                |s, w, cx| {
                                    s.prefs["explicit"] = json!(false);
                                    s.prefs["scheme"] = json!([0, 2, 3][s.layout()]);
                                    s.prefs["custom"] = V::Null;
                                    s.persist();
                                    s.restyle(w, cx)
                                },
                            )
                            .flex_1()
                            .bg(p.base.opacity(0.45))
                            .text_size(px(12.)),
                        )
                        .child(
                            btn(
                                cx,
                                "custom",
                                "palette",
                                "Своя палитра",
                                !self.prefs["custom"].is_null(),
                                |s, w, cx| {
                                    let mut v = json!({});
                                    for (key, n) in ["base", "nav", "card", "fg", "dim", "accent"]
                                        .into_iter()
                                        .zip(skin::palette(s.scheme(), s.light))
                                    {
                                        let color =
                                            s.prefs["custom"][key].as_u64().unwrap_or(n as u64);
                                        v[key] = json!(format!("#{color:06X}"))
                                    }
                                    s.editor("custom", "Своя палитра", v, w, cx)
                                },
                            )
                            .flex_1()
                            .bg(p.base.opacity(0.45))
                            .text_size(px(12.)),
                        ),
                ),
        );

        // 5. Interface & Lyrics toggles
        out = out.child(
            section(p)
                .child(bold("Интерфейс и тексты", 13., p.fg))
                .child(self.toggle_row(
                    cx,
                    "compact",
                    "panel-left",
                    "Компактное меню",
                    "",
                    self.prefs["compact"] == true,
                    |s, _, _| {
                        s.prefs["compact"] = json!(s.prefs["compact"] != true);
                        s.persist()
                    },
                ))
                .child(self.toggle_row(
                    cx,
                    "ambient-glow",
                    "sun",
                    "Подсветка обложки",
                    "Свечение и оттенок от обложки трека",
                    self.glow(),
                    |s, w, cx| {
                        s.prefs["glow"] = json!(!s.glow());
                        s.persist();
                        s.restyle(w, cx);
                    },
                ))
                .child(self.toggle_row(
                    cx,
                    "online-lyrics",
                    "globe",
                    "Онлайн-поиск текстов",
                    "Фоллбек на LRCLIB, NetEase и lyrics.ovh",
                    self.online_lyrics(),
                    |s, _, _| {
                        s.prefs["online_lyrics"] = json!(!s.online_lyrics());
                        s.lyrics_cache.clear();
                        s.persist();
                    },
                ))
                .child(self.toggle_row(
                    cx,
                    "reduce-motion",
                    "eye-off",
                    "Меньше анимаций",
                    "",
                    self.reduce_motion(),
                    |s, _, _| {
                        s.prefs["reduce_motion"] = json!(!s.reduce_motion());
                        s.persist()
                    },
                )),
        );

        // 6. Playback & Account
        if self.api.is_some() {
            let mut q = div().flex().flex_wrap().gap(px(5.));
            for (i, (name, _)) in QUALITY.iter().enumerate() {
                q = q.child(
                    btn(
                        cx,
                        ("codec", i),
                        "",
                        name,
                        self.prefs["quality"].as_u64().unwrap_or(0) as usize == i,
                        move |s, _, _| {
                            s.prefs["quality"] = json!(i);
                            s.persist()
                        },
                    )
                    .h(px(28.))
                    .px(px(9.))
                    .text_size(px(12.)),
                )
            }
            let mut g = row()
                .w_full()
                .p(px(3.))
                .gap(px(3.))
                .rounded(px(10.))
                .bg(p.base.opacity(if p.transparent { 0.48 } else { 0.72 }))
                .border_1()
                .border_color(p.line);
            for (i, (name, key)) in [("Выкл.", ""), ("Трек", "track"), ("Альбом", "album")]
                .into_iter()
                .enumerate()
            {
                g = g.child(
                    btn(
                        cx,
                        ("gain", i),
                        "",
                        name,
                        field(&self.prefs, "gain") == key,
                        move |s, _, _| {
                            s.prefs["gain"] = json!(key);
                            s.persist();
                            s.music.as_ref().unwrap().gain(key)
                        },
                    )
                    .h(px(28.))
                    .text_size(px(12.))
                    .flex_1(),
                )
            }

            out = out.child(
                section(p)
                    .child(bold("Воспроизведение", 13., p.fg))
                    .child(text("Формат потока", 11., p.dim))
                    .child(q)
                    .child(text("ReplayGain", 11., p.dim))
                    .child(g)
                    .child(self.toggle_row(
                        cx,
                        "sync",
                        "refresh-cw",
                        "Синхронизация очереди",
                        "",
                        self.prefs["sync"] == true,
                        |s, _, cx| {
                            let enable = s.prefs["sync"] != true;
                            s.prefs["sync"] = json!(enable);
                            s.persist();
                            if enable {
                                if s.music.as_ref().unwrap().queue.is_empty() {
                                    s.restore(cx)
                                } else {
                                    s.music.as_mut().unwrap().change()
                                }
                            }
                        },
                    )),
            );

            let mut account = section(p)
                .child(bold("Интеграции и справка", 13., p.fg))
                .child(self.nav_row(
                    cx,
                    "links",
                    "activity",
                    "Скробблинг",
                    false,
                    "chevron-right",
                    |s, _, cx| s.go("Скробблинг", "integrations", cx),
                ))
                .child(self.nav_row(
                    cx,
                    "players",
                    "headphones",
                    "Плееры",
                    false,
                    "chevron-right",
                    |s, _, cx| s.go("Плееры", "nd/player", cx),
                ))
                .child(self.nav_row(
                    cx,
                    "keys",
                    "keyboard",
                    "Горячие клавиши",
                    false,
                    "chevron-right",
                    |s, w, cx| s.panel("keys", w, cx),
                ));

            let api = self.api.as_ref().unwrap();
            for (key, label, glyph) in [
                ("classicUrl", "Открыть Navidrome", "arrow-up-right"),
                ("uploadUrl", "Загрузить музыку", "upload"),
            ] {
                if let Some(url) = api.config[key]
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .and_then(|path| url::Url::parse(api.site()).ok()?.join(path).ok())
                    .filter(|u| matches!(u.scheme(), "http" | "https"))
                {
                    account = account.child(self.nav_row(
                        cx,
                        key,
                        glyph,
                        label,
                        false,
                        "arrow-up-right",
                        move |_, _, cx| cx.open_url(url.as_str()),
                    ))
                }
            }
            let danger_fg = hsla(353. / 360., 0.85, 0.68, 1.0);
            let danger_bg = hsla(353. / 360., 0.78, 0.54, 0.14);
            account = account.child(
                div().pt_1().border_t_1().border_color(p.line).child(
                    btn(
                        cx,
                        "logout",
                        "log-out",
                        "Выйти из аккаунта",
                        false,
                        Deck::logout,
                    )
                    .w_full()
                    .justify_start()
                    .px_2()
                    .text_color(danger_fg)
                    .hover(move |s| s.bg(danger_bg).text_color(danger_fg)),
                ),
            );
            out = out.child(account);
        }
        out
    }

    pub fn draw_panel(&self, hide: bool, ambient: Hsla, _: &mut Window, cx: &mut Cx) -> Div {
        let p = paint(cx);
        let k = self.drawer.as_str();
        let title = match k {
            "keys" => "Горячие клавиши",
            "settings" => "Настройки",
            "track" => "О треке",
            "queue" => "Очередь",
            "lyrics" => "Текст песни",
            "cover" => "Обложка",
            "info" => "Сведения",
            _ => field(&self.detail, "_title"),
        };
        let mut body = col().gap_3();

        if k == "keys" {
            let mut list = section(p).gap(px(8.));
            for (key, label) in [
                ("Пробел / K", "Пауза / пуск"),
                ("V / F11", "Полноэкранный режим"),
                ("← / →, J / L", "Перемотка ±10 с"),
                ("Shift + ← / →", "Перемотка ±30 с"),
                ("0 … 9", "Позиция в треке"),
                ("↑ / ↓", "Громкость"),
                ("M", "Выключить звук"),
                ("N / P", "Смена трека"),
                ("S / R", "Микс / повтор"),
                ("F", "Избранное"),
                ("Q / T", "Очередь / текст"),
                ("Ctrl + F, /", "Поиск"),
                ("Ctrl + R", "Обновить"),
                ("Esc", "Закрыть панель / выход"),
            ] {
                list = list.child(
                    row()
                        .justify_between()
                        .gap_2()
                        .child(text(label, 13., p.fg))
                        .child(keycap(key, p)),
                )
            }
            body = body.child(list);
        } else if k == "settings" {
            body = self.settings(cx)
        } else if k == "queue" || k == "lyrics" {
            let m = self.music.as_ref().unwrap();
            let tabs = row()
                .w_full()
                .p(px(3.))
                .gap(px(3.))
                .rounded(px(10.))
                .bg(p.card.opacity(if p.transparent { 0.52 } else { 0.72 }))
                .border_1()
                .border_color(p.line)
                .child(
                    btn(
                        cx,
                        "queue-tab",
                        "list-music",
                        "Очередь",
                        k == "queue",
                        |s, w, cx| s.panel("queue", w, cx),
                    )
                    .h(px(30.))
                    .flex_1(),
                )
                .child(
                    btn(
                        cx,
                        "lyrics-tab",
                        "file-text",
                        "Текст",
                        k == "lyrics",
                        |s, w, cx| s.panel("lyrics", w, cx),
                    )
                    .h(px(30.))
                    .flex_1(),
                );
            body = body.child(tabs);

            if k == "queue" {
                if m.queue.is_empty() {
                    body = body.child(
                        col()
                            .items_center()
                            .py_8()
                            .gap_2()
                            .text_color(p.dim)
                            .child(icon("list-music", 28.))
                            .child(text("Очередь пуста", 14., p.dim)),
                    )
                } else {
                    body = body.child(
                        row()
                            .gap_1()
                            .child(
                                btn(cx, "mix-queue", "shuffle", "", false, |s, _, _| {
                                    let m = s.music.as_mut().unwrap();
                                    for i in (1..m.queue.len()).rev() {
                                        m.swap(i, player::random(i + 1))
                                    }
                                })
                                .tooltip(|w, cx| {
                                    gpui_component::tooltip::Tooltip::new("Перемешать очередь")
                                        .build(w, cx)
                                }),
                            )
                            .child(btn(
                                cx,
                                "save-queue",
                                "list-plus",
                                "В плейлист",
                                false,
                                |s, w, cx| s.new_playlist(w, cx),
                            ))
                            .child(gap())
                            .child(
                                btn(cx, "clear", "trash-2", "", false, |s, _, _| {
                                    let m = s.music.as_mut().unwrap();
                                    m.stop();
                                    m.queue.clear();
                                    m.index = 0
                                })
                                .tooltip(|w, cx| {
                                    gpui_component::tooltip::Tooltip::new("Очистить очередь")
                                        .build(w, cx)
                                }),
                            ),
                    );
                    let mut qlist = col().gap(px(3.));
                    for (i, t) in m.queue.iter().enumerate() {
                        let active = m.index == i;
                        let playing = active && m.active && !m.paused;
                        qlist = qlist.child(
                            row()
                                .id(("q", i))
                                .w_full()
                                .gap_2()
                                .px_2()
                                .py(px(6.))
                                .rounded(px(9.))
                                .cursor_pointer()
                                .when(active, |r| {
                                    r.bg(p.accent.opacity(0.13))
                                        .border_1()
                                        .border_color(p.accent.opacity(0.24))
                                })
                                .hover(move |r| r.bg(p.card.opacity(0.72)))
                                .child(div().relative().child(self.art(t, 36., cx)).when(
                                    active,
                                    |d| {
                                        d.child(
                                            row()
                                                .absolute()
                                                .inset_0()
                                                .justify_center()
                                                .rounded(px(5.))
                                                .bg(black().opacity(0.45))
                                                .child(equalizer(
                                                    ("q-eq", i),
                                                    playing,
                                                    white(),
                                                    self.reduce_motion(),
                                                )),
                                        )
                                    },
                                ))
                                .child(
                                    col()
                                        .min_w_0()
                                        .flex_1()
                                        .child(bold(
                                            name(t).to_owned(),
                                            13.,
                                            if active { p.accent } else { p.fg },
                                        ))
                                        .child(text(field(t, "artist").to_owned(), 11., p.dim)),
                                )
                                .child(
                                    btn(cx, ("up", i), "arrow-up", "", false, move |s, _, _| {
                                        s.music.as_mut().unwrap().swap(i, i.saturating_sub(1))
                                    })
                                    .size(px(26.))
                                    .px_0(),
                                )
                                .child(
                                    btn(
                                        cx,
                                        ("down", i),
                                        "arrow-down",
                                        "",
                                        false,
                                        move |s, _, _| s.music.as_mut().unwrap().swap(i, i + 1),
                                    )
                                    .size(px(26.))
                                    .px_0(),
                                )
                                .child(
                                    btn(cx, ("del", i), "x", "", false, move |s, _, _| {
                                        s.music.as_mut().unwrap().remove(i)
                                    })
                                    .size(px(26.))
                                    .px_0(),
                                )
                                .on_click(cx.listener(move |s, _, _, cx| s.play(i, cx))),
                        )
                    }
                    body = body.child(qlist);
                }
            } else {
                // Lyrics tab in side drawer: supports ELRC, LRCLIB/streaming fallback, sync nudge & fullscreen launch!
                let pos = (m.position + self.lyrics_offset).max(0.0);
                let current = self.lyrics.active_index(pos);
                let mut meta_bar = row().w_full().justify_between().items_center().gap_2();
                if !self.lyrics.source.is_empty() {
                    meta_bar = meta_bar.child(
                        row()
                            .h(px(24.))
                            .px(px(8.))
                            .gap(px(5.))
                            .rounded_full()
                            .bg(p.card)
                            .border_1()
                            .border_color(p.line)
                            .text_size(px(11.))
                            .text_color(p.dim)
                            .when(self.lyrics.enhanced, |r| {
                                r.child(div().size(px(6.)).rounded_full().bg(p.accent))
                            })
                            .child(self.lyrics.source.clone()),
                    );
                } else {
                    meta_bar = meta_bar.child(div());
                }
                meta_bar = meta_bar.child(
                    row()
                        .gap_1()
                        .when(self.lyrics.synced, |r| {
                            r.child(
                                btn(cx, "dr-sync-m", "", "−", false, |s, _, _| {
                                    s.lyrics_offset = (s.lyrics_offset - 0.25).clamp(-10., 10.)
                                })
                                .size(px(24.))
                                .px_0()
                                .text_size(px(12.)),
                            )
                            .child(
                                btn(
                                    cx,
                                    "dr-sync-0",
                                    "",
                                    &format!("{:+.1}s", self.lyrics_offset),
                                    self.lyrics_offset.abs() > 0.01,
                                    |s, _, _| s.lyrics_offset = 0.0,
                                )
                                .h(px(24.))
                                .px(px(6.))
                                .text_size(px(11.)),
                            )
                            .child(
                                btn(cx, "dr-sync-p", "", "+", false, |s, _, _| {
                                    s.lyrics_offset = (s.lyrics_offset + 0.25).clamp(-10., 10.)
                                })
                                .size(px(24.))
                                .px_0()
                                .text_size(px(12.)),
                            )
                        })
                        .child(
                            btn(cx, "dr-fullscreen", "maximize-2", "", false, |s, w, cx| {
                                s.enter_fullscreen(w, cx)
                            })
                            .size(px(26.))
                            .px_0()
                            .tooltip(|w, cx| {
                                gpui_component::tooltip::Tooltip::new("Полноэкранный режим (V)")
                                    .build(w, cx)
                            }),
                        ),
                );
                body = body.child(meta_bar);

                if self.lyrics_loading {
                    body = body
                        .child(self.skeleton_line("dr-sk-1", 0.85, 18., p.card))
                        .child(self.skeleton_line("dr-sk-2", 0.65, 18., p.card))
                        .child(self.skeleton_line("dr-sk-3", 0.90, 18., p.card))
                        .child(self.skeleton_line("dr-sk-4", 0.55, 18., p.card));
                } else if self.lyrics.is_empty() {
                    body = body.child(
                        col()
                            .items_center()
                            .py_8()
                            .gap_2()
                            .text_color(p.dim)
                            .child(icon("file-text", 28.))
                            .child(text("Нет текста для этого трека", 14., p.dim))
                            .child(btn(
                                cx,
                                "dr-retry-lyrics",
                                "refresh-cw",
                                "Искать снова",
                                false,
                                |s, _, cx| {
                                    if let Some(id) = s
                                        .music
                                        .as_ref()
                                        .and_then(player::Music::current)
                                        .map(|c| field(c, "id").to_owned())
                                    {
                                        s.lyrics_cache.remove(&id);
                                        s.lyrics_for.clear();
                                        s.load_lyrics(cx);
                                    }
                                },
                            )),
                    );
                } else {
                    let mut lines_box = col().gap(px(10.));
                    for (i, line) in self.lyrics.lines.iter().enumerate() {
                        if line.text.trim().is_empty() {
                            lines_box = lines_box.child(div().h(px(6.)));
                            continue;
                        }
                        let is_active = current == Some(i);
                        let at = line.start;
                        let mut row_el = div()
                            .id(("line", i))
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(8.))
                            .when(at.is_some(), |d| d.cursor_pointer())
                            .when(is_active, |d| {
                                d.bg(ambient.opacity(0.14))
                                    .border_l_2()
                                    .border_color(ambient)
                            })
                            .hover(move |s| {
                                if at.is_some() {
                                    s.bg(p.card.opacity(0.75))
                                } else {
                                    s
                                }
                            });

                        if is_active && !line.words.is_empty() {
                            let line_end = self.lyrics.line_end(i);
                            let mut wrow = div()
                                .flex()
                                .flex_wrap()
                                .text_size(px(17.))
                                .font_weight(FontWeight::BOLD);
                            for (wi, wt) in line.words.iter().enumerate() {
                                let next_s = line.words.get(wi + 1).map(|nw| nw.start);
                                let wp = word_progress(wt, next_s, line_end, pos);
                                let col_c = if wp >= 1.0 {
                                    p.fg
                                } else if wp > 0.0 {
                                    ambient
                                } else {
                                    p.dim
                                };
                                wrow = wrow.child(div().text_color(col_c).child(wt.text.clone()));
                            }
                            row_el = row_el.child(wrow);
                        } else {
                            row_el = row_el
                                .text_size(px(if is_active { 17. } else { 15. }))
                                .font_weight(if is_active {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::SEMIBOLD
                                })
                                .text_color(if is_active {
                                    p.fg
                                } else if !self.lyrics.synced {
                                    p.fg.opacity(0.84)
                                } else {
                                    p.dim
                                })
                                .child(line.text.clone());
                        }
                        if let Some(t) = at {
                            row_el = row_el.on_click(cx.listener(move |s, _, _, _| {
                                s.music
                                    .as_ref()
                                    .unwrap()
                                    .seek((t - s.lyrics_offset).max(0.0))
                            }));
                        }
                        lines_box = lines_box.child(row_el);
                    }
                    body = body.child(lines_box);
                }
            }
        } else if k == "metadata" {
            body = body.child(
                section(p).child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.fg)
                        .child(field(&self.detail, "_text").to_owned()),
                ),
            )
        } else if k == "editor" {
            body = self.edit_view(cx)
        } else if k == "picker" {
            body = self.picker(cx)
        } else {
            body = self.detail_panel(cx)
        }

        let mut shell = col().flex_shrink_0().relative().overflow_hidden();

        if k == "lyrics" && p.glow {
            shell = shell.child(div().absolute().top_0().left_0().right_0().h(px(160.)).bg(
                linear_gradient(
                    180.,
                    linear_color_stop(ambient.opacity(if p.dark { 0.16 } else { 0.10 }), 0.),
                    linear_color_stop(transparent_black(), 1.),
                ),
            ));
        }

        shell = shell
            .child(
                row()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(p.line)
                    .justify_between()
                    .child(bold(title.to_string(), 17., p.fg))
                    .child(
                        btn(cx, "close-panel", "x", "", false, |s, _, _| {
                            s.drawer.clear()
                        })
                        .size(px(28.))
                        .px_0(),
                    ),
            )
            .child(
                col()
                    .id(SharedString::from(format!("drawer-{k}")))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_4()
                    .pt_3()
                    .pb_5()
                    .when(k == "editor" && !self.message.is_empty(), |d| {
                        d.child(
                            div()
                                .mb_2()
                                .text_size(px(13.))
                                .text_color(p.accent)
                                .child(self.message.clone()),
                        )
                    })
                    .child(body.flex_shrink_0()),
            );

        if p.orbit && !hide {
            glass_island(shell.m_3().ml_0(), p, 14.)
        } else {
            shell.bg(p.nav).border_l_1().border_color(p.line)
        }
    }
}

impl Deck {
    pub fn summary(&self, cx: &Cx) -> Div {
        let p = paint(cx);
        let kind = self.route.split('?').next().unwrap();
        let (key, star) = match kind {
            "getArtist" => ("artist", "artistId"),
            "getPlaylist" => ("playlist", ""),
            _ => ("album", "albumId"),
        };
        let v = &self.data[key];
        let id = v["id"].clone();
        let artist = field(v, "artist");
        let mut line = row().gap(px(6.)).flex_wrap();
        if !star.is_empty() {
            let fav = v["starred"] != false && !v["starred"].is_null();
            line = line.child(btn(cx, "favorite", "heart", "", fav, move |s, _, cx| {
                s.post(if fav { "unstar" } else { "star" }, json!({(star):id}), cx);
                s.data[key]["starred"] = json!(!fav)
            }));
            if key == "artist" {
                let id = encode(field(v, "id"));
                line = line.child(btn(
                    cx,
                    "radio",
                    "radio",
                    "Радио",
                    false,
                    move |s, _, cx| {
                        s.go(
                            "Радио артиста",
                            &format!("getSimilarSongs2?id={id}&count=60"),
                            cx,
                        )
                    },
                ))
            }
            if key == "album" {
                let id = v["id"].clone();
                for n in 1..=5 {
                    let id = id.clone();
                    let cur = v["userRating"].as_u64().unwrap_or(0);
                    line = line.child(
                        btn(
                            cx,
                            ("rate", n as usize),
                            "star",
                            "",
                            cur >= n,
                            move |s, _, cx| {
                                let x = if cur == n { 0 } else { n };
                                s.data[key]["userRating"] = json!(x);
                                s.post("setRating", json!({"id":id,"rating":x}), cx)
                            },
                        )
                        .px_1(),
                    )
                }
            }
        }
        if key == "playlist" {
            line = line
                .child(btn(cx, "rename", "pencil", "", false, |s, w, cx| {
                    s.editor(
                        "playlist",
                        "Изменить плейлист",
                        s.data["playlist"].clone(),
                        w,
                        cx,
                    )
                }))
                .child(btn(cx, "remove", "trash-2", "", false, |s, w, cx| {
                    let v = s.data["playlist"].clone();
                    s.confirm_delete(
                        format!("playlist/{}", encode(field(&v, "id"))),
                        name(&v),
                        w,
                        cx,
                    )
                }))
        }
        line = line.child(btn(
            cx,
            "detail-info",
            "info",
            "",
            false,
            move |s, w, cx| {
                s.detail = s.data[key].clone();
                s.panel("info", w, cx)
            },
        ));
        let mut info = col().min_w_0().flex_1().gap_2();
        if !artist.is_empty() {
            let a = artist.to_owned();
            let id = encode(field(v, "artistId"));
            info = info.child(
                btn(cx, "artist", "mic-2", artist, false, move |s, _, cx| {
                    s.go(&a, &format!("getArtist?id={id}"), cx)
                })
                .justify_start()
                .text_color(p.accent),
            )
        }
        let count = self.tracks.len();
        let duration = self
            .tracks
            .iter()
            .filter_map(|t| t["duration"].as_f64())
            .sum::<f64>();
        if count > 0 {
            info = info.child(text(
                format!("{count} треков   ·   {}", time(duration)),
                13.,
                p.dim,
            ))
        }
        let pic = self
            .art(v, 148., cx)
            .id("expand")
            .cursor_pointer()
            .shadow(vec![BoxShadow {
                color: black().opacity(0.32),
                offset: point(px(0.), px(10.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            }])
            .on_click(cx.listener(move |s, _, w, cx| {
                s.detail = s.data[key].clone();
                s.panel("cover", w, cx)
            }));
        row()
            .gap_5()
            .p_4()
            .rounded(px(14.))
            .bg(p.card.opacity(if p.transparent { 0.48 } else { 0.55 }))
            .border_1()
            .border_color(if p.transparent { p.glass_edge } else { p.line })
            .child(pic)
            .child(info.child(line))
    }

    pub fn extra(&self, cx: &Cx) -> Div {
        let mut out = self.manage(cx);
        if self.route == "getPlaylists" {
            out = out.child(btn(
                cx,
                "make",
                "list-plus",
                "Создать плейлист",
                false,
                |s, w, cx| s.new_playlist(w, cx),
            ))
        }
        out
    }

    fn detail_panel(&self, cx: &Cx) -> Div {
        let p = paint(cx);
        let t = &self.detail;
        let mut out = col()
            .gap_3()
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(self.art(t, 300., cx).shadow_lg()),
            )
            .child(
                col()
                    .gap(px(2.))
                    .child(bold(name(t).to_owned(), 18., p.fg))
                    .child(text(field(t, "artist").to_owned(), 14., p.dim)),
            );
        if self.drawer == "track" || self.drawer == "info" && !self.route.starts_with("getArtist") {
            out = out.child(self.file_actions(cx))
        }
        if self.drawer == "track" {
            let mut acts = section(p)
                .gap(px(4.))
                .child(self.nav_row(
                    cx,
                    "next-in",
                    "list-start",
                    "Играть следующим",
                    false,
                    "",
                    |s, _, _| {
                        let v = s.detail.clone();
                        s.enqueue(&[v], true)
                    },
                ))
                .child(self.nav_row(
                    cx,
                    "queue-in",
                    "list-end",
                    "Добавить в очередь",
                    false,
                    "",
                    |s, _, _| {
                        let v = s.detail.clone();
                        s.enqueue(&[v], false)
                    },
                ));
            let mut stars = row().gap_1().px_2().py_1();
            for n in 1..=5 {
                let cur = t["userRating"].as_u64().unwrap_or(0);
                stars = stars.child(btn(
                    cx,
                    ("track-rate", n as usize),
                    "star",
                    "",
                    cur >= n,
                    move |s, _, cx| {
                        let x = if cur == n { 0 } else { n };
                        s.detail["userRating"] = json!(x);
                        s.post("setRating", json!({"id":s.detail["id"],"rating":x}), cx)
                    },
                ))
            }
            acts = acts.child(stars);
            for (k, label, what) in [
                ("albumId", "К альбому", "getAlbum"),
                ("artistId", "К артисту", "getArtist"),
                ("id", "Похожие треки", "getSimilarSongs2"),
            ] {
                let id = encode(field(t, k));
                if !id.is_empty() {
                    acts = acts.child(self.nav_row(
                        cx,
                        k,
                        "disc-3",
                        label,
                        false,
                        "chevron-right",
                        move |s, _, cx| s.go(label, &format!("{what}?id={id}"), cx),
                    ))
                }
            }
            out = out.child(acts);
        }
        for k in ["biography", "notes"] {
            if let Some(value) = self.data["info"][k].as_str()
                && !value.trim().is_empty()
            {
                out = out.child(
                    section(p).child(
                        div()
                            .text_size(px(13.))
                            .text_color(p.fg.opacity(0.88))
                            .child(value.to_owned()),
                    ),
                )
            }
        }
        let mut meta = section(p).gap(px(6.));
        let mut has_meta = false;
        for k in [
            "year",
            "genre",
            "suffix",
            "bitRate",
            "sampleRate",
            "bitDepth",
            "channels",
            "playCount",
            "path",
            "comment",
        ] {
            if !t[k].is_null() && t[k] != "" {
                has_meta = true;
                meta = meta.child(
                    row()
                        .justify_between()
                        .gap_3()
                        .child(text(meta_label(k), 12., p.dim))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_right()
                                .text_size(px(12.))
                                .text_color(p.fg)
                                .truncate()
                                .child(meta_value(k, &t[k])),
                        ),
                );
            }
        }
        if has_meta {
            out = out.child(meta);
        }
        out
    }

    fn new_playlist(&mut self, w: &mut Window, cx: &mut Cx) {
        let ids = if self.drawer == "queue" {
            self.music
                .as_ref()
                .unwrap()
                .queue
                .iter()
                .filter_map(|v| v["id"].as_str())
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        self.editor("playlist", "Новый плейлист", json!({"_ids":ids}), w, cx)
    }
}
