use super::*;
use crate::fullscreen::FS_STYLES;
use crate::lyrics::word_progress;
use player::QUALITY;

fn section(p: skin::Paint) -> Div {
    col()
        .w_full()
        .gap_3()
        .p_3()
        .rounded(px(12.))
        .bg(p.card)
        .border_1()
        .border_color(p.line)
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

fn meta_is_numeric(key: &str) -> bool {
    matches!(
        key,
        "year" | "suffix" | "bitRate" | "sampleRate" | "bitDepth" | "channels" | "playCount"
    )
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
            .py_2()
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |s| s.bg(p.raised))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .text_color(p.dim)
                    .child(icon(glyph, 16.))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(text(label.to_owned(), 13., p.fg))
                            .when(!sub.is_empty(), |c| {
                                c.child(text(sub.to_owned(), 12., p.dim))
                            }),
                    ),
            )
            .child(toggle_switch(on, p))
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
            .h(px(36.))
            .px_2()
            .gap_2()
            .justify_between()
            .rounded(px(8.))
            .cursor_pointer()
            .bg(if chosen {
                p.raised
            } else {
                transparent_black()
            })
            .hover(move |s| s.bg(p.raised))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .text_color(if chosen { p.accent } else { p.dim })
                    .child(icon(glyph, 16.))
                    .child(text(label.to_owned(), 13., p.fg)),
            )
            .when(!trailing.is_empty(), |r| {
                r.child(div().text_color(p.muted).child(icon(trailing, 16.)))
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
        let norm = ((cur - 0.40) / (0.98 - 0.40)).clamp(0., 1.);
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
                let val = ((0.40 + frac * (0.98 - 0.40)) * 100.0).round() / 100.0;
                s.prefs["opacity"] = json!(val);
                s.persist();
                s.restyle(w, cx);
                cx.notify();
            };

        row()
            .on_children_prepainted(move |r, _, _| {
                if let Some(b) = r.first() {
                    capture.set(*b);
                }
            })
            .id("orbit-opacity-slider")
            .w_full()
            .h(px(16.))
            .cursor_pointer()
            .child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(p.fg.opacity(0.14))
                    .relative()
                    .child(div().h_full().rounded_full().bg(p.accent).w(relative(norm)))
                    .child(
                        div()
                            .absolute()
                            .top(px(-4.))
                            .left(relative(norm))
                            .ml(px(-6.))
                            .size(px(12.))
                            .rounded_full()
                            .bg(p.fg)
                            .border_2()
                            .border_color(p.accent),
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
            .p_1()
            .gap_1()
            .rounded(px(12.))
            .bg(p.base)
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
                .h(px(32.))
                .text_size(px(12.))
                .flex_1()
                .px_1(),
            )
        }
        out = out.child(
            section(p)
                .child(medium("Раскладка", 13., p.fg))
                .child(layouts),
        );

        // 2. Orbit translucency controls (only in Orbit)
        if self.layout() == 2 {
            let transparent = self.transparent();
            let frost = self.frost();
            let pct = (self.opacity() * 100.0).round() as u32;
            let status = if !transparent {
                "Выкл"
            } else if frost {
                "Размытие"
            } else {
                "Чистая"
            };
            let mut glass_sec = section(p)
                .child(
                    row()
                        .justify_between()
                        .child(medium("Прозрачность", 13., p.fg))
                        .child(mono(status, 12., p.muted, cx)),
                )
                .child(self.toggle_row(
                    cx,
                    "orbit-transparent",
                    "eye",
                    "Прозрачный фон",
                    "Полупрозрачное окно и панели",
                    transparent,
                    |s, w, cx| {
                        s.prefs["transparent"] = json!(!s.transparent());
                        s.persist();
                        s.restyle(w, cx);
                    },
                ));

            if transparent {
                let mut presets = row().w_full().gap_1();
                for (i, percent) in [56, 72, 84, 92].into_iter().enumerate() {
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
                        .h(px(28.))
                        .px_1()
                        .text_size(px(12.))
                        .font_family(Theme::global(cx).mono_font_family.clone())
                        .flex_1(),
                    )
                }

                let sub_controls = col()
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(p.line)
                    .child(self.toggle_row(
                        cx,
                        "orbit-frost",
                        "sliders-horizontal",
                        "Размытие композитора",
                        "Размытие фона средствами системы",
                        frost,
                        |s, w, cx| {
                            s.prefs["frost"] = json!(!s.frost());
                            s.persist();
                            s.restyle(w, cx);
                        },
                    ))
                    .child(
                        col()
                            .gap_2()
                            .px_2()
                            .child(
                                row()
                                    .justify_between()
                                    .child(text("Плотность фона", 12., p.dim))
                                    .child(mono(format!("{pct}%"), 12., p.fg, cx)),
                            )
                            .child(self.opacity_slider(cx))
                            .child(presets),
                    );
                glass_sec = glass_sec.child(sub_controls);
            }
            out = out.child(glass_sec);
        }

        // 3. Fullscreen view style
        let mut fs_pills = row()
            .w_full()
            .p_1()
            .gap_1()
            .rounded(px(12.))
            .bg(p.base)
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
                .h(px(32.))
                .text_size(px(12.))
                .flex_1()
                .px_1(),
            );
        }
        out = out.child(
            section(p)
                .child(medium("Полноэкранный режим", 13., p.fg))
                .child(text("Стиль экрана", 12., p.dim))
                .child(fs_pills)
                .child(self.toggle_row(
                    cx,
                    "fs-window-toggle",
                    "maximize-2",
                    "На весь экран при открытии",
                    "Разворачивать окно по клавише V или F11",
                    self.fs_window(),
                    |s, _, _| {
                        s.prefs["fs_window"] = json!(!s.fs_window());
                        s.persist();
                    },
                )),
        );

        // 4. Color schemes (18 palettes in 9 two-column rows)
        let mut scheme_rows = col().w_full().gap_2();
        for (row_idx, pair) in COLORS.chunks(2).enumerate() {
            let mut r = row().w_full().gap_2();
            for (col_idx, (name, _)) in pair.iter().enumerate() {
                let i = row_idx * 2 + col_idx;
                let active = i == self.scheme() && self.prefs["custom"].is_null();
                let c = skin::palette(i, self.light);
                let mut dots = row().gap_1();
                for color in [c[0], c[2], c[5], c[3]] {
                    dots = dots.child(
                        div()
                            .size(px(12.))
                            .rounded_full()
                            .bg(rgb(color))
                            .border_1()
                            .border_color(p.line),
                    )
                }
                let tile = col()
                    .id(("color", i))
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .p_2()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .bg(if active { p.raised } else { p.base })
                    .border_1()
                    .border_color(if active { p.accent } else { p.line })
                    .hover(move |s| s.border_color(p.accent))
                    .child(
                        row()
                            .justify_between()
                            .h(px(16.))
                            .child(dots)
                            .when(active, |r| r.text_color(p.accent).child(icon("check", 16.))),
                    )
                    .child(text(*name, 12., if active { p.fg } else { p.dim }))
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
                .child(medium("Цветовая схема", 13., p.fg))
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
                            .bg(p.base)
                            .border_1()
                            .border_color(p.line)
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
                            .bg(p.base)
                            .border_1()
                            .border_color(p.line)
                            .text_size(px(12.)),
                        ),
                ),
        );

        // 5. Interface & Lyrics toggles
        out = out.child(
            section(p)
                .child(medium("Интерфейс и тексты", 13., p.fg))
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
                    "album-tint",
                    "sun",
                    "Оттенок обложки",
                    "Фон полноэкранного плеера в тон обложки",
                    self.album_tint(),
                    |s, w, cx| {
                        let next = !s.album_tint();
                        s.prefs["album_tint"] = json!(next);
                        s.prefs["glow"] = json!(next);
                        s.persist();
                        s.restyle(w, cx);
                    },
                ))
                .child(self.toggle_row(
                    cx,
                    "online-lyrics",
                    "globe",
                    "Онлайн-поиск текстов",
                    "Резервный поиск в LRCLIB, NetEase и lyrics.ovh",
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
            let mut q = div().flex().flex_wrap().gap_1();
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
                    .px_2()
                    .text_size(px(12.)),
                )
            }
            let mut g = row()
                .w_full()
                .p_1()
                .gap_1()
                .rounded(px(12.))
                .bg(p.base)
                .border_1()
                .border_color(p.line);
            for (i, (name, key)) in [("Выкл", ""), ("Трек", "track"), ("Альбом", "album")]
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
                    .h(px(32.))
                    .text_size(px(12.))
                    .flex_1(),
                )
            }

            out = out.child(
                section(p)
                    .child(medium("Воспроизведение", 13., p.fg))
                    .child(text("Формат потока", 12., p.dim))
                    .child(q)
                    .child(text("ReplayGain", 12., p.dim))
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

            let api = self.api.as_ref().unwrap();
            let mut account = section(p).child(medium("Интеграции и справка", 13., p.fg));
            if api.has_native() {
                account = account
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
                    ));
            }
            account = account.child(self.nav_row(
                cx,
                "keys",
                "keyboard",
                "Горячие клавиши",
                false,
                "chevron-right",
                |s, w, cx| s.panel("keys", w, cx),
            ));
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
            let danger_fg = hsla(355. / 360., 0.72, 0.62, 1.0);
            let danger_bg = hsla(355. / 360., 0.70, 0.50, 0.14);
            account = account.child(
                div().pt_2().border_t_1().border_color(p.line).child(
                    row()
                        .id("logout")
                        .w_full()
                        .h(px(36.))
                        .px_2()
                        .gap_3()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .text_color(danger_fg)
                        .hover(move |s| s.bg(danger_bg))
                        .child(icon("log-out", 16.))
                        .child(text("Выйти из аккаунта", 13., danger_fg))
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.logout(w, cx);
                            cx.notify()
                        })),
                ),
            );
            out = out.child(account);
        }
        out
    }

    pub fn draw_panel(&self, hide: bool, _: &mut Window, cx: &mut Cx) -> Div {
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
            let mut list = section(p).gap_2();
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
                        .child(keycap(key, p, cx)),
                )
            }
            body = body.child(list);
        } else if k == "settings" {
            body = self.settings(cx)
        } else if k == "queue" || k == "lyrics" {
            let m = self.music.as_ref().unwrap();
            let tabs = row()
                .w_full()
                .p_1()
                .gap_1()
                .rounded(px(12.))
                .bg(p.card)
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
                    .h(px(32.))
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
                    .h(px(32.))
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
                            .text_color(p.muted)
                            .child(icon("list-music", 32.))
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
                    let mut qlist = col().gap_1();
                    for (i, t) in m.queue.iter().enumerate() {
                        let active = m.index == i;
                        let playing = active && m.active && !m.paused;
                        qlist = qlist.child(
                            row()
                                .id(("q", i))
                                .w_full()
                                .gap_2()
                                .px_2()
                                .py_2()
                                .rounded(px(8.))
                                .cursor_pointer()
                                .when(active, |r| r.bg(p.raised).border_1().border_color(p.line))
                                .hover(move |r| r.bg(p.card))
                                .child(div().relative().child(self.art(t, 36., cx)).when(
                                    active,
                                    |d| {
                                        d.child(
                                            row()
                                                .absolute()
                                                .inset_0()
                                                .justify_center()
                                                .rounded(px(8.))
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
                                        .child(medium(
                                            name(t).to_owned(),
                                            13.,
                                            if active { p.accent } else { p.fg },
                                        ))
                                        .child(text(field(t, "artist").to_owned(), 12., p.dim)),
                                )
                                .child(
                                    btn(cx, ("up", i), "arrow-up", "", false, move |s, _, _| {
                                        s.music.as_mut().unwrap().swap(i, i.saturating_sub(1))
                                    })
                                    .size(px(28.))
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
                                    .size(px(28.))
                                    .px_0(),
                                )
                                .child(
                                    btn(cx, ("del", i), "x", "", false, move |s, _, _| {
                                        s.music.as_mut().unwrap().remove(i)
                                    })
                                    .size(px(28.))
                                    .px_0(),
                                )
                                .on_click(cx.listener(move |s, _, _, cx| s.play(i, cx))),
                        )
                    }
                    body = body.child(qlist);
                }
            } else {
                let pos = (m.position + self.lyrics_offset).max(0.0);
                let current = self.lyrics.active_index(pos);
                let mut meta_bar = row().w_full().justify_between().items_center().gap_2();
                if !self.lyrics.source.is_empty() {
                    meta_bar = meta_bar.child(mono(self.lyrics.source.clone(), 12., p.muted, cx));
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
                                .size(px(28.))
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
                                .h(px(28.))
                                .px_2()
                                .text_size(px(12.))
                                .font_family(Theme::global(cx).mono_font_family.clone()),
                            )
                            .child(
                                btn(cx, "dr-sync-p", "", "+", false, |s, _, _| {
                                    s.lyrics_offset = (s.lyrics_offset + 0.25).clamp(-10., 10.)
                                })
                                .size(px(28.))
                                .px_0()
                                .text_size(px(12.)),
                            )
                        })
                        .child(
                            btn(cx, "dr-fullscreen", "maximize-2", "", false, |s, w, cx| {
                                s.enter_fullscreen(w, cx)
                            })
                            .size(px(28.))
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
                        .child(self.skeleton_line("dr-sk-1", 0.85, 16., p.card))
                        .child(self.skeleton_line("dr-sk-2", 0.65, 16., p.card))
                        .child(self.skeleton_line("dr-sk-3", 0.90, 16., p.card))
                        .child(self.skeleton_line("dr-sk-4", 0.55, 16., p.card));
                } else if self.lyrics.is_empty() {
                    body = body.child(
                        col()
                            .items_center()
                            .py_8()
                            .gap_2()
                            .text_color(p.muted)
                            .child(icon("file-text", 32.))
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
                    let mut lines_box = col().gap_2();
                    for (i, line) in self.lyrics.lines.iter().enumerate() {
                        if line.text.trim().is_empty() {
                            lines_box = lines_box.child(div().h_2());
                            continue;
                        }
                        let is_active = current == Some(i);
                        let at = line.start;
                        let mut row_el = div()
                            .id(("line", i))
                            .px_3()
                            .py_1()
                            .rounded(px(8.))
                            .when(at.is_some(), |d| d.cursor_pointer())
                            .when(is_active, |d| {
                                d.bg(p.raised).border_l_2().border_color(p.accent)
                            })
                            .hover(move |s| if at.is_some() { s.bg(p.card) } else { s });

                        if is_active && !line.words.is_empty() {
                            let line_end = self.lyrics.line_end(i);
                            let mut wrow = div()
                                .flex()
                                .flex_wrap()
                                .text_size(px(16.))
                                .font_weight(FontWeight::SEMIBOLD);
                            for (wi, wt) in line.words.iter().enumerate() {
                                let next_s = line.words.get(wi + 1).map(|nw| nw.start);
                                let wp = word_progress(wt, next_s, line_end, pos);
                                let col_c = if wp >= 1.0 {
                                    p.fg
                                } else if wp > 0.0 {
                                    p.accent
                                } else {
                                    p.muted
                                };
                                wrow = wrow.child(div().text_color(col_c).child(wt.text.clone()));
                            }
                            row_el = row_el.child(wrow);
                        } else {
                            row_el = row_el
                                .text_size(px(if is_active { 16. } else { 14. }))
                                .font_weight(if is_active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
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
                        .font_family(Theme::global(cx).mono_font_family.clone())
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

        let shell = col()
            .flex_shrink_0()
            .relative()
            .overflow_hidden()
            .child(
                row()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(p.line)
                    .justify_between()
                    .child(semibold(title.to_string(), 16., p.fg))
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
            island(shell.m_3().ml_0(), p, 16.)
        } else {
            shell.bg(p.nav).border_l_1().border_color(p.line)
        }
    }
}

impl Deck {
    pub fn summary(&self, width: f32, cx: &Cx) -> Div {
        let p = paint(cx);
        let kind = self.route.split('?').next().unwrap();
        let (key, star, kind_label) = match kind {
            "getArtist" => ("artist", "artistId", "Артист"),
            "getPlaylist" => ("playlist", "", "Плейлист"),
            _ => ("album", "albumId", "Альбом"),
        };
        let v = &self.data[key];
        let id = v["id"].clone();
        let artist = field(v, "artist");
        let title = {
            let n = name(v);
            if n.is_empty() || n == "—" {
                self.title.clone()
            } else {
                n.to_owned()
            }
        };
        let count = self.tracks.len();
        let duration = self
            .tracks
            .iter()
            .filter_map(|t| t["duration"].as_f64())
            .sum::<f64>();
        let year = v["year"].as_u64();

        // Inline metadata line: Artist · Year · N треков · 1:25:34
        let mut meta = row().gap_2().flex_wrap().items_center();
        let mut has_prev = false;
        if !artist.is_empty() {
            let a = artist.to_owned();
            let artist_id = encode(field(v, "artistId"));
            meta = meta.child(
                div()
                    .id("artist")
                    .cursor_pointer()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.fg)
                    .hover(move |s| s.text_color(p.accent))
                    .child(artist.to_owned())
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.go(&a, &format!("getArtist?id={artist_id}"), cx);
                        cx.notify()
                    })),
            );
            has_prev = true;
        }
        if let Some(y) = year.filter(|&y| y > 0) {
            if has_prev {
                meta = meta.child(text("·", 13., p.muted));
            }
            meta = meta.child(mono(y.to_string(), 13., p.dim, cx));
            has_prev = true;
        }
        if count > 0 {
            if has_prev {
                meta = meta.child(text("·", 13., p.muted));
            }
            meta = meta.child(mono(
                format!(
                    "{} · {}",
                    plural_ru(count as u64, "трек", "трека", "треков"),
                    time(duration)
                ),
                13.,
                p.muted,
                cx,
            ));
        }

        // Unified action bar: Play + Queue + Shuffle | Favorite / Rating / Playlist / Info
        let mut actions = row().gap_2().mt_2().flex_wrap().items_center();
        if !self.tracks.is_empty() {
            let tr = self.tracks.clone();
            actions = actions.child(primary_btn(
                cx,
                "listen",
                "play",
                "Слушать",
                move |s, _, cx| s.play_list(&tr, 0, cx),
            ));
            let tr = self.tracks.clone();
            actions = actions.child(
                btn(
                    cx,
                    "enqueue",
                    "list-plus",
                    if width > 560. {
                        "В очередь"
                    } else {
                        ""
                    },
                    false,
                    move |s, _, _| s.enqueue(&tr, false),
                )
                .h(px(36.))
                .bg(p.card)
                .border_1()
                .border_color(p.line),
            );
            actions = actions.child(
                btn(
                    cx,
                    "mix-page",
                    "shuffle",
                    if width > 680. {
                        "Перемешать"
                    } else {
                        ""
                    },
                    false,
                    |s, _, cx| {
                        let mut a = s.tracks.as_ref().clone();
                        for i in (1..a.len()).rev() {
                            a.swap(i, player::random(i + 1))
                        }
                        s.play_list(&a, 0, cx)
                    },
                )
                .h(px(36.))
                .bg(p.card)
                .border_1()
                .border_color(p.line),
            );
            actions = actions.child(div().w(px(1.)).h(px(20.)).bg(p.line).mx_1());
        }
        if !star.is_empty() {
            let fav = v["starred"] != false && !v["starred"].is_null();
            actions = actions.child(
                btn(cx, "favorite", "heart", "", fav, move |s, _, cx| {
                    s.post(if fav { "unstar" } else { "star" }, json!({(star):id}), cx);
                    s.data[key]["starred"] = json!(!fav)
                })
                .size(px(36.))
                .px_0(),
            );
            if key == "artist" {
                let id = encode(field(v, "id"));
                actions = actions.child(
                    btn(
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
                    )
                    .h(px(36.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.line),
                )
            }
            if key == "album" {
                let id = v["id"].clone();
                let mut stars = row();
                for n in 1..=5 {
                    let id = id.clone();
                    let cur = v["userRating"].as_u64().unwrap_or(0);
                    stars = stars.child(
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
                        .size(px(28.))
                        .px_0(),
                    )
                }
                actions = actions.child(stars);
            }
        }
        if key == "playlist" {
            actions = actions
                .child(
                    btn(cx, "rename", "pencil", "", false, |s, w, cx| {
                        s.editor(
                            "playlist",
                            "Изменить плейлист",
                            s.data["playlist"].clone(),
                            w,
                            cx,
                        )
                    })
                    .size(px(36.))
                    .px_0(),
                )
                .child(
                    btn(cx, "remove", "trash-2", "", false, |s, w, cx| {
                        let v = s.data["playlist"].clone();
                        s.confirm_delete(
                            format!("playlist/{}", encode(field(&v, "id"))),
                            name(&v),
                            w,
                            cx,
                        )
                    })
                    .size(px(36.))
                    .px_0(),
                )
        }
        actions = actions.child(
            btn(cx, "detail-info", "info", "", false, move |s, w, cx| {
                s.detail = s.data[key].clone();
                s.panel("info", w, cx)
            })
            .size(px(36.))
            .px_0(),
        );

        let art_n = if width > 640. { 160. } else { 112. };
        let pic = self
            .art_styled(v, art_n, key == "artist", cx)
            .id("expand")
            .cursor_pointer()
            .when(!p.dark, |d| {
                d.shadow(vec![BoxShadow {
                    color: black().opacity(0.08),
                    offset: point(px(0.), px(6.)),
                    blur_radius: px(16.),
                    spread_radius: px(0.),
                    inset: false,
                }])
            })
            .on_click(cx.listener(move |s, _, w, cx| {
                s.detail = s.data[key].clone();
                s.panel("cover", w, cx)
            }));

        let info = col()
            .min_w_0()
            .flex_1()
            .gap_2()
            .child(text(kind_label, 12., p.muted))
            .child(semibold(title, if width > 680. { 28. } else { 24. }, p.fg))
            .child(meta)
            .child(actions);

        row()
            .w_full()
            .gap(px(if width > 640. { 24. } else { 16. }))
            .pb_6()
            .border_b_1()
            .border_color(p.line)
            .items_end()
            .flex_shrink_0()
            .child(pic)
            .child(info)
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
                    .child(self.art(t, 288., cx)),
            )
            .child(
                col()
                    .gap_1()
                    .child(semibold(name(t).to_owned(), 16., p.fg))
                    .child(text(field(t, "artist").to_owned(), 13., p.dim)),
            );
        if self.drawer == "track" || self.drawer == "info" && !self.route.starts_with("getArtist") {
            out = out.child(self.file_actions(cx))
        }
        if self.drawer == "track" {
            let mut acts = section(p)
                .gap_1()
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
                stars = stars.child(
                    btn(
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
                    )
                    .size(px(28.))
                    .px_0(),
                )
            }
            acts = acts.child(stars);
            for (k, glyph, label, what) in [
                ("albumId", "disc-3", "К альбому", "getAlbum"),
                ("artistId", "mic-2", "К артисту", "getArtist"),
                ("id", "radio", "Похожие треки", "getSimilarSongs2"),
            ] {
                let id = encode(field(t, k));
                if !id.is_empty() {
                    acts = acts.child(self.nav_row(
                        cx,
                        k,
                        glyph,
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
        let mut meta = section(p).gap_2();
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
                let val_str = meta_value(k, &t[k]);
                let val_el = div()
                    .flex_1()
                    .min_w_0()
                    .text_right()
                    .text_size(px(12.))
                    .text_color(p.fg)
                    .when(meta_is_numeric(k), |d| {
                        d.font_family(Theme::global(cx).mono_font_family.clone())
                    })
                    .truncate()
                    .child(val_str);
                meta = meta.child(
                    row()
                        .justify_between()
                        .gap_3()
                        .child(text(meta_label(k), 12., p.dim))
                        .child(val_el),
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
