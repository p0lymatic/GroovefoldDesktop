use super::*;
use crate::lyrics::word_progress;

pub const FS_STYLES: [&str; 4] = ["Авто", "Apple Music", "Spotify", "Orbit"];

fn tint_backdrop(accent: Hsla, dark: bool) -> (Hsla, Hsla, Hsla) {
    let h = accent.h;
    let s = accent.s.clamp(0.45, 0.78);
    if dark {
        (
            hsla(h, s, 0.22, 1.0),
            hsla(
                (h + 0.04).rem_euclid(1.0),
                (s * 0.85).clamp(0.32, 0.72),
                0.12,
                1.0,
            ),
            hsla(
                (h - 0.05).rem_euclid(1.0),
                (s * 0.9).clamp(0.4, 0.82),
                0.34,
                0.42,
            ),
        )
    } else {
        (
            hsla(h, s, 0.26, 1.0),
            hsla(
                (h + 0.04).rem_euclid(1.0),
                (s * 0.85).clamp(0.35, 0.72),
                0.14,
                1.0,
            ),
            hsla(
                (h - 0.05).rem_euclid(1.0),
                (s * 0.9).clamp(0.4, 0.82),
                0.38,
                0.40,
            ),
        )
    }
}

fn remaining_time(pos: f64, dur: f64) -> String {
    let rem = (dur - pos).max(0.0);
    format!("-{}", time(rem))
}

fn interlude_dots(progress: f32, color: Hsla, reduce_motion: bool) -> Div {
    let mut dots = row().gap(px(9.)).py_2().items_center();
    for i in 0..3 {
        let seg = ((progress * 3.0) - i as f32).clamp(0.0, 1.0);
        let alpha = 0.26 + seg * 0.74;
        let size_px = if reduce_motion { 9.5 } else { 9.0 + seg * 2.2 };
        let dot = div()
            .size(px(size_px))
            .rounded_full()
            .bg(color.opacity(alpha));
        dots = dots.child(dot);
    }
    dots
}

impl Deck {
    fn fs_style_switcher(&self, active_style: usize, light_on_dark: bool, cx: &Cx) -> Div {
        let p = paint(cx);
        let fg = if light_on_dark { white() } else { p.fg };
        let bg_track = if light_on_dark {
            black().opacity(0.24)
        } else {
            p.card.opacity(0.65)
        };
        let mut pills = row()
            .p(px(3.))
            .gap(px(2.))
            .rounded_full()
            .bg(bg_track)
            .border_1()
            .border_color(fg.opacity(0.12));
        for (i, label) in ["Apple", "Spotify", "Orbit"].into_iter().enumerate() {
            let chosen = active_style == i;
            pills = pills.child(
                row()
                    .id(("fs-switch", i))
                    .h(px(24.))
                    .px(px(10.))
                    .rounded_full()
                    .cursor_pointer()
                    .text_size(px(11.))
                    .font_weight(if chosen {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if chosen {
                        if light_on_dark {
                            rgb(0x111216).into()
                        } else {
                            p.on
                        }
                    } else {
                        fg.opacity(0.72)
                    })
                    .bg(if chosen {
                        if light_on_dark {
                            white().opacity(0.92)
                        } else {
                            p.accent
                        }
                    } else {
                        transparent_black()
                    })
                    .hover(move |s| {
                        if chosen {
                            s
                        } else {
                            s.bg(fg.opacity(0.12)).text_color(fg)
                        }
                    })
                    .child(label)
                    .on_mouse_down(MouseButton::Left, |_, w, cx| {
                        w.prevent_default();
                        cx.stop_propagation()
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.prefs["fs_style"] = json!(i + 1);
                        s.persist();
                        cx.notify()
                    })),
            );
        }
        pills
    }

    fn fs_sync_controls(&self, light_on_dark: bool, cx: &Cx) -> Div {
        let p = paint(cx);
        let fg = if light_on_dark { white() } else { p.fg };
        let dim = if light_on_dark {
            white().opacity(0.68)
        } else {
            p.dim
        };
        let pill_bg = if light_on_dark {
            white().opacity(0.10)
        } else {
            p.card.opacity(0.65)
        };
        let mut bar = row().gap_2().items_center();
        if !self.lyrics.source.is_empty() {
            bar = bar.child(
                row()
                    .h(px(24.))
                    .px(px(9.))
                    .rounded_full()
                    .bg(pill_bg)
                    .border_1()
                    .border_color(fg.opacity(0.12))
                    .gap(px(5.))
                    .text_size(px(11.))
                    .text_color(dim)
                    .when(self.lyrics.enhanced, |r| {
                        r.child(div().size(px(6.)).rounded_full().bg(p.accent))
                    })
                    .child(self.lyrics.source.clone()),
            );
        }
        if self.lyrics.synced {
            let offset_label = if self.lyrics_offset.abs() < 0.01 {
                "0.0s".to_string()
            } else {
                format!("{:+.2}s", self.lyrics_offset)
            };
            let nudge = |id: &'static str, lbl: &'static str, delta: f64| {
                row()
                    .id(id)
                    .h(px(24.))
                    .px(px(7.))
                    .rounded_full()
                    .cursor_pointer()
                    .text_size(px(11.))
                    .text_color(dim)
                    .hover(move |s| s.bg(fg.opacity(0.14)).text_color(fg))
                    .child(lbl)
                    .on_mouse_down(MouseButton::Left, |_, w, cx| {
                        w.prevent_default();
                        cx.stop_propagation()
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if delta == 0.0 {
                            s.lyrics_offset = 0.0;
                        } else {
                            s.lyrics_offset = (s.lyrics_offset + delta).clamp(-10.0, 10.0);
                        }
                        s.lyrics_manual_at = None;
                        s.scroll_lyrics_to_active();
                        cx.notify()
                    }))
            };
            bar = bar.child(
                row()
                    .rounded_full()
                    .bg(pill_bg)
                    .border_1()
                    .border_color(fg.opacity(0.12))
                    .px(px(2.))
                    .child(nudge("fs-sync-minus", "−0.25", -0.25))
                    .child(nudge("fs-sync-reset", "", 0.0).child(offset_label))
                    .child(nudge("fs-sync-plus", "+0.25", 0.25)),
            );
        }
        bar
    }

    /// Renders synced / ELRC / plain lyrics stream cleanly for Apple, Spotify, or Orbit fullscreen.
    fn fs_lyrics_stream(
        &self,
        style: usize, // 0 = Apple, 1 = Spotify, 2 = Orbit
        ambient: Hsla,
        cx: &Cx,
    ) -> AnyElement {
        let p = paint(cx);
        let m = self.music.as_ref().unwrap();
        let pos = (m.position + self.lyrics_offset).max(0.0);
        let active = self.lyrics.active_index(pos);
        let interlude = self.lyrics.interlude(pos);
        let light_on_dark = style != 2 || p.dark;
        let base_fg = if style == 2 { p.fg } else { white() };
        let accent = if style == 2 { ambient } else { white() };
        let font_px = match style {
            0 => 29.,
            1 => 32.,
            _ => 25.,
        };

        if self.lyrics_loading {
            return col()
                .flex_1()
                .justify_center()
                .gap_4()
                .px_2()
                .child(self.skeleton_line("fs-sk-1", 0.72, 26., base_fg.opacity(0.14)))
                .child(self.skeleton_line("fs-sk-2", 0.56, 26., base_fg.opacity(0.11)))
                .child(self.skeleton_line("fs-sk-3", 0.80, 26., base_fg.opacity(0.09)))
                .child(self.skeleton_line("fs-sk-4", 0.48, 26., base_fg.opacity(0.07)))
                .into_any_element();
        }

        if self.lyrics.is_empty() {
            return col()
                .flex_1()
                .justify_center()
                .items_center()
                .gap_3()
                .text_color(base_fg.opacity(0.55))
                .child(icon("file-text", 36.))
                .child(bold("Текст песни не найден", 18., base_fg.opacity(0.82)))
                .child(text(
                    if self.online_lyrics() {
                        "Проверены Navidrome, LRCLIB и онлайн-базы"
                    } else {
                        "Включите онлайн-поиск текстов в настройках"
                    },
                    13.,
                    base_fg.opacity(0.52),
                ))
                .child(
                    row()
                        .id("fs-retry-lyrics")
                        .mt_2()
                        .h(px(34.))
                        .px_4()
                        .gap_2()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(base_fg.opacity(0.12))
                        .border_1()
                        .border_color(base_fg.opacity(0.16))
                        .text_color(base_fg)
                        .text_size(px(13.))
                        .hover(move |s| s.bg(base_fg.opacity(0.20)))
                        .child(icon("refresh-cw", 14.))
                        .child("Повторить поиск")
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(id) = s
                                .music
                                .as_ref()
                                .and_then(player::Music::current)
                                .map(|c| field(c, "id").to_owned())
                            {
                                s.lyrics_cache.remove(&id);
                                s.lyrics_for.clear();
                                s.load_lyrics(cx);
                                cx.notify();
                            }
                        })),
                )
                .into_any_element();
        }

        let mut list = col()
            .id(("fs-lyrics-scroll", style))
            .track_scroll(&self.lyrics_scroll)
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .pt(px(if style == 1 { 42. } else { 56. }))
            .pb(px(140.))
            .gap(px(if style == 1 { 16. } else { 20. }))
            .on_scroll(cx.listener(|s, _, _, _| {
                s.lyrics_manual_at = Some(Instant::now());
            }));

        for (i, line) in self.lyrics.lines.iter().enumerate() {
            let is_active = active == Some(i);
            let is_past = active.is_some_and(|a| i < a);
            let distance = active
                .map(|a| (i as isize - a as isize).unsigned_abs())
                .unwrap_or(0);
            let seek_at = line.start;
            let show_interlude_before = i == 0 && interlude.is_some() && active.is_none();

            // Instrumental empty line in middle of song
            if line.text.trim().is_empty() {
                if is_active && let Some(prog) = interlude {
                    list = list.child(div().id(("fs-line", i)).py_1().child(interlude_dots(
                        prog,
                        accent,
                        self.reduce_motion(),
                    )));
                } else {
                    list = list.child(div().id(("fs-line", i)).h(px(8.)));
                }
                continue;
            }

            let line_alpha = if !self.lyrics.synced {
                0.86
            } else if is_active {
                1.0
            } else if style == 1 {
                // Spotify: past lines muted, upcoming lines bright and readable
                if is_past {
                    0.36
                } else {
                    (0.78 - (distance.min(5) as f32 * 0.04)).max(0.56)
                }
            } else if style == 0 {
                // Apple Music: soft fade away from active line
                if is_past {
                    0.28
                } else {
                    (0.42 - (distance.min(5) as f32 * 0.045)).max(0.20)
                }
            } else {
                // Orbit glass: clear hierarchy
                if is_past {
                    0.32
                } else {
                    (0.52 - (distance.min(5) as f32 * 0.04)).max(0.28)
                }
            };

            let mut item = col()
                .id(("fs-line", i))
                .w_full()
                .gap_2()
                .rounded_lg()
                .px(px(if style == 2 { 14. } else { 6. }))
                .py(px(4.))
                .when(seek_at.is_some(), |d| d.cursor_pointer())
                .when(style == 2 && is_active, |d| {
                    d.bg(ambient.opacity(if p.dark { 0.14 } else { 0.12 }))
                        .border_l_2()
                        .border_color(ambient)
                })
                .hover(move |s| {
                    if seek_at.is_some() {
                        let s = s.text_color(base_fg);
                        if style == 1 {
                            s.underline()
                        } else {
                            s.bg(base_fg.opacity(if light_on_dark { 0.07 } else { 0.05 }))
                        }
                    } else {
                        s
                    }
                });

            if show_interlude_before && let Some(prog) = interlude {
                item = item.child(interlude_dots(prog, accent, self.reduce_motion()));
            }

            if is_active && !line.words.is_empty() {
                // Enhanced LRC word-by-word karaoke illumination!
                let line_end = self.lyrics.line_end(i);
                let mut words_row = div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .w_full()
                    .text_size(px(font_px))
                    .line_height(px(font_px * 1.28))
                    .font_weight(FontWeight::BOLD);
                for (wi, w_tok) in line.words.iter().enumerate() {
                    let next_start = line.words.get(wi + 1).map(|nw| nw.start);
                    let wp = word_progress(w_tok, next_start, line_end, pos);
                    let active_word = wp > 0.0 && wp < 1.0;
                    let sung = wp >= 1.0;
                    let w_alpha = if sung {
                        1.0
                    } else if active_word {
                        0.48 + wp * 0.52
                    } else {
                        0.36
                    };
                    let word_color = if style == 2 && (sung || active_word) {
                        if active_word { ambient } else { base_fg }
                    } else {
                        base_fg.opacity(w_alpha)
                    };
                    let lift = if self.reduce_motion() {
                        0.0
                    } else if active_word {
                        -1.5 * (wp * std::f32::consts::PI).sin()
                    } else {
                        0.0
                    };
                    words_row = words_row.child(
                        div()
                            .relative()
                            .top(px(lift))
                            .text_color(word_color)
                            .child(w_tok.text.clone()),
                    );
                }
                item = item.child(words_row);
            } else {
                let text_color = if style == 2 && is_active {
                    base_fg
                } else {
                    base_fg.opacity(line_alpha)
                };
                item = item.child(
                    div()
                        .w_full()
                        .text_size(px(if is_active && style == 0 {
                            font_px + 2.
                        } else {
                            font_px
                        }))
                        .line_height(px(font_px * 1.28))
                        .font_weight(FontWeight::BOLD)
                        .text_color(text_color)
                        .child(line.text.clone()),
                );
            }

            // Show trailing interlude dots if we finished this line and a long gap follows
            if is_active
                && let Some(prog) = interlude
                && line.end.is_some_and(|e| pos > e + 0.4)
            {
                item = item.child(interlude_dots(prog, accent, self.reduce_motion()));
            }

            if let Some(t) = seek_at {
                item = item.on_click(cx.listener(move |s, _, _, cx| {
                    s.lyrics_manual_at = None;
                    s.music
                        .as_ref()
                        .unwrap()
                        .seek((t - s.lyrics_offset).max(0.0));
                    cx.notify();
                }));
            }
            list = list.child(item);
        }

        list.into_any_element()
    }

    fn fs_queue_list(&self, light_on_dark: bool, accent: Hsla, cx: &Cx) -> AnyElement {
        let p = paint(cx);
        let m = self.music.as_ref().unwrap();
        let fg = if light_on_dark { white() } else { p.fg };
        let dim = if light_on_dark {
            white().opacity(0.62)
        } else {
            p.dim
        };
        let mut list = col()
            .id("fs-queue-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .py_2()
            .gap_1();
        if m.queue.is_empty() {
            return list
                .child(text("Очередь пуста", 14., dim).p_4())
                .into_any_element();
        }
        for (i, t) in m.queue.iter().enumerate() {
            let active = m.index == i;
            let playing = active && m.active && !m.paused;
            list = list.child(
                row()
                    .id(("fs-q", i))
                    .w_full()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(10.))
                    .cursor_pointer()
                    .when(active, |r| {
                        r.bg(accent.opacity(0.20))
                            .border_1()
                            .border_color(accent.opacity(0.32))
                    })
                    .hover(move |r| r.bg(fg.opacity(0.10)))
                    .child(
                        row()
                            .w(px(22.))
                            .justify_center()
                            .flex_shrink_0()
                            .child(if active {
                                equalizer(("fs-q-eq", i), playing, accent, self.reduce_motion())
                                    .into_any_element()
                            } else {
                                text(format!("{:02}", i + 1), 12., dim).into_any_element()
                            }),
                    )
                    .child(self.art(t, 38., cx))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(bold(
                                name(t).to_owned(),
                                14.,
                                if active { accent } else { fg },
                            ))
                            .child(text(field(t, "artist").to_owned(), 12., dim)),
                    )
                    .child(row().w(px(40.)).justify_end().child(text(
                        time(t["duration"].as_f64().unwrap_or_default()),
                        12.,
                        dim,
                    )))
                    .on_click(cx.listener(move |s, _, _, cx| s.play(i, cx))),
            );
        }
        list.into_any_element()
    }

    fn fs_icon_btn(
        &self,
        id: impl Into<ElementId>,
        glyph: &str,
        size: f32,
        active: bool,
        light_on_dark: bool,
        accent: Hsla,
        tip: &'static str,
        click: impl Fn(&mut Deck, &mut Window, &mut Cx) + 'static,
        cx: &Cx,
    ) -> Stateful<Div> {
        let p = paint(cx);
        let fg = if light_on_dark { white() } else { p.fg };
        let color = if active { accent } else { fg.opacity(0.76) };
        row()
            .id(id)
            .size(px(34.))
            .justify_center()
            .rounded_lg()
            .cursor_pointer()
            .text_color(color)
            .bg(if active {
                fg.opacity(0.14)
            } else {
                transparent_black()
            })
            .hover(move |s| s.bg(fg.opacity(0.16)).text_color(fg))
            .active(move |s| s.bg(fg.opacity(0.24)))
            .child(icon(glyph, size))
            .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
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

    fn fs_bar_themed(
        &self,
        id: &'static str,
        volume: bool,
        track_color: Hsla,
        fill_color: Hsla,
        cx: &Cx,
    ) -> impl IntoElement {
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
        let grp: SharedString = format!("fs-bar-grp-{id}").into();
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
                .bg(fill_color)
                .w(relative(q))
                .into_any_element()
        } else {
            div()
                .h_full()
                .rounded_full()
                .bg(fill_color)
                .with_spring(
                    SharedString::from(format!("fs-spring-{id}")),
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
            .h(px(16.))
            .cursor_pointer()
            .relative()
            .child(
                div()
                    .w_full()
                    .rounded_full()
                    .bg(track_color)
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
                            .bg(fill_color)
                            .opacity(0.)
                            .group_hover(grp_k, |s| s.opacity(1.))
                            .shadow(vec![BoxShadow {
                                color: black().opacity(0.35),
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

    pub fn render_fullscreen(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = paint(cx);
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        let style = self.fs_style();
        let cover_id = self
            .music
            .as_ref()
            .and_then(player::Music::current)
            .map(|s| field(s, "coverArt").to_owned())
            .unwrap_or_default();
        let ambient = self.ambient(&cover_id, w, cx);

        match style {
            0 => self.fs_apple(width, height, ambient, cx),
            1 => self.fs_spotify(width, height, ambient, cx),
            _ => self.fs_orbit(width, height, ambient, p, cx),
        }
    }

    /// Reference #1: Apple Music Fullscreen View
    fn fs_apple(&self, width: f32, height: f32, ambient: Hsla, cx: &Cx) -> Div {
        let m = self.music.as_ref().unwrap();
        let song = m.current().unwrap_or(&V::Null);
        let (bg_a, bg_b, aura) = tint_backdrop(ambient, true);
        let stacked = width < 820.;
        let art_n = if stacked {
            (height * 0.28).clamp(150., 220.)
        } else {
            (height * 0.46)
                .clamp(210., 390.)
                .min((width * 0.34).max(200.))
        };
        let fav = !song["starred"].is_null() && song["starred"] != false;

        let art_card = div()
            .size(px(art_n))
            .rounded(px((art_n * 0.085).clamp(6., 16.)))
            .shadow(vec![
                BoxShadow {
                    color: black().opacity(0.46),
                    offset: point(px(0.), px(22.)),
                    blur_radius: px(48.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: ambient.opacity(0.24),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(28.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ])
            .child(self.art(song, art_n, cx));

        let scrub_row = row()
            .w_full()
            .gap_3()
            .items_center()
            .child(row().w(px(38.)).justify_end().child(text(
                time(m.position),
                11.,
                white().opacity(0.68),
            )))
            .child(div().flex_1().child(self.fs_bar_themed(
                "apple-fs-scrub",
                false,
                white().opacity(0.24),
                white().opacity(0.92),
                cx,
            )))
            .child(row().w(px(42.)).justify_start().child(text(
                remaining_time(m.position, m.duration),
                11.,
                white().opacity(0.68),
            )));

        let transport = row()
            .w_full()
            .justify_between()
            .items_center()
            .child(self.fs_icon_btn(
                "apple-fs-more",
                "ellipsis",
                18.,
                false,
                true,
                white(),
                "Сведения о треке",
                |s, w, cx| {
                    if let Some(cur) = s.music.as_ref().and_then(player::Music::current).cloned() {
                        s.exit_fullscreen(w, cx);
                        s.detail = cur;
                        s.panel("track", w, cx);
                    }
                },
                cx,
            ))
            .child(
                row()
                    .gap(px(18.))
                    .items_center()
                    .child(self.fs_icon_btn(
                        "apple-fs-prev",
                        "skip-back",
                        22.,
                        false,
                        true,
                        white(),
                        "Предыдущий",
                        |s, _, cx| s.step(-1, cx),
                        cx,
                    ))
                    .child(
                        row()
                            .id("apple-fs-play")
                            .size(px(46.))
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .text_color(white())
                            .hover(|s| s.bg(white().opacity(0.14)))
                            .active(|s| s.bg(white().opacity(0.22)))
                            .child(icon(if m.paused { "play" } else { "pause" }, 28.))
                            .on_mouse_down(MouseButton::Left, |_, w, cx| {
                                w.prevent_default();
                                cx.stop_propagation()
                            })
                            .on_click(cx.listener(|s, _, _, cx| s.toggle(cx))),
                    )
                    .child(self.fs_icon_btn(
                        "apple-fs-next",
                        "skip-forward",
                        22.,
                        false,
                        true,
                        white(),
                        "Следующий",
                        |s, _, cx| s.step(1, cx),
                        cx,
                    )),
            )
            .child(self.fs_icon_btn(
                "apple-fs-tab",
                if self.fullscreen_queue {
                    "list-music"
                } else {
                    "file-text"
                },
                17.,
                true,
                true,
                white(),
                if self.fullscreen_queue {
                    "Показать текст"
                } else {
                    "Показать очередь"
                },
                |s, _, _| s.fullscreen_queue = !s.fullscreen_queue,
                cx,
            ));

        let vol_row = row()
            .w_full()
            .gap_3()
            .items_center()
            .px_1()
            .child(
                div()
                    .text_color(white().opacity(0.55))
                    .child(icon(volume_icon(m.volume), 14.)),
            )
            .child(div().flex_1().child(self.fs_bar_themed(
                "apple-fs-vol",
                true,
                white().opacity(0.20),
                white().opacity(0.84),
                cx,
            )))
            .child(
                div()
                    .text_color(white().opacity(0.55))
                    .child(icon("volume-2", 14.)),
            );

        let left_col = col()
            .w(px(art_n))
            .flex_shrink_0()
            .items_center()
            .gap(px(14.))
            .child(art_card)
            .child(
                row()
                    .w_full()
                    .mt_1()
                    .justify_between()
                    .gap_2()
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(bold(
                                if song.is_null() {
                                    "Выберите трек"
                                } else {
                                    name(song)
                                },
                                18.,
                                white(),
                            ))
                            .child(text(
                                if m.radio {
                                    "Прямой эфир"
                                } else {
                                    field(song, "artist")
                                },
                                14.,
                                white().opacity(0.66),
                            )),
                    )
                    .when(!song.is_null() && !m.radio, |r| {
                        r.child(self.fs_icon_btn(
                            "apple-fs-like",
                            "heart",
                            17.,
                            fav,
                            true,
                            rgb(0xff5c7a).into(),
                            "Избранное (F)",
                            |s, _, cx| s.toggle_favorite_current(cx),
                            cx,
                        ))
                    }),
            )
            .child(scrub_row)
            .child(transport)
            .child(vol_row);

        let right_col = col()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .pb_2()
                    .child(self.fs_sync_controls(true, cx))
                    .child(row().gap_1()),
            )
            .child(if self.fullscreen_queue {
                self.fs_queue_list(true, white(), cx)
            } else {
                self.fs_lyrics_stream(0, ambient, cx)
            });

        let top_bar = row()
            .id("apple-fs-top")
            .w_full()
            .h(px(48.))
            .px_4()
            .flex_shrink_0()
            .justify_between()
            .items_center()
            .window_control_area(WindowControlArea::Drag)
            .child(row().gap_2())
            .child(
                row()
                    .gap_2()
                    .items_center()
                    .child(self.fs_style_switcher(0, true, cx))
                    .child(self.fs_icon_btn(
                        "apple-fs-exit",
                        "minimize-2",
                        16.,
                        false,
                        true,
                        white(),
                        "Выйти (Esc)",
                        |s, w, cx| s.toggle_fullscreen(w, cx),
                        cx,
                    ))
                    .when(!cfg!(target_os = "macos"), |r| {
                        r.child(div().w(px(1.)).h(px(14.)).bg(white().opacity(0.16)).mx_1())
                            .child(self.fs_icon_btn(
                                "apple-fs-min",
                                "minus",
                                15.,
                                false,
                                true,
                                white(),
                                "Свернуть",
                                |_, w, _| w.minimize_window(),
                                cx,
                            ))
                            .child(self.fs_icon_btn(
                                "apple-fs-close",
                                "x",
                                15.,
                                false,
                                true,
                                white(),
                                "Закрыть",
                                |_, w, _| w.remove_window(),
                                cx,
                            ))
                    }),
            );

        col()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(linear_gradient(
                140.,
                linear_color_stop(bg_a, 0.),
                linear_color_stop(bg_b, 1.),
            ))
            // Soft upper-right Apple Music atmospheric orb glow
            .child(
                div()
                    .absolute()
                    .top(px(-140.))
                    .right(px(-120.))
                    .size(px(540.))
                    .rounded_full()
                    .bg(aura)
                    .shadow(vec![BoxShadow {
                        color: aura,
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(120.),
                        spread_radius: px(40.),
                        inset: false,
                    }]),
            )
            .child(top_bar)
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .justify_center()
                    .px(px(if width > 1080. { 68. } else { 28. }))
                    .pb_6()
                    .child(
                        div()
                            .flex()
                            .when(stacked, |d| d.flex_col().items_center().gap_6())
                            .when(!stacked, |d| {
                                d.flex_row().items_center().gap(px(if width > 1120. {
                                    76.
                                } else {
                                    42.
                                }))
                            })
                            .w_full()
                            .max_w(px(1220.))
                            .h_full()
                            .min_h_0()
                            .child(left_col)
                            .child(right_col),
                    ),
            )
    }

    /// Reference #2: Spotify Fullscreen Lyrics View
    fn fs_spotify(&self, width: f32, _height: f32, ambient: Hsla, cx: &Cx) -> Div {
        let p = paint(cx);
        let m = self.music.as_ref().unwrap();
        let song = m.current().unwrap_or(&V::Null);
        let fav = !song["starred"].is_null() && song["starred"] != false;
        let spot_accent = if self.layout() == 1 {
            rgb(0x1ed760).into()
        } else {
            p.accent
        };
        let (bg_a, bg_b, _) = tint_backdrop(ambient, true);
        let side_w = (width * 0.24).clamp(144., 296.);

        let top_bar = row()
            .id("sp-fs-top")
            .w_full()
            .h(px(48.))
            .px_4()
            .flex_shrink_0()
            .bg(rgb(0x050506).opacity(0.96))
            .border_b_1()
            .border_color(white().opacity(0.06))
            .justify_between()
            .items_center()
            .window_control_area(WindowControlArea::Drag)
            .child(
                row()
                    .gap_2()
                    .items_center()
                    .child(self.logo(24.))
                    .child(bold("Groovefold", 13., white().opacity(0.85))),
            )
            .child(self.fs_style_switcher(1, true, cx))
            .child(
                row()
                    .gap_1()
                    .items_center()
                    .child(self.fs_icon_btn(
                        "sp-fs-exit-top",
                        "minimize-2",
                        15.,
                        false,
                        true,
                        white(),
                        "Выйти (Esc)",
                        |s, w, cx| s.toggle_fullscreen(w, cx),
                        cx,
                    ))
                    .when(!cfg!(target_os = "macos"), |r| {
                        r.child(div().w(px(1.)).h(px(14.)).bg(white().opacity(0.14)).mx_1())
                            .child(self.fs_icon_btn(
                                "sp-fs-min",
                                "minus",
                                15.,
                                false,
                                true,
                                white(),
                                "Свернуть",
                                |_, w, _| w.minimize_window(),
                                cx,
                            ))
                            .child(self.fs_icon_btn(
                                "sp-fs-close",
                                "x",
                                15.,
                                false,
                                true,
                                white(),
                                "Закрыть",
                                |_, w, _| w.remove_window(),
                                cx,
                            ))
                    }),
            );

        // Main colored lyrics stage with subtle top/bottom dark vignette like Screenshot #2
        let stage = col()
            .flex_1()
            .min_h_0()
            .w_full()
            .relative()
            .overflow_hidden()
            .bg(linear_gradient(
                180.,
                linear_color_stop(bg_a, 0.),
                linear_color_stop(bg_b, 1.),
            ))
            // Top-right floating icon row inside lyrics canvas (like Screenshot #2)
            .child(
                row()
                    .w_full()
                    .px_6()
                    .pt_3()
                    .justify_between()
                    .items_center()
                    .child(self.fs_sync_controls(true, cx))
                    .child(
                        row()
                            .gap_1()
                            .child(self.fs_icon_btn(
                                "sp-fs-queue-top",
                                "list-music",
                                16.,
                                self.fullscreen_queue,
                                true,
                                spot_accent,
                                "Очередь",
                                |s, _, _| s.fullscreen_queue = !s.fullscreen_queue,
                                cx,
                            ))
                            .child(self.fs_icon_btn(
                                "sp-fs-lyrics-top",
                                "file-text",
                                16.,
                                !self.fullscreen_queue,
                                true,
                                spot_accent,
                                "Текст песни",
                                |s, _, _| s.fullscreen_queue = false,
                                cx,
                            ))
                            .child(self.fs_icon_btn(
                                "sp-fs-close-stage",
                                "minimize-2",
                                16.,
                                false,
                                true,
                                white(),
                                "Свернуть экран (Esc)",
                                |s, w, cx| s.toggle_fullscreen(w, cx),
                                cx,
                            )),
                    ),
            )
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .justify_center()
                    .px(px(if width > 900. { 64. } else { 24. }))
                    .child(col().w_full().max_w(px(780.)).h_full().min_h_0().child(
                        if self.fullscreen_queue {
                            self.fs_queue_list(true, spot_accent, cx)
                        } else {
                            self.fs_lyrics_stream(1, ambient, cx)
                        },
                    )),
            );

        // Signature Spotify dark bottom bar (Screenshot #2)
        let bottom = row()
            .w_full()
            .px_4()
            .py(px(10.))
            .gap_3()
            .justify_between()
            .bg(rgb(0x050506).opacity(0.98))
            .border_t_1()
            .border_color(white().opacity(0.08))
            .items_center()
            .child(
                row()
                    .w(px(side_w))
                    .min_w_0()
                    .gap_3()
                    .items_center()
                    .child(self.art(song, 46., cx))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(bold(
                                if song.is_null() {
                                    "Выберите трек"
                                } else {
                                    name(song)
                                },
                                13.,
                                white(),
                            ))
                            .child(text(
                                if m.radio {
                                    "Прямой эфир"
                                } else {
                                    field(song, "artist")
                                },
                                11.,
                                white().opacity(0.64),
                            )),
                    )
                    .when(!song.is_null() && !m.radio, |r| {
                        r.child(self.fs_icon_btn(
                            "sp-fs-like",
                            "heart",
                            15.,
                            fav,
                            true,
                            spot_accent,
                            "Избранное (F)",
                            |s, _, cx| s.toggle_favorite_current(cx),
                            cx,
                        ))
                    }),
            )
            .child(
                col()
                    .flex_1()
                    .max_w(px(560.))
                    .items_center()
                    .gap(px(4.))
                    .child(
                        row()
                            .gap_3()
                            .items_center()
                            .child(self.fs_icon_btn(
                                "sp-fs-shuf",
                                "shuffle",
                                15.,
                                m.shuffle,
                                true,
                                spot_accent,
                                "Перемешать (S)",
                                |s, _, _| {
                                    let m = s.music.as_mut().unwrap();
                                    m.shuffle = !m.shuffle
                                },
                                cx,
                            ))
                            .child(self.fs_icon_btn(
                                "sp-fs-prev",
                                "skip-back",
                                17.,
                                false,
                                true,
                                white(),
                                "Предыдущий",
                                |s, _, cx| s.step(-1, cx),
                                cx,
                            ))
                            .child(
                                row()
                                    .id("sp-fs-play")
                                    .size(px(34.))
                                    .justify_center()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(white())
                                    .text_color(rgb(0x09090b))
                                    .hover(|s| s.bg(white().opacity(0.9)))
                                    .child(icon(if m.paused { "play" } else { "pause" }, 16.))
                                    .on_mouse_down(MouseButton::Left, |_, w, cx| {
                                        w.prevent_default();
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(|s, _, _, cx| s.toggle(cx))),
                            )
                            .child(self.fs_icon_btn(
                                "sp-fs-next",
                                "skip-forward",
                                17.,
                                false,
                                true,
                                white(),
                                "Следующий",
                                |s, _, cx| s.step(1, cx),
                                cx,
                            ))
                            .child(self.fs_icon_btn(
                                "sp-fs-rep",
                                if m.repeat == 2 { "repeat-1" } else { "repeat" },
                                15.,
                                m.repeat != 0,
                                true,
                                spot_accent,
                                "Повтор (R)",
                                |s, _, _| {
                                    let m = s.music.as_mut().unwrap();
                                    m.repeat = (m.repeat + 1) % 3
                                },
                                cx,
                            )),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap_2()
                            .items_center()
                            .child(row().w(px(36.)).justify_end().child(text(
                                time(m.position),
                                11.,
                                white().opacity(0.62),
                            )))
                            .child(div().flex_1().child(self.fs_bar_themed(
                                "sp-fs-scrub",
                                false,
                                white().opacity(0.22),
                                white(),
                                cx,
                            )))
                            .child(row().w(px(40.)).justify_start().child(text(
                                remaining_time(m.position, m.duration),
                                11.,
                                white().opacity(0.62),
                            ))),
                    ),
            )
            .child(
                row()
                    .w(px(side_w))
                    .justify_end()
                    .gap_1()
                    .items_center()
                    .child(self.fs_icon_btn(
                        "sp-fs-lyr",
                        "file-text",
                        15.,
                        !self.fullscreen_queue,
                        true,
                        spot_accent,
                        "Текст песни",
                        |s, _, _| s.fullscreen_queue = false,
                        cx,
                    ))
                    .child(self.fs_icon_btn(
                        "sp-fs-q",
                        "list-music",
                        15.,
                        self.fullscreen_queue,
                        true,
                        spot_accent,
                        "Очередь",
                        |s, _, _| s.fullscreen_queue = !s.fullscreen_queue,
                        cx,
                    ))
                    .child(self.fs_icon_btn(
                        "sp-fs-mute",
                        volume_icon(m.volume),
                        15.,
                        false,
                        true,
                        white(),
                        "Звук (M)",
                        |s, _, _| s.toggle_mute(),
                        cx,
                    ))
                    .when(width >= 720., |r| {
                        r.child(div().w(px(84.)).child(self.fs_bar_themed(
                            "sp-fs-vol",
                            true,
                            white().opacity(0.22),
                            white(),
                            cx,
                        )))
                    })
                    .child(self.fs_icon_btn(
                        "sp-fs-exit",
                        "minimize-2",
                        15.,
                        false,
                        true,
                        white(),
                        "Выйти (Esc)",
                        |s, w, cx| s.toggle_fullscreen(w, cx),
                        cx,
                    )),
            );

        col().size_full().child(top_bar).child(stage).child(bottom)
    }

    /// Creative Orbit Frosted Glass + Spinning Vinyl Fullscreen Showcase (r/unixporn!)
    fn fs_orbit(&self, width: f32, height: f32, ambient: Hsla, p: skin::Paint, cx: &Cx) -> Div {
        let m = self.music.as_ref().unwrap();
        let song = m.current().unwrap_or(&V::Null);
        let playing = m.active && !m.paused;
        let fav = !song["starred"].is_null() && song["starred"] != false;
        let stacked = width < 860.;
        let left_w = (width * 0.40).clamp(320., 470.);
        let art_n = if stacked {
            (height * 0.22).clamp(128., 176.)
        } else {
            let max_for_card = ((left_w - 48.) / 1.40).max(140.);
            (height * 0.34)
                .clamp(168., 264.)
                .min((width * 0.24).max(168.))
                .min(max_for_card)
        };
        let badge = format_badge(song, m.radio);

        // Floating glass header pill (exact 12px outer rhythm matching Orbit islands!)
        let header = glass_island(
            row()
                .mx_3()
                .mt_3()
                .h(px(44.))
                .px_4()
                .flex_shrink_0()
                .justify_between()
                .items_center()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    row()
                        .gap_2()
                        .items_center()
                        .child(self.logo(22.))
                        .child(bold("Orbit Stage", 13., p.fg))
                        .when(!badge.is_empty(), |r| {
                            r.child(
                                div()
                                    .px(px(8.))
                                    .py(px(2.))
                                    .rounded_full()
                                    .bg(ambient.opacity(0.16))
                                    .border_1()
                                    .border_color(ambient.opacity(0.30))
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ambient)
                                    .child(badge.clone()),
                            )
                        }),
                )
                .child(
                    row()
                        .gap_2()
                        .items_center()
                        .child(self.fs_style_switcher(2, false, cx))
                        .child(self.fs_icon_btn(
                            "orb-fs-exit",
                            "minimize-2",
                            15.,
                            false,
                            false,
                            ambient,
                            "Выйти (Esc)",
                            |s, w, cx| s.toggle_fullscreen(w, cx),
                            cx,
                        ))
                        .when(!cfg!(target_os = "macos"), |r| {
                            r.child(div().w(px(1.)).h(px(14.)).bg(p.line).mx_1())
                                .child(self.fs_icon_btn(
                                    "orb-fs-min",
                                    "minus",
                                    14.,
                                    false,
                                    false,
                                    ambient,
                                    "Свернуть",
                                    |_, w, _| w.minimize_window(),
                                    cx,
                                ))
                                .child(self.fs_icon_btn(
                                    "orb-fs-close",
                                    "x",
                                    14.,
                                    false,
                                    false,
                                    ambient,
                                    "Закрыть",
                                    |_, w, _| w.remove_window(),
                                    cx,
                                ))
                        }),
                ),
            p,
            14.,
        );

        // Vinyl disc peeking from behind cover art, with rotating SVG label when playing!
        let disc_n = art_n - 12.;
        let mut vinyl = row()
            .absolute()
            .right_0()
            .top(px(6.))
            .size(px(disc_n))
            .justify_center()
            .rounded_full()
            .bg(rgb(0x0b0c12))
            .border_1()
            .border_color(white().opacity(0.16))
            .shadow(vec![BoxShadow {
                color: black().opacity(0.42),
                offset: point(px(6.), px(10.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            }]);
        for i in 0..10 {
            let ring = disc_n - 16. - i as f32 * 14.;
            if ring > disc_n * 0.36 {
                vinyl = vinyl.child(
                    div()
                        .absolute()
                        .size(px(ring))
                        .rounded_full()
                        .border_1()
                        .border_color(white().opacity(if i % 3 == 0 { 0.14 } else { 0.06 })),
                );
            }
        }
        let disc_icon = svg()
            .path("icons/disc-3.svg")
            .size(px(disc_n * 0.34))
            .text_color(p.on.opacity(0.85));
        let disc_center = if playing && !self.reduce_motion() {
            disc_icon
                .with_timed_transformation(TimedTransformation::rotation(
                    Duration::from_millis(4200),
                    Transformation::default(),
                ))
                .into_any_element()
        } else {
            disc_icon.into_any_element()
        };
        vinyl = vinyl.child(
            row()
                .size(px(disc_n * 0.36))
                .rounded_full()
                .bg(ambient)
                .justify_center()
                .child(disc_center),
        );

        let sleeve = row()
            .w(px(art_n + disc_n * 0.38))
            .h(px(art_n))
            .relative()
            .items_center()
            .child(vinyl)
            .child(
                div()
                    .relative()
                    .size(px(art_n))
                    .rounded(px((art_n * 0.085).clamp(6., 16.)))
                    .shadow(vec![
                        BoxShadow {
                            color: black().opacity(0.38),
                            offset: point(px(0.), px(14.)),
                            blur_radius: px(32.),
                            spread_radius: px(0.),
                            inset: false,
                        },
                        BoxShadow {
                            color: ambient.opacity(if p.glow { 0.28 } else { 0.0 }),
                            offset: point(px(0.), px(4.)),
                            blur_radius: px(28.),
                            spread_radius: px(0.),
                            inset: false,
                        },
                    ])
                    .child(self.art(song, art_n, cx)),
            );

        // Left Orbit Glass Showcase Island
        let left_island = glass_island(
            col()
                .when(!stacked, |c| c.w(px(left_w)).h_full())
                .when(stacked, |c| c.w_full())
                .flex_shrink_0()
                .justify_center()
                .items_center()
                .p(px(if stacked { 16. } else { 24. }))
                .gap_4()
                .relative()
                .overflow_hidden()
                .when(p.glow, |c| {
                    c.child(
                        div()
                            .absolute()
                            .top(px(-80.))
                            .left(px(-60.))
                            .size(px(280.))
                            .rounded_full()
                            .bg(ambient.opacity(0.16))
                            .shadow(vec![BoxShadow {
                                color: ambient.opacity(0.24),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(90.),
                                spread_radius: px(20.),
                                inset: false,
                            }]),
                    )
                })
                .child(sleeve)
                .child(
                    col()
                        .w_full()
                        .items_center()
                        .gap(px(5.))
                        .mt_2()
                        .child(
                            row()
                                .gap_2()
                                .items_center()
                                .child(equalizer(
                                    "orb-fs-eq",
                                    playing,
                                    ambient,
                                    self.reduce_motion(),
                                ))
                                .child(bold(
                                    if m.radio {
                                        "ПРЯМОЙ ЭФИР"
                                    } else if playing {
                                        "СЕЙЧАС ИГРАЕТ"
                                    } else {
                                        "НА ПАУЗЕ"
                                    },
                                    10.,
                                    ambient,
                                )),
                        )
                        .child(
                            div()
                                .w_full()
                                .text_center()
                                .text_size(px(22.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.fg)
                                .truncate()
                                .child(if song.is_null() {
                                    "Выберите трек".to_string()
                                } else {
                                    name(song).to_owned()
                                }),
                        )
                        .child(
                            div()
                                .w_full()
                                .text_center()
                                .text_size(px(14.))
                                .text_color(p.dim)
                                .truncate()
                                .child(if m.radio {
                                    "Интернет-радио".to_string()
                                } else if !field(song, "album").is_empty() {
                                    format!(
                                        "{}  ·  {}",
                                        field(song, "artist"),
                                        field(song, "album")
                                    )
                                } else {
                                    field(song, "artist").to_owned()
                                }),
                        ),
                )
                .child(
                    row()
                        .gap_2()
                        .mt_1()
                        .when(!song.is_null() && !m.radio, |r| {
                            r.child(self.fs_icon_btn(
                                "orb-fs-like",
                                "heart",
                                16.,
                                fav,
                                false,
                                ambient,
                                "Избранное (F)",
                                |s, _, cx| s.toggle_favorite_current(cx),
                                cx,
                            ))
                        })
                        .child(self.fs_icon_btn(
                            "orb-fs-shuf",
                            "shuffle",
                            16.,
                            m.shuffle,
                            false,
                            ambient,
                            "Перемешать (S)",
                            |s, _, _| {
                                let m = s.music.as_mut().unwrap();
                                m.shuffle = !m.shuffle
                            },
                            cx,
                        ))
                        .child(self.fs_icon_btn(
                            "orb-fs-rep",
                            if m.repeat == 2 { "repeat-1" } else { "repeat" },
                            16.,
                            m.repeat != 0,
                            false,
                            ambient,
                            "Повтор (R)",
                            |s, _, _| {
                                let m = s.music.as_mut().unwrap();
                                m.repeat = (m.repeat + 1) % 3
                            },
                            cx,
                        ))
                        .child(self.fs_icon_btn(
                            "orb-fs-info",
                            "info",
                            16.,
                            false,
                            false,
                            ambient,
                            "О треке",
                            |s, w, cx| {
                                if let Some(cur) =
                                    s.music.as_ref().and_then(player::Music::current).cloned()
                                {
                                    s.exit_fullscreen(w, cx);
                                    s.detail = cur;
                                    s.panel("track", w, cx);
                                }
                            },
                            cx,
                        )),
                ),
            p,
            16.,
        );

        // Right Orbit Frosted Glass Lyrics / Queue Island
        let right_island =
            glass_island(
                col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        row()
                            .w_full()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(p.line)
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                row()
                                    .p(px(3.))
                                    .gap(px(2.))
                                    .rounded(px(10.))
                                    .bg(p.card.opacity(0.6))
                                    .child(
                                        btn(
                                            cx,
                                            "orb-tab-lyrics",
                                            "file-text",
                                            "Текст",
                                            !self.fullscreen_queue,
                                            |s, _, _| s.fullscreen_queue = false,
                                        )
                                        .h(px(28.)),
                                    )
                                    .child(
                                        btn(
                                            cx,
                                            "orb-tab-queue",
                                            "list-music",
                                            &format!("Очередь · {}", m.queue.len()),
                                            self.fullscreen_queue,
                                            |s, _, _| s.fullscreen_queue = true,
                                        )
                                        .h(px(28.)),
                                    ),
                            )
                            .when(!self.fullscreen_queue, |r| {
                                r.child(self.fs_sync_controls(false, cx))
                            }),
                    )
                    .child(col().flex_1().min_h_0().w_full().px_4().child(
                        if self.fullscreen_queue {
                            self.fs_queue_list(false, ambient, cx)
                        } else {
                            self.fs_lyrics_stream(2, ambient, cx)
                        },
                    )),
                p,
                16.,
            );

        // Bottom Orbit Floating Glass Control Dock
        let dock = glass_island(
            row()
                .mx_3()
                .mb_3()
                .px_5()
                .py(px(10.))
                .gap_4()
                .items_center()
                .child(self.controls(width < 760., cx))
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .items_center()
                        .child(row().w(px(38.)).justify_end().child(text(
                            time(m.position),
                            11.,
                            p.dim,
                        )))
                        .child(div().flex_1().child(self.bar(false, cx)))
                        .child(row().w(px(42.)).justify_start().child(text(
                            remaining_time(m.position, m.duration),
                            11.,
                            p.dim,
                        ))),
                )
                .child(self.volume(cx)),
            p,
            14.,
        );

        col()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(p.base)
            .when(p.glow, |c| {
                c.bg(linear_gradient(
                    135.,
                    linear_color_stop(hsla(ambient.h, ambient.s.min(0.65), p.base.l, p.base.a), 0.),
                    linear_color_stop(p.base, 1.),
                ))
            })
            .text_color(p.fg)
            .child(header)
            .child(
                div()
                    .flex()
                    .when(stacked, |d| d.flex_col())
                    .when(!stacked, |d| d.flex_row())
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_3()
                    .gap_3()
                    .child(left_island)
                    .child(right_island),
            )
            .child(dock)
    }
}
