use super::*;
use player::QUALITY;
impl Deck {
    pub fn panel(&mut self, k: &str, _: &mut Window, cx: &mut Cx) {
        self.drawer = k.into();
        if k == "lyrics" {
            self.load_lyrics(cx)
        }
        cx.notify()
    }
    fn settings(&self, cx: &Cx) -> Div {
        let p = paint(cx);
        let mut out = col().gap_3().child(bold("Раскладка", 14., p.fg));
        let mut layouts = row().gap_1();
        for (i, &label) in LAYOUTS.iter().enumerate() {
            layouts = layouts.child(
                btn(
                    cx,
                    ("layout", i),
                    "",
                    label,
                    self.layout() == i,
                    move |s, w, cx| {
                        s.prefs["layout"] = json!(i);
                        if !s.prefs["explicit"].as_bool().unwrap_or(false) {
                            s.prefs["scheme"] = json!([0, 2, 3][i])
                        }
                        s.restyle(w, cx);
                        s.persist()
                    },
                )
                .text_size(px(13.))
                .flex_1()
                .px_1(),
            )
        }
        out = out.child(layouts);
        if self.layout() == 2 {
            let mut opacity = row().gap_1().child(text("Фон", 13., p.dim));
            for (i, percent) in [55, 70, 82, 94, 100].into_iter().enumerate() {
                opacity = opacity.child(
                    btn(
                        cx,
                        ("alpha", i),
                        "",
                        &format!("{percent}%"),
                        self.prefs["opacity"].as_f64().unwrap_or(0.82) == percent as f64 / 100.,
                        move |s, w, cx| {
                            s.prefs["opacity"] = json!(percent as f64 / 100.);
                            s.persist();
                            s.restyle(w, cx)
                        },
                    )
                    .px_1()
                    .text_size(px(12.))
                    .flex_1(),
                )
            }
            out = out.child(opacity)
        }
        out = out.child(bold("Цветовая схема", 14., p.fg));
        let mut choices = div().flex().flex_wrap().gap_2();
        for (i, (name, _)) in COLORS.iter().enumerate() {
            let active = i == self.scheme() && self.prefs["custom"].is_null();
            let c = skin::palette(i, self.light);
            let mut dots = row().gap(px(3.));
            for color in [c[0], c[2], c[5], c[3]] {
                dots = dots.child(
                    div()
                        .size(px(12.))
                        .rounded_full()
                        .bg(rgb(color))
                        .border_1()
                        .border_color(white().opacity(0.16)),
                )
            }
            let tile = col()
                .id(("color", i))
                .w(px(144.))
                .gap_1()
                .p_2()
                .rounded_lg()
                .cursor_pointer()
                .bg(p.card.opacity(0.8))
                .border_1()
                .border_color(if active { p.accent } else { p.line })
                .hover(move |s| s.border_color(p.accent))
                .child(
                    row()
                        .justify_between()
                        .h(px(15.))
                        .child(dots)
                        .when(active, |r| r.text_color(p.accent).child(icon("check", 15.))),
                )
                .child(text(*name, 12., p.fg))
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.prefs["scheme"] = json!(i);
                    s.prefs["explicit"] = json!(true);
                    s.prefs["custom"] = V::Null;
                    s.persist();
                    s.restyle(w, cx);
                    cx.notify()
                }));
            choices = choices.child(tile)
        }
        out = out.child(choices).child(btn(
            cx,
            "auto-colors",
            "refresh-cw",
            "По умолчанию для раскладки",
            false,
            |s, w, cx| {
                s.prefs["explicit"] = json!(false);
                s.prefs["scheme"] = json!([0, 2, 3][s.layout()]);
                s.prefs["custom"] = V::Null;
                s.persist();
                s.restyle(w, cx)
            },
        ));
        out = out.child(btn(
            cx,
            "compact",
            "panel-left",
            "Компактное меню",
            self.prefs["compact"] == true,
            |s, _, _| {
                s.prefs["compact"] = json!(s.prefs["compact"] != true);
                s.persist()
            },
        ));
        out = out.child(btn(
            cx,
            "reduce-motion",
            "eye",
            "Меньше анимаций",
            self.prefs["reduce_motion"] == true,
            |s, _, _| {
                s.prefs["reduce_motion"] = json!(s.prefs["reduce_motion"] != true);
                s.persist()
            },
        ));
        out = out.child(btn(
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
                    let color = s.prefs["custom"][key].as_u64().unwrap_or(n as u64);
                    v[key] = json!(format!("#{color:06X}"))
                }
                s.editor("custom", "Своя палитра", v, w, cx)
            },
        ));
        if self.api.is_some() {
            out = out
                .child(btn(
                    cx,
                    "links",
                    "activity",
                    "Скробблинг",
                    false,
                    |s, _, cx| s.go("Скробблинг", "integrations", cx),
                ))
                .child(btn(
                    cx,
                    "players",
                    "headphones",
                    "Плееры",
                    false,
                    |s, _, cx| s.go("Плееры", "nd/player", cx),
                ));
            out = out.child(btn(
                cx,
                "keys",
                "keyboard",
                "Горячие клавиши",
                false,
                |s, w, cx| s.panel("keys", w, cx),
            ));
            let api = self.api.as_ref().unwrap();
            for (key, label, icon) in [
                ("classicUrl", "Открыть Navidrome", "arrow-up-right"),
                ("uploadUrl", "Загрузить музыку", "upload"),
            ] {
                if let Some(url) = api.config[key]
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .and_then(|path| url::Url::parse(api.site()).ok()?.join(path).ok())
                    .filter(|u| matches!(u.scheme(), "http" | "https"))
                {
                    out = out.child(btn(cx, key, icon, label, false, move |_, _, cx| {
                        cx.open_url(url.as_str())
                    }))
                }
            }
            out = out.child(bold("Формат потока", 14., p.fg));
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
                    .text_size(px(12.)),
                )
            }
            let mut g = row().gap_1();
            for (i, (name, key)) in [("Выкл.", ""), ("Трек", "track"), ("Альбом", "album")]
                .into_iter()
                .enumerate()
            {
                g = g.child(btn(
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
                ))
            }
            out = out
                .child(q)
                .child(bold("ReplayGain", 14., p.fg))
                .child(g)
                .child(btn(
                    cx,
                    "sync",
                    "refresh-cw",
                    "Синхронизация очереди",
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
                ))
                .child(btn(
                    cx,
                    "logout",
                    "log-out",
                    "Выйти из аккаунта",
                    false,
                    Deck::logout,
                ));
        }
        out
    }
    pub fn draw_panel(&self, _: &mut Window, cx: &mut Cx) -> Div {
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
            for (key, label) in [
                ("Пробел, K", "Пауза"),
                ("← / →, J / L", "Перемотка на 10 с"),
                ("Shift + ← / →", "Перемотка на 30 с"),
                ("0 … 9", "Позиция в треке"),
                ("↑ / ↓", "Громкость"),
                ("M", "Звук"),
                ("N / P", "Смена трека"),
                ("S / R", "Микс / повтор"),
                ("F", "Избранное"),
                ("Q / T", "Очередь / текст"),
                ("Ctrl + F, /", "Поиск"),
                ("Ctrl + R", "Обновить"),
                ("Esc", "Закрыть панель"),
            ] {
                body = body.child(
                    row()
                        .justify_between()
                        .child(text(label, 14., p.fg))
                        .child(bold(key, 13., p.accent)),
                )
            }
        } else if k == "settings" {
            body = self.settings(cx)
        } else if k == "queue" || k == "lyrics" {
            let m = self.music.as_ref().unwrap();
            body = body.child(
                row()
                    .gap_2()
                    .child(btn(
                        cx,
                        "queue-tab",
                        "list-music",
                        "Очередь",
                        k == "queue",
                        |s, w, cx| s.panel("queue", w, cx),
                    ))
                    .child(btn(
                        cx,
                        "lyrics-tab",
                        "file-text",
                        "Текст",
                        k == "lyrics",
                        |s, w, cx| s.panel("lyrics", w, cx),
                    )),
            );
            if k == "queue" {
                if m.queue.is_empty() {
                    body = body.child(text("Очередь пуста", 14., p.dim))
                } else {
                    body = body.child(
                        row()
                            .gap_1()
                            .child(btn(cx, "mix-queue", "shuffle", "", false, |s, _, _| {
                                let m = s.music.as_mut().unwrap();
                                for i in (1..m.queue.len()).rev() {
                                    m.swap(i, player::random(i + 1))
                                }
                            }))
                            .child(btn(
                                cx,
                                "save-queue",
                                "list-plus",
                                "В плейлист",
                                false,
                                |s, w, cx| s.new_playlist(w, cx),
                            ))
                            .child(gap())
                            .child(btn(cx, "clear", "trash-2", "", false, |s, _, _| {
                                let m = s.music.as_mut().unwrap();
                                m.stop();
                                m.queue.clear();
                                m.index = 0
                            })),
                    );
                    for (i, t) in m.queue.iter().enumerate() {
                        let active = m.index == i;
                        body = body.child(
                            row()
                                .id(("q", i))
                                .w_full()
                                .gap_1()
                                .cursor_pointer()
                                .child(self.art(t, 33., cx))
                                .child(
                                    col()
                                        .min_w_0()
                                        .flex_1()
                                        .child(bold(
                                            name(t).to_owned(),
                                            13.,
                                            if active { p.accent } else { p.fg },
                                        ))
                                        .child(text(field(t, "artist").to_owned(), 12., p.dim)),
                                )
                                .child(btn(cx, ("up", i), "arrow-up", "", false, move |s, _, _| {
                                    s.music.as_mut().unwrap().swap(i, i.saturating_sub(1))
                                }))
                                .child(btn(
                                    cx,
                                    ("down", i),
                                    "arrow-down",
                                    "",
                                    false,
                                    move |s, _, _| s.music.as_mut().unwrap().swap(i, i + 1),
                                ))
                                .child(btn(cx, ("del", i), "x", "", false, move |s, _, _| {
                                    s.music.as_mut().unwrap().remove(i)
                                }))
                                .on_click(cx.listener(move |s, _, _, cx| s.play(i, cx))),
                        )
                    }
                }
            } else {
                let current = self
                    .lyrics
                    .iter()
                    .rposition(|(t, _)| t.is_some_and(|n| n <= m.position));
                if self.lyrics.is_empty() {
                    body = body.child(text("Нет текста для этого трека", 14., p.dim))
                }
                for (i, (at, line)) in self.lyrics.iter().enumerate() {
                    let at = *at;
                    body = body.child(
                        div()
                            .id(("line", i))
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if current == Some(i) { p.accent } else { p.dim })
                            .cursor_pointer()
                            .child(line.clone())
                            .on_click(cx.listener(move |s, _, _, _| {
                                if let Some(t) = at {
                                    s.music.as_ref().unwrap().seek(t)
                                }
                            })),
                    )
                }
            }
        } else if k == "metadata" {
            body = body.child(div().child(field(&self.detail, "_text").to_owned()))
        } else if k == "editor" {
            body = self.edit_view(cx)
        } else if k == "picker" {
            body = self.picker(cx)
        } else {
            body = self.detail_panel(cx)
        }
        col()
            .h_full()
            .flex_shrink_0()
            .border_l_1()
            .border_color(p.line)
            .bg(p.nav)
            .child(
                row()
                    .p_3()
                    .pl_4()
                    .justify_between()
                    .child(bold(title.to_string(), 18., p.fg))
                    .child(btn(cx, "close-panel", "x", "", false, |s, _, _| {
                        s.drawer.clear()
                    })),
            )
            .child(
                col()
                    .id(SharedString::from(format!("drawer-{k}")))
                    .flex_1()
                    .overflow_y_scroll()
                    .px_4()
                    .pb_5()
                    .when(k == "editor" && !self.message.is_empty(), |d| {
                        d.child(
                            div()
                                .mb_2()
                                .text_color(p.accent)
                                .child(self.message.clone()),
                        )
                    })
                    .child(body.flex_shrink_0()),
            )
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
        let mut line = row().gap_1().flex_wrap();
        if !star.is_empty() {
            let fav = v["starred"] != false && !v["starred"].is_null();
            line = line.child(btn(cx, "favorite", "heart", "", fav, move |s, _, cx| {
                s.post(if fav { "unstar" } else { "star" }, json!({(star):id}), cx);
                s.data[key]["starred"] = json!(!fav)
            }));
            let id = encode(field(v, "id"));
            if key == "artist" {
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
        if key == "artist" {
            let id = encode(field(v, "id"));
            line = line.child(btn(
                cx,
                "artist-radio",
                "radio",
                "Радио",
                false,
                move |s, _, cx| {
                    s.go(
                        "Радио по артисту",
                        &format!("getSimilarSongs2?id={id}&count=30"),
                        cx,
                    )
                },
            ))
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
            .art(v, 144., cx)
            .id("expand")
            .cursor_pointer()
            .on_click(cx.listener(move |s, _, w, cx| {
                s.detail = s.data[key].clone();
                s.panel("cover", w, cx)
            }));
        row().gap_4().child(pic).child(info.child(line))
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
            .gap_2()
            .child(self.art(t, 300., cx))
            .child(bold(name(t).to_owned(), 18., p.fg))
            .child(text(field(t, "artist").to_owned(), 14., p.dim));
        if self.drawer == "track" || self.drawer == "info" && !self.route.starts_with("getArtist") {
            out = out.child(self.file_actions(cx))
        }
        if self.drawer == "track" {
            out = out
                .child(btn(
                    cx,
                    "next-in",
                    "list-start",
                    "Играть следующим",
                    false,
                    |s, _, _| {
                        let v = s.detail.clone();
                        s.enqueue(&[v], true)
                    },
                ))
                .child(btn(
                    cx,
                    "queue-in",
                    "list-end",
                    "Добавить в очередь",
                    false,
                    |s, _, _| {
                        let v = s.detail.clone();
                        s.enqueue(&[v], false)
                    },
                ));
            let mut stars = row().gap_1();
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
            out = out.child(stars);
            for (k, label, what) in [
                ("albumId", "К альбому", "getAlbum"),
                ("artistId", "К артисту", "getArtist"),
                ("id", "Похожие треки", "getSimilarSongs2"),
            ] {
                let id = encode(field(t, k));
                if !id.is_empty() {
                    out = out.child(btn(
                        cx,
                        k,
                        "chevron-right",
                        label,
                        false,
                        move |s, _, cx| s.go(label, &format!("{what}?id={id}"), cx),
                    ))
                }
            }
        }
        for k in ["biography", "notes"] {
            if let Some(value) = self.data["info"][k].as_str() {
                out = out.child(div().child(value.to_owned()))
            }
        }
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
            if !t[k].is_null() {
                out = out.child(div().text_color(p.dim).child(format!(
                        "{k}    {}",
                        t[k].as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| t[k].to_string())
                    )))
            }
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
