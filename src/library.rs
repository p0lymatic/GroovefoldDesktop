use super::*;
const SORTS: &[(&str, &str)] = &[
    ("Недавние", "recently_added"),
    ("По имени", "name"),
    ("Слушали", "play_date"),
    ("Частые", "play_count"),
    ("Рейтинг", "rating"),
    ("Случайные", "random"),
    ("Любимые", "starred"),
];
fn norm(song: &mut V) {
    if !song["mediaFileId"].is_null() {
        song["rowId"] = song["id"].take();
        song["id"] = song["mediaFileId"].take()
    }
    if song["coverArt"].is_null() && song["hasCoverArt"] != false {
        song["coverArt"] = json!(format!("mf-{}", field(song, "id")))
    }
    if song["userRating"].is_null() {
        song["userRating"] = song["rating"].clone()
    }
}
fn album(a: &mut V) {
    if a["coverArt"].is_null() {
        a["coverArt"] = json!(format!("al-{}", field(a, "id")))
    }
}
fn feed(api: &Api, path: &str) -> Result<V, String> {
    if let Some(dir) = path.strip_prefix("files/") {
        return api.request("music/list", Some(json!({"path":dir})));
    }
    if path == "integrations" {
        return Ok(
            json!({"lastfm":api.native("GET","lastfm/link",None).ok(),"listenbrainz":api.native("GET","listenbrainz/link",None).ok()}),
        );
    }
    if matches!(path, "soul-config" | "soul-queue") {
        return api.request(
            if path == "soul-config" {
                "soulseek/config"
            } else {
                "soulseek/queue"
            },
            Some(json!({})),
        );
    }
    if path == "home" {
        let list = api.request(&albums("newest", 0), None)?;
        return Ok(json!({"recent":list["albumList2"]["album"]}));
    }
    if path == "admin" || path == "soul" {
        return Ok(json!({}));
    }
    if path == "getGenres" {
        let mut v = api.request("getGenres", None)?;
        if let Ok(V::Array(all)) = api.native("GET", "genre?_end=10000", None) {
            let ids: HashMap<_, _> = all.iter().map(|g| (name(g), &g["id"])).collect();
            for g in v["genres"]["genre"].as_array_mut().into_iter().flatten() {
                if let Some(id) = ids.get(name(g)) {
                    g["id"] = (*id).clone()
                }
            }
        }
        return Ok(v);
    }
    if let Some(key) = path.strip_prefix("nd/") {
        return api.native("GET", key, None);
    }
    if let Some(folder) = path.strip_prefix("folders") {
        let prefix = folder.trim_start_matches('/');
        let mut dirs = std::collections::BTreeSet::new();
        let mut tracks = vec![];
        let mut previous = None;
        for i in 0.. {
            let page = api.native(
                "GET",
                &format!(
                    "song?_start={}&_end={}&_sort=path&_order=ASC",
                    i * 500,
                    (i + 1) * 500
                ),
                None,
            )?;
            let a = page.as_array().ok_or("Нет списка треков")?;
            let first = a.first().map(|t| field(t, "id").to_owned());
            if first.is_some() && previous == first {
                return Err("Сервер не поддерживает постраничный запрос файлов".into());
            }
            previous = first;
            for track in a {
                let name = field(track, "path");
                if let Some(path) = name.strip_prefix(prefix) {
                    if let Some((dir, _)) = path.split_once('/') {
                        dirs.insert(dir.to_string());
                    } else {
                        tracks.push(track.clone())
                    }
                }
            }
            if a.len() < 500 {
                break;
            }
        }
        return Ok(json!({"folders":dirs,"album":{"song":tracks}}));
    }
    let kind = path.split('?').next().unwrap();
    if matches!(kind, "albums" | "songs" | "artists") {
        let is_album = kind == "albums";
        let mut sort = if kind != "songs" { "name" } else { "title" };
        let mut desc = false;
        let mut query = String::new();
        let mut page = 0usize;
        if let Some((_, q)) = path.split_once('?') {
            for kv in q.split('&') {
                if let Some((k, v)) = kv.split_once('=') {
                    match k {
                        "page" => page = v.parse().unwrap_or_default(),
                        "sort" => sort = v,
                        "genre" => query.push_str(&format!("&genre_id={v}")),
                        "order" => desc = v == "desc",
                        _ => (),
                    }
                }
            }
        }
        if sort == "starred" {
            query.push_str("&starred=true");
            sort = "name"
        }
        if sort == "name" && kind == "songs" {
            sort = "title"
        }
        let n = if is_album { 36 } else { 60 };
        let key = kind.trim_end_matches('s');
        let order = if desc { "DESC" } else { "ASC" };
        let (mut rows, total) = api.native_page(
            "GET",
            &format!(
                "{key}?_sort={sort}&_order={order}&_start={}&_end={}{query}",
                n * page,
                n * (page + 1)
            ),
            None,
        )?;

        if is_album {
            for a in rows.as_array_mut().into_iter().flatten() {
                album(a)
            }
        }
        let more = total
            .map(|t| t > (page + 1) * n)
            .unwrap_or_else(|| rows.as_array().is_some_and(|v| v.len() == n));
        let mut res = json!({"page":page,"more":more,"total":total});
        if kind == "artists" {
            for a in rows.as_array_mut().into_iter().flatten() {
                if a["coverArt"].is_null() {
                    a["coverArt"] = json!(format!("ar-{}", field(a, "id")))
                }
            }
            res["artists"] = json!({"index":[{"artist":rows}]})
        } else if is_album {
            res["albumList2"] = json!({"album":rows})
        } else {
            res["album"] = json!({"song":rows})
        }
        return Ok(res);
    }
    if let Some(id) = path.strip_prefix("getPlaylist?id=") {
        let mut pl = api.native("GET", &format!("playlist/{id}"), None)?;
        pl["entry"] = api.native("GET", &format!("playlist/{id}/tracks?_end=1000"), None)?;
        return Ok(json!({"playlist":pl}));
    }
    let mut value = api.request(path, None)?;
    if let Some(id) = path.strip_prefix("getArtist?id=") {
        if let Ok(info) = api.request(&format!("getArtistInfo2?id={id}&count=8"), None) {
            value["info"] = info["artistInfo2"].clone()
        }
        if let Ok(top) = api.native(
            "GET",
            &format!("song?artist_id={id}&_sort=album&_order=ASC&_end=500"),
            None,
        ) {
            value["album"] = json!({"song":top})
        }
    }
    if let Some(id) = path.strip_prefix("getAlbum?id=")
        && let Ok(info) = api.request(&format!("getAlbumInfo2?id={id}"), None)
    {
        value["info"] = info["albumInfo"].clone()
    }
    Ok(value)
}
impl Deck {
    pub fn go(&mut self, title: &str, path: &str, cx: &mut Cx) {
        if self.route != path && !self.route.is_empty() {
            self.history.push((self.title.clone(), self.route.clone()));
            if self.history.len() > 60 {
                self.history.remove(0);
            }
        }
        self.title = title.into();
        self.route = path.into();
        self.drawer.clear();
        self.message.clear();
        self.refresh(cx)
    }
    pub fn back(&mut self, cx: &mut Cx) {
        if !self.drawer.is_empty() {
            self.drawer.clear()
        } else if let Some((t, r)) = self.history.pop() {
            self.title = t;
            self.route = r;
            self.refresh(cx)
        }
    }
    pub fn refresh(&mut self, cx: &mut Cx) {
        let Some(api) = self.api.clone() else { return };
        self.busy = true;
        self.revision += 1;
        let rev = self.revision;
        self.data = V::Null;
        self.cards.clear();
        self.offsets.clear();
        self.tracks = Arc::default();
        self.pending.clear();
        let route = self.route.clone();
        if route == "home" {
            for (key, kind) in [
                ("played", "recent"),
                ("popular", "frequent"),
                ("random", "random"),
                ("live", "now"),
            ] {
                let api = api.clone();
                work(
                    cx,
                    move || {
                        api.request(
                            &if kind == "now" {
                                "getNowPlaying".into()
                            } else {
                                albums(kind, 0)
                            },
                            None,
                        )
                    },
                    move |s, r, cx| {
                        if s.revision == rev
                            && let Ok(v) = r
                        {
                            let items = if kind == "now" {
                                &v["nowPlaying"]["entry"]
                            } else {
                                &v["albumList2"]["album"]
                            };
                            s.data[key] = items.clone();
                            s.prefetch(items, cx)
                        }
                    },
                )
            }
            if self.prefs["sync"] == true && self.music.as_ref().unwrap().queue.is_empty() {
                self.restore(cx)
            }
        }
        work(
            cx,
            move || feed(&api, &route),
            move |s, r, cx| {
                if s.revision != rev {
                    return;
                }
                s.busy = false;
                match r {
                    Err(e) => s.message = e,
                    Ok(mut v) => {
                        if s.route == "home" {
                            for key in ["live", "played", "random", "popular"] {
                                v[key] = s.data[key].take()
                            }
                            s.prefetch(&v["recent"], cx)
                        }
                        let mut cards = groups(&v);
                        let mut tracks = vec![];
                        cards.retain_mut(|(kind, items)| {
                            if *kind == "Треки" {
                                tracks.append(items);
                                false
                            } else {
                                true
                            }
                        });
                        if let Some(list) = v["info"]["similarArtist"].as_array() {
                            cards.push(("Похожие", list.clone()))
                        }
                        for t in &mut tracks {
                            norm(t)
                        }
                        s.prefetch(&v["album"], cx);
                        s.prefetch(&v["artist"], cx);
                        for (_, a) in &cards {
                            for item in a.iter().take(60) {
                                s.prefetch(item, cx)
                            }
                        }
                        for t in tracks.iter().take(35) {
                            s.prefetch(t, cx)
                        }
                        s.data = v;
                        s.tracks = Arc::new(tracks);
                        s.cards = cards;
                    }
                }
            },
        );
        cx.notify()
    }
    pub fn live(&mut self, cx: &mut Cx) {
        let Some(api) = self.api.clone() else { return };
        let session = self.session;
        work(
            cx,
            move || api.request("getNowPlaying", None),
            move |s, r, cx| {
                if s.session != session {
                    return;
                }
                if let Ok(v) = r {
                    let rows = songs(&v["nowPlaying"]["entry"]);
                    if s.route == "getNowPlaying" {
                        s.tracks = Arc::new(rows.clone())
                    }
                    if s.route == "home" {
                        s.data["live"] = json!(rows)
                    }
                    if !s.follow.is_empty()
                        && let Some(item) = rows.iter().find(|t| field(t, "username") == s.follow)
                        && let Some(m) = s.music.as_mut()
                        && m.current().is_none_or(|cur| cur["id"] != item["id"])
                    {
                        m.queue = vec![item.clone()];
                        s.start(0, false, cx)
                    }
                }
            },
        )
    }
    pub fn restore(&self, cx: &mut Cx) {
        let Some(api) = self.api.clone() else { return };
        let session = self.session;
        work(
            cx,
            move || api.native("GET", "queue", None),
            move |s, r, cx| {
                if s.session == session
                    && let (Some(m), Ok(v)) = (&mut s.music, r)
                    && m.queue.is_empty()
                {
                    m.queue = songs(&v["items"]);
                    for t in &mut m.queue {
                        norm(t)
                    }
                    m.index = (v["current"].as_u64().unwrap_or(0) as usize)
                        .min(m.queue.len().saturating_sub(1));
                    s.prefetch(&v["items"], cx)
                }
            },
        )
    }
    pub fn prefetch(&mut self, v: &V, cx: &mut Cx) {
        let items = v
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(v));
        for item in items.iter().take(36) {
            let id = field(item, "coverArt");
            if !id.is_empty()
                && !self.covers.contains_key(id)
                && !self.loading.contains(id)
                && !self.pending.iter().any(|k| k == id)
            {
                self.pending.push_back(id.into())
            }
        }
        self.pump(cx)
    }
    fn pump(&mut self, cx: &mut Cx) {
        while self.loading.len() < 4 {
            let Some(id) = self.pending.pop_front() else {
                break;
            };
            let Some(api) = self.api.clone() else { return };
            self.loading.insert(id.clone());
            let session = self.session;
            let path = format!("getCoverArt?id={}&size=384", encode(&id));
            work(
                cx,
                move || api.fetch(&path, None),
                move |s, r, cx| {
                    if session != s.session {
                        return;
                    }
                    s.loading.remove(&id);
                    if let Ok((bytes, _)) = r {
                        let format = if bytes.starts_with(b"\x89PNG") {
                            ImageFormat::Png
                        } else if bytes.starts_with(b"RIFF") {
                            ImageFormat::Webp
                        } else {
                            ImageFormat::Jpeg
                        };
                        if s.order.len() >= 96
                            && let Some(old) = s.order.pop_front()
                        {
                            s.covers.remove(&old);
                            s.cover_tints.remove(&old);
                        }
                        s.order.push_back(id.clone());
                        s.covers
                            .insert(id, Arc::new(Image::from_bytes(format, bytes)));
                    }
                    s.pump(cx)
                },
            )
        }
    }
    pub fn art(&self, v: &V, n: f32, cx: &Cx) -> Div {
        self.art_styled(v, n, false, cx)
    }
    pub fn art_styled(&self, v: &V, n: f32, round: bool, cx: &Cx) -> Div {
        let p = paint(cx);
        let radius = (n * 0.085).clamp(6., 16.);
        let base = row()
            .size(px(n))
            .flex_shrink_0()
            .when(round, |d| d.rounded_full())
            .when(!round, |d| d.rounded(px(radius)))
            .overflow_hidden()
            .justify_center()
            .bg(p.card)
            .border_1()
            .border_color(p.fg.opacity(if p.dark { 0.08 } else { 0.10 }));
        if let Some(image) = self.covers.get(field(v, "coverArt")) {
            base.child(
                img(image.clone())
                    .size_full()
                    .when(round, |d| d.rounded_full())
                    .when(!round, |d| d.rounded(px(radius)))
                    .object_fit(ObjectFit::Cover),
            )
        } else {
            base.text_color(p.dim.opacity(0.52))
                .child(icon("disc-3", n * 0.46))
        }
    }
    pub fn play_list(&mut self, tracks: &[V], i: usize, cx: &mut Cx) {
        if tracks.is_empty() {
            return;
        }
        self.music.as_mut().unwrap().queue = tracks.to_vec();
        self.play(i, cx)
    }
    pub fn enqueue(&mut self, tracks: &[V], next: bool) {
        let p = self.music.as_mut().unwrap();
        let at = if next {
            (p.index + 1).min(p.queue.len())
        } else {
            p.queue.len()
        };
        p.queue.splice(at..at, tracks.iter().cloned());
        p.change();
        self.notify_message("Добавлено в очередь")
    }
    pub fn album_action(&mut self, v: &V, action: &str, cx: &mut Cx) {
        let id = encode(field(v, "id"));
        let api = self.api.clone().unwrap();
        let act = action.to_owned();
        let session = self.session;
        work(
            cx,
            move || api.request(&format!("getAlbum?id={id}"), None),
            move |s, r, cx| {
                if s.session != session {
                    return;
                }
                match r {
                    Ok(v) => {
                        let tracks = songs(&v["album"]["song"]);
                        if act == "queue" {
                            s.enqueue(&tracks, false)
                        } else {
                            s.play_list(&tracks, 0, cx)
                        }
                    }
                    Err(e) => s.message = e,
                }
            },
        )
    }
    fn hero(&self, v: &V, width: f32, ambient: Hsla, cx: &Cx) -> Div {
        let p = paint(cx);
        let hero_accent = if p.glow { ambient } else { p.accent };
        let n: f32 = if width > 750. { 188. } else { 128. };
        let v = Arc::new(v.clone());
        let a = v.clone();
        let b = v.clone();
        let c = v.clone();
        let year = v["year"]
            .as_u64()
            .map(|t| format!("   ·   {t}"))
            .unwrap_or_default();
        let artist = field(&v, "artist");
        let open = move |s: &mut Deck, _: &mut Window, cx: &mut Cx| {
            s.go(
                name(&a),
                &format!("getAlbum?id={}", encode(field(&a, "id"))),
                cx,
            )
        };
        let mut actions = row().gap(px(10.)).mt_3().child(
            primary(
                btn(
                    cx,
                    "hero-play",
                    "play",
                    "Слушать",
                    false,
                    move |s, _, cx| s.album_action(&b, "play", cx),
                ),
                p,
            )
            .px_5()
            .rounded_full()
            .h(px(36.))
            .when(p.glow, |d| {
                d.shadow(vec![BoxShadow {
                    color: p.accent.opacity(0.32),
                    offset: point(px(0.), px(4.)),
                    blur_radius: px(14.),
                    spread_radius: px(0.),
                    inset: false,
                }])
            }),
        );
        if width > 530. {
            actions = actions.child(
                btn(cx, "hero-open", "disc-3", "Альбом", false, open.clone())
                    .bg(p.fg.opacity(if p.dark { 0.08 } else { 0.07 }))
                    .border_1()
                    .border_color(p.line)
                    .text_color(p.fg)
                    .px_4()
                    .rounded_full()
                    .h(px(36.)),
            )
        }
        actions = actions.child(
            btn(cx, "hero-queue", "list-plus", "", false, move |s, _, cx| {
                s.album_action(&c, "queue", cx)
            })
            .rounded_full()
            .size(px(36.))
            .px_0()
            .bg(p.fg.opacity(if p.dark { 0.08 } else { 0.07 }))
            .border_1()
            .border_color(p.line)
            .tooltip(|w, cx| {
                gpui_component::tooltip::Tooltip::new("Добавить в очередь").build(w, cx)
            }),
        );
        let left = row()
            .relative()
            .flex_shrink_0()
            .id("cover-of-day")
            .cursor_pointer()
            .rounded(px((n * 0.085).clamp(6., 16.)))
            .shadow(vec![BoxShadow {
                color: black().opacity(if p.dark { 0.42 } else { 0.16 }),
                offset: point(px(0.), px(12.)),
                blur_radius: px(28.),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(self.art(&v, n, cx))
            .on_click(cx.listener(move |s, _, w, cx| open(s, w, cx)));
        let info = col()
            .min_w_0()
            .flex_1()
            .gap(px(5.))
            .child(
                row()
                    .gap_2()
                    .text_color(p.accent)
                    .child(icon("audio-lines", 15.))
                    .child(bold("АЛЬБОМ ДНЯ", 11., p.accent)),
            )
            .child(bold(
                name(&v).to_owned(),
                if width > 720. { 36. } else { 24. },
                p.fg,
            ))
            .child(text(format!("{artist}{year}"), 15., p.dim))
            .child(actions);
        let mut base = row()
            .relative()
            .w_full()
            .gap(px(if width > 700. { 30. } else { 16. }))
            .p(px(if width > 600. { 24. } else { 16. }))
            .rounded(px(18.))
            .border_1()
            .border_color(if p.orbit && p.transparent {
                p.glass_edge
            } else {
                p.line
            })
            .overflow_hidden()
            .flex_shrink_0()
            .bg(linear_gradient(
                112.,
                linear_color_stop(
                    hero_accent.opacity(if self.layout() == 1 {
                        0.26
                    } else if p.frost {
                        0.20
                    } else {
                        0.15
                    }),
                    0.,
                ),
                linear_color_stop(p.card.opacity(if p.transparent { 0.42 } else { 0.50 }), 1.),
            ))
            .when(p.frost, |d| {
                d.shadow(vec![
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
            });
        if width > 710. {
            for i in 0..15 {
                base = base.child(
                    div()
                        .absolute()
                        .right(px(-165. + i as f32 * 7.))
                        .top(px(-115. + i as f32 * 7.))
                        .size(px(470. - i as f32 * 14.))
                        .rounded_full()
                        .border_1()
                        .border_color(hero_accent.opacity(0.11)),
                )
            }
        }
        if self.layout() == 2 {
            base.child(info).child(left)
        } else {
            base.child(left).child(info)
        }
    }
    fn grid(
        &self,
        items: &[V],
        kind: &str,
        key: &'static str,
        width: f32,
        limit: bool,
        cx: &Cx,
    ) -> Div {
        let p = paint(cx);
        let list = self.prefs["list"] == true && !limit;
        let gap_px = 18.0f32;
        let columns = if list {
            1
        } else {
            ((width + gap_px) / 168.).floor().clamp(2., 9.) as usize
        };
        let n = if list {
            48.
        } else {
            ((width - (columns - 1) as f32 * gap_px) / columns as f32).floor()
        };
        let row_gap = if columns > 1 {
            ((width - columns as f32 * n) / (columns - 1) as f32).max(gap_px)
        } else {
            gap_px
        };
        let start = if limit {
            0
        } else {
            *self.offsets.get(kind).unwrap_or(&0)
        };
        let slice: Vec<&V> = items
            .iter()
            .skip(start)
            .take(if limit { columns } else { 48 })
            .collect();

        let mut out = col()
            .gap(px(if list { 6. } else { 20. }))
            .w_full()
            .flex_shrink_0();
        let can_quick_play = kind == "Альбомы";

        for (r_idx, chunk) in slice.chunks(columns).enumerate() {
            let full_row = !list && chunk.len() == columns && columns > 1;
            let mut line_row = div()
                .flex()
                .when(list, |d| d.flex_col().gap(px(4.)))
                .when(!list, |d| {
                    let d = d.flex_row().items_start();
                    if full_row {
                        d.justify_between()
                    } else {
                        d.gap(px(row_gap))
                    }
                })
                .w_full()
                .flex_shrink_0();

            for (c_idx, v) in chunk.iter().enumerate() {
                let i = r_idx * columns + c_idx;
                let id = encode(field(v, "id"));
                let title = name(v).to_owned();
                let path = match kind {
                    "Артисты" | "Похожие" => format!("getArtist?id={id}"),
                    "Жанры" if !id.is_empty() => format!("songs?genre={id}"),
                    "Жанры" => format!("getSongsByGenre?count=100&genre={}", encode(&title)),
                    "Плейлисты" => format!("getPlaylist?id={id}"),
                    _ => format!("getAlbum?id={id}"),
                };
                let grp: SharedString = format!("card-{key}-{kind}-{i}").into();
                let grp_play = grp.clone();
                let mut tile = div()
                    .flex()
                    .id(SharedString::from(format!("{key}-{kind}-{i}")))
                    .group(grp)
                    .min_w_0()
                    .flex_shrink_0()
                    .rounded(px(12.))
                    .cursor_pointer()
                    .gap(px(8.))
                    .when(list, |d| d.flex_row().items_center().w_full().p(px(6.)))
                    .when(!list, |d| d.flex_col().w(px(n)))
                    .hover(move |d| {
                        if list {
                            d.bg(p.card.opacity(0.65))
                        } else {
                            d.text_color(p.accent)
                        }
                    });

                if kind == "Жанры" {
                    tile = tile
                        .bg(p.card.opacity(if p.transparent { 0.60 } else { 0.85 }))
                        .border_1()
                        .border_color(if p.transparent { p.glass_edge } else { p.line })
                        .p_3()
                        .child(
                            row()
                                .gap_2()
                                .text_color(p.accent)
                                .child(icon("tag", 16.))
                                .child(text(format!("{} треков", v["songCount"]), 12., p.dim)),
                        )
                } else {
                    let is_round = kind == "Артисты" || kind == "Похожие";
                    let mut art_box = div()
                        .relative()
                        .size(px(n))
                        .flex_shrink_0()
                        .child(self.art_styled(v, n, is_round, cx));
                    if can_quick_play && !list && n >= 110. {
                        let album_v = (*v).clone();
                        art_box = art_box.child(
                            row()
                                .id(SharedString::from(format!("qplay-{key}-{i}")))
                                .absolute()
                                .right(px(8.))
                                .bottom(px(8.))
                                .size(px(34.))
                                .justify_center()
                                .rounded_full()
                                .bg(p.accent)
                                .text_color(p.on)
                                .opacity(0.)
                                .group_hover(grp_play, |s| s.opacity(1.))
                                .shadow(vec![BoxShadow {
                                    color: black().opacity(0.42),
                                    offset: point(px(0.), px(4.)),
                                    blur_radius: px(12.),
                                    spread_radius: px(0.),
                                    inset: false,
                                }])
                                .child(icon("play", 15.))
                                .on_mouse_down(MouseButton::Left, |_, w, cx| {
                                    w.prevent_default();
                                    cx.stop_propagation()
                                })
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    cx.stop_propagation();
                                    s.album_action(&album_v, "play", cx);
                                })),
                        );
                    }
                    tile = tile.child(art_box);
                }

                let caption = match kind {
                    "Плейлисты" => format!("{} треков", v["songCount"]),
                    "Артисты" => format!("{} альбомов", v["albumCount"]),
                    _ => field(v, "artist").into(),
                };
                let tile = tile
                    .child(
                        col()
                            .min_w_0()
                            .gap(px(2.))
                            .px(px(2.))
                            .child(bold(title.clone(), 13.5, p.fg))
                            .when(!caption.is_empty(), |d| d.child(text(caption, 12.5, p.dim))),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.go(&title, &path, cx)));

                if r_idx == 0 && limit && c_idx < 8 {
                    line_row = line_row.child(self.stagger_enter(
                        SharedString::from(format!("st-{}-{key}-{i}", self.revision)),
                        c_idx,
                        div().child(tile),
                        10.,
                    ));
                } else {
                    line_row = line_row.child(tile);
                }
            }
            out = out.child(line_row);
        }

        if !limit && items.len() > 48 {
            let mut controls = row().w_full().gap_2();
            for (prev, glyph, label) in [
                (true, "chevron-left", "Назад"),
                (false, "chevron-right", "Далее"),
            ] {
                if prev && start == 0 || !prev && start + 48 >= items.len() {
                    continue;
                }
                let next = if prev { start - 48 } else { start + 48 };
                let k = kind.to_owned();
                controls = controls.child(btn(
                    cx,
                    SharedString::from(format!("page-{kind}-{label}")),
                    glyph,
                    label,
                    false,
                    move |s, _, cx| {
                        s.offsets.insert(k.clone(), next);
                        if let Some((_, a)) = s.cards.iter().find(|(title, _)| *title == k) {
                            let items = a.iter().skip(next).take(48).cloned().collect::<Vec<_>>();
                            for item in items {
                                s.prefetch(&item, cx)
                            }
                        }
                    },
                ))
            }
            out = out.child(controls)
        }
        out
    }
    fn track_rows(&self, tracks: Arc<Vec<V>>, width: f32, cx: &Cx) -> Div {
        let p = paint(cx);
        let mut out = col().w_full().gap(px(2.)).flex_shrink_0();
        let mut disc = 0;
        let is_playing_now = self.music.as_ref().is_some_and(|m| m.active && !m.paused);
        for (i, t) in tracks
            .iter()
            .enumerate()
            .take(self.prefs["limit"].as_u64().unwrap_or(100) as usize)
        {
            let d = t["discNumber"].as_u64().unwrap_or(1);
            if self.route.starts_with("getAlbum?") && d != disc {
                disc = d;
                if d > 1 {
                    out = out.child(bold(format!("Диск {d}"), 15., p.dim).py_3())
                }
            }
            let tr = tracks.clone();
            let active = self
                .music
                .as_ref()
                .and_then(|m| m.current())
                .is_some_and(|v| v["id"] == t["id"]);
            let artist = if let Some(user) = t["username"].as_str() {
                format!("{}   ·   {user}", field(t, "artist"))
            } else {
                field(t, "artist").into()
            };
            let lead = row()
                .w(px(26.))
                .justify_center()
                .flex_shrink_0()
                .child(if active {
                    equalizer(("tr-eq", i), is_playing_now, p.accent, self.reduce_motion())
                        .into_any_element()
                } else {
                    text(format!("{:02}", i + 1), 12., p.dim).into_any_element()
                });
            let mut r = row()
                .id(("track", i))
                .w_full()
                .py_2()
                .px_3()
                .gap_3()
                .cursor_pointer()
                .rounded(px(10.))
                .when(active, |r| {
                    r.bg(p.accent.opacity(0.11))
                        .border_1()
                        .border_color(p.accent.opacity(0.24))
                })
                .hover(move |r| r.bg(p.card.opacity(0.75)))
                .child(lead)
                .child(self.art(t, 38., cx))
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .child(bold(
                            name(t).to_owned(),
                            14.,
                            if active { p.accent } else { p.fg },
                        ))
                        .child(text(artist, 12., p.dim)),
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.play_list(&tr, i, cx);
                    cx.notify()
                }));
            if let Some(user) = t["username"].as_str() {
                let user = user.to_string();
                let follows = self.follow == user;
                let tr = tracks.clone();
                r = r.child(btn(
                    cx,
                    ("follow", i),
                    "activity",
                    if follows {
                        "Отписаться"
                    } else {
                        "Следить"
                    },
                    follows,
                    move |s, _, cx| {
                        if follows {
                            s.follow.clear()
                        } else {
                            s.play_list(&tr[i..=i], 0, cx);
                            s.follow = user.clone()
                        }
                    },
                ))
            } else if width > 740. {
                r = r.child(text(field(t, "album").to_owned(), 13., p.dim).w(relative(0.22)))
            }
            let fav = !t["starred"].is_null() && t["starred"] != false;
            if width > 540. && self.route != "home" {
                let id = t["id"].clone();
                r = r.child(btn(cx, ("love", i), "heart", "", fav, move |s, _, cx| {
                    s.post(if fav { "unstar" } else { "star" }, json!({"id":id}), cx);
                    if let Some(song) = Arc::make_mut(&mut s.tracks).get_mut(i) {
                        song["starred"] = json!(!fav)
                    }
                }));
                let tr = tracks.clone();
                r = r.child(btn(
                    cx,
                    ("add", i),
                    "list-plus",
                    "",
                    false,
                    move |s, _, _| s.enqueue(&tr[i..=i], false),
                ));
            }
            let tr = tracks.clone();
            r = r
                .child(row().w(px(44.)).justify_end().flex_shrink_0().child(text(
                    time(t["duration"].as_f64().unwrap_or_default()),
                    12.,
                    p.dim,
                )))
                .child(btn(
                    cx,
                    ("more", i),
                    "ellipsis",
                    "",
                    false,
                    move |s, w, cx| {
                        s.detail = tr[i].clone();
                        s.detail["_index"] = json!(i);
                        s.panel("track", w, cx)
                    },
                ));
            out = out.child(r)
        }
        out
    }
    pub fn content(&self, width: f32, ambient: Hsla, cx: &mut Cx) -> Div {
        let p = paint(cx);
        let pad = if width > 680. { 28. } else { 16. };
        let width = (width - pad * 2. - 4.).max(200.);
        let mut page = col()
            .id(("page", self.revision as usize))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p(px(pad))
            .gap_4();
        let mut title = row()
            .gap_2()
            .w_full()
            .flex_shrink_0()
            .when(self.route.starts_with("soul"), |r| {
                r.text_color(p.accent).child(icon("soulseek", 25.))
            })
            .child(bold(self.title.clone(), 26., p.fg).flex_1());
        if self.route == "home" {
            title = title.child(
                btn(cx, "mix", "shuffle", "Микс", false, |s, _, cx| {
                    s.go("Микс", "getRandomSongs?size=60", cx)
                })
                .bg(p.card)
                .border_1()
                .border_color(if p.transparent { p.glass_edge } else { p.line }),
            )
        } else if !self.cards.is_empty() {
            title = title.child(btn(
                cx,
                "grid",
                if self.prefs["list"] == true {
                    "layout-grid"
                } else {
                    "list"
                },
                "",
                false,
                |s, _, _| {
                    s.prefs["list"] = json!(s.prefs["list"] != true);
                    s.persist()
                },
            ))
        }
        page = page.child(title);
        if self.busy {
            let mut skel = col().w_full().gap_5();
            if self.route == "home" {
                skel = skel.child(self.skeleton_line("sk-hero", 1.0, 220., p.card));
                let cols = ((width + 18.) / 168.).floor().clamp(2., 7.) as usize;
                let n = ((width - (cols - 1) as f32 * 18.) / cols as f32).floor();
                let mut cards = row().w_full().justify_between();
                for i in 0..cols {
                    cards = cards.child(
                        col()
                            .w(px(n))
                            .gap_2()
                            .child(self.skeleton_line(("sk-c", i), 1.0, n, p.card))
                            .child(self.skeleton_line(("sk-t", i), 0.72, 14., p.card))
                            .child(self.skeleton_line(("sk-s", i), 0.48, 12., p.card.opacity(0.7))),
                    );
                }
                skel = skel
                    .child(self.skeleton_line("sk-h1", 0.24, 20., p.card))
                    .child(cards);
            } else {
                for i in 0usize..7 {
                    skel = skel.child(self.skeleton_line(
                        ("sk-r", i),
                        if i % 2 == 0 { 1.0 } else { 0.92 },
                        46.,
                        p.card.opacity(0.78),
                    ));
                }
            }
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(page.child(skel));
        }
        let v = &self.data;
        if self.route == "home" {
            let list = songs(&v["recent"]);
            if !list.is_empty() {
                let day = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    / 86400;
                page = page.child(self.hero(&list[day as usize % list.len()], width, ambient, cx))
            }
            if let Some(live) = v["live"].as_array()
                && !live.is_empty()
            {
                page = page
                    .child(bold("Сейчас слушают", 18., p.fg))
                    .child(self.track_rows(
                        Arc::new(live.iter().take(2).cloned().collect()),
                        width,
                        cx,
                    ))
            }
            for (label, k, order) in [
                ("Недавно добавленные", "recent", "recently_added"),
                ("Недавно слушали", "played", "play_date"),
                ("Часто слушаете", "popular", "play_count"),
                ("Откройте для себя", "random", "random"),
            ] {
                if let Some(items) = v[k].as_array()
                    && !items.is_empty()
                {
                    page = page
                        .child(
                            row()
                                .mt_1()
                                .justify_between()
                                .flex_shrink_0()
                                .child(bold(label, 19., p.fg))
                                .child(btn(
                                    cx,
                                    k,
                                    "chevron-right",
                                    "Все",
                                    false,
                                    move |s, _, cx| {
                                        s.go(
                                            "Альбомы",
                                            &format!("albums?sort={order}&order=desc"),
                                            cx,
                                        )
                                    },
                                )),
                        )
                        .child(self.grid(items, "Альбомы", k, width, true, cx))
                }
            }
        } else {
            if self.route.starts_with("albums")
                || self.route.starts_with("songs")
                || self.route.starts_with("artists")
            {
                let root = self.route.split('?').next().unwrap().to_string();
                let genre = self
                    .route
                    .split(['?', '&'])
                    .find_map(|s| s.strip_prefix("genre="));
                let mut filters = row().gap_1().flex_wrap().flex_shrink_0();
                if let Some(id) = genre {
                    let other = if root == "albums" { "songs" } else { "albums" };
                    let target = format!("{other}?genre={id}");
                    filters = filters.child(btn(
                        cx,
                        "by-genre",
                        "tag",
                        if root == "albums" {
                            "Треки жанра"
                        } else {
                            "Альбомы жанра"
                        },
                        true,
                        move |s, _, cx| s.go(&s.title.clone(), &target, cx),
                    ))
                }
                for (i, &(label, sort)) in SORTS.iter().enumerate() {
                    let extra = genre.map(|id| format!("&genre={id}")).unwrap_or_default();
                    let root = root.clone();
                    let selected = self.route.contains(&format!("sort={sort}"));
                    filters = filters.child(btn(
                        cx,
                        ("sort", i),
                        "",
                        label,
                        selected,
                        move |s, _, cx| {
                            let order = if selected && s.route.contains("order=desc")
                                || !selected && sort == "name"
                            {
                                "asc"
                            } else {
                                "desc"
                            };
                            s.go(
                                &s.title.clone(),
                                &format!("{root}?sort={sort}&order={order}{extra}"),
                                cx,
                            )
                        },
                    ))
                }
                page = page.child(filters)
            }
            if let Some(folders) = v["folders"].as_array() {
                for (i, dir) in folders.iter().enumerate() {
                    let dir = dir.as_str().unwrap_or_default().to_owned();
                    let name = dir.clone();
                    page = page.child(
                        btn(cx, ("dir", i), "folder", &name, false, move |s, _, cx| {
                            s.go(
                                &dir,
                                &format!("{}/{dir}", s.route.trim_end_matches('/')),
                                cx,
                            )
                        })
                        .justify_start(),
                    )
                }
            }
            if self.route.starts_with("getArtist?")
                || self.route.starts_with("getAlbum?")
                || self.route.starts_with("getPlaylist?")
            {
                page = page.child(self.summary(cx))
            }
            for (kind, items) in &self.cards {
                page = page
                    .child(bold(*kind, 18., p.fg))
                    .child(self.grid(items, kind, "grid", width, false, cx))
            }
            if !self.tracks.is_empty() {
                let tr = self.tracks.clone();
                let mut actions = row().gap_2().flex_shrink_0().child(primary(
                    btn(
                        cx,
                        "listen",
                        "play",
                        "Слушать",
                        false,
                        move |s, _, cx| s.play_list(&tr, 0, cx),
                    ),
                    p,
                ));
                let tr = self.tracks.clone();
                actions = actions.child(btn(
                    cx,
                    "enqueue",
                    "list-plus",
                    "В очередь",
                    false,
                    move |s, _, _| s.enqueue(&tr, false),
                ));
                actions = actions.child(btn(
                    cx,
                    "mix-page",
                    "shuffle",
                    if width > 530. {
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
                ));
                page = page
                    .child(actions)
                    .child(self.track_rows(self.tracks.clone(), width, cx));
                if self.tracks.len() > self.prefs["limit"].as_u64().unwrap_or(100) as usize {
                    page = page.child(btn(
                        cx,
                        "more-tracks",
                        "plus",
                        "Показать ещё",
                        false,
                        |s, _, _| {
                            s.prefs["limit"] = json!(s.prefs["limit"].as_u64().unwrap_or(100) + 100)
                        },
                    ))
                }
            }
            if self.route.starts_with("search3?") && self.tracks.len() == 50 {
                let next = self
                    .route
                    .split("songOffset=")
                    .nth(1)
                    .and_then(|v| v.split('&').next())
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or_default()
                    + 50;
                let path = format!(
                    "{}songOffset={next}&albumCount=0&artistCount=0",
                    self.route.split("songOffset=").next().unwrap()
                );
                page = page.child(btn(
                    cx,
                    "more-search",
                    "chevron-right",
                    "Ещё треки",
                    false,
                    move |s, _, cx| s.go(&s.title.clone(), &path, cx),
                ))
            }
            if v["more"] == true {
                let page_no = v["page"].as_u64().unwrap_or(0) + 1;
                page = page.child(btn(
                    cx,
                    "next-page",
                    "chevron-right",
                    "Следующая страница",
                    false,
                    move |s, _, cx| {
                        let base = s
                            .route
                            .split("&page=")
                            .next()
                            .unwrap()
                            .split("?page=")
                            .next()
                            .unwrap();
                        let sep = if base.contains('?') { "&" } else { "?" };
                        s.go(&s.title.clone(), &format!("{base}{sep}page={page_no}"), cx)
                    },
                ))
            }
            page = page.child(self.extra(cx));
        }
        div().flex().flex_col().flex_1().min_h_0().child(page)
    }
}
