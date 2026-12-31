use super::*;
fn fields(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "tags" => &[
            ("title", "Название"),
            ("artist", "Исполнитель"),
            ("album", "Альбом"),
            ("albumartist", "Исполнитель альбома"),
            ("genre", "Жанр"),
            ("date", "Дата"),
            ("tracknumber", "Номер трека"),
        ],
        "playlist" => &[
            ("name", "Название"),
            ("comment", "Описание"),
            ("public", "Публичный"),
        ],
        "radio" => &[
            ("name", "Станция"),
            ("streamUrl", "URL потока"),
            ("homePageUrl", "Сайт"),
        ],
        "share" => &[
            ("description", "Описание"),
            ("expires", "До даты ГГГГ-ММ-ДД"),
            ("downloadable", "Разрешить скачивание"),
        ],
        "user" => &[
            ("userName", "Логин"),
            ("name", "Имя"),
            ("email", "Email"),
            ("password", "Пароль"),
            ("isAdmin", "Администратор"),
        ],
        "player" => &[
            ("transcodingId", "ID транскодера"),
            ("maxBitRate", "Битрейт"),
            ("scrobbleEnabled", "Скробблинг"),
            ("reportRealPath", "Полный путь"),
        ],
        "listenbrainz/link" => &[("token", "Токен ListenBrainz")],
        "soul" => &[
            ("url", "Адрес slskd"),
            ("key", "Ключ API"),
            ("users", "Логины через запятую"),
            ("enabled", "Включить Soulseek"),
        ],
        "query" => &[("query", "Артист, трек или альбом")],
        "custom" => &[
            ("base", "Фон"),
            ("nav", "Боковая панель"),
            ("card", "Карточки"),
            ("fg", "Текст"),
            ("dim", "Вторичный текст"),
            ("accent", "Акцент"),
        ],
        _ => &[],
    }
}
fn decode_segment(s: &str) -> String {
    url::form_urlencoded::parse(format!("k={s}").as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| s.to_owned())
}
fn subsonic_change(api: &Api, verb: &str, path: &str, body: V) -> Result<V, String> {
    match (verb, path) {
        ("POST", "playlist") => {
            let mut req = json!({"name": body["name"]});
            if body["_ids"].as_array().is_some_and(|a| !a.is_empty()) {
                req["songId"] = body["_ids"].clone();
            }
            let r = api.request("createPlaylist", Some(req))?;
            let pl = r["playlist"].clone();
            let pid = field(&pl, "id");
            if !pid.is_empty()
                && (!field(&body, "comment").is_empty() || body["public"].is_boolean())
            {
                let mut upd = json!({"playlistId": pid});
                if !field(&body, "comment").is_empty() {
                    upd["comment"] = body["comment"].clone();
                }
                if body["public"].is_boolean() {
                    upd["public"] = body["public"].clone();
                }
                api.request("updatePlaylist", Some(upd))?;
            }
            Ok(pl)
        }
        ("POST", "radio") => {
            let mut req = json!({"streamUrl": body["streamUrl"], "name": body["name"]});
            if !field(&body, "homePageUrl").is_empty() {
                req["homepageUrl"] = body["homePageUrl"].clone();
            }
            api.request("createInternetRadioStation", Some(req))
        }
        ("POST", "share") => {
            let mut req = json!({"id": body["resourceIds"]});
            if !field(&body, "description").is_empty() {
                req["description"] = body["description"].clone();
            }
            let r = api.request("createShare", Some(req))?;
            Ok(r["shares"]["share"][0].clone())
        }
        _ => {
            if let Some(rest) = path.strip_prefix("playlist/") {
                if let Some((raw_id, query)) = rest.split_once("/tracks") {
                    let pid = decode_segment(raw_id);
                    if verb == "POST" {
                        return api.request(
                            "updatePlaylist",
                            Some(json!({"playlistId": pid, "songIdToAdd": body["ids"]})),
                        );
                    }
                    if verb == "DELETE"
                        && let Some(idx) = query.strip_prefix("?index=")
                    {
                        return api.request(
                            "updatePlaylist",
                            Some(json!({"playlistId": pid, "songIndexToRemove": idx})),
                        );
                    }
                } else if !rest.contains('/') {
                    let pid = decode_segment(rest);
                    if verb == "PUT" {
                        let mut req = json!({"playlistId": pid});
                        for k in ["name", "comment", "public"] {
                            if !body[k].is_null() {
                                req[k] = body[k].clone();
                            }
                        }
                        return api.request("updatePlaylist", Some(req));
                    }
                    if verb == "DELETE" {
                        return api.request("deletePlaylist", Some(json!({"id": pid})));
                    }
                }
            } else if let Some(raw_id) = path.strip_prefix("radio/") {
                let id = decode_segment(raw_id);
                if verb == "PUT" {
                    let mut req =
                        json!({"id": id, "streamUrl": body["streamUrl"], "name": body["name"]});
                    if !field(&body, "homePageUrl").is_empty() {
                        req["homepageUrl"] = body["homePageUrl"].clone();
                    }
                    return api.request("updateInternetRadioStation", Some(req));
                }
                if verb == "DELETE" {
                    return api.request("deleteInternetRadioStation", Some(json!({"id": id})));
                }
            } else if let Some(raw_id) = path.strip_prefix("share/") {
                let id = decode_segment(raw_id);
                if verb == "PUT" {
                    return api.request(
                        "updateShare",
                        Some(json!({"id": id, "description": body["description"]})),
                    );
                }
                if verb == "DELETE" {
                    return api.request("deleteShare", Some(json!({"id": id})));
                }
            }
            Err("Эта функция недоступна в режиме Subsonic".into())
        }
    }
}
fn flag(k: &str) -> bool {
    matches!(
        k,
        "isAdmin" | "public" | "downloadable" | "scrobbleEnabled" | "reportRealPath" | "enabled"
    )
}
fn short(v: &V) -> String {
    match v {
        V::Null => String::new(),
        V::String(s) => s.clone(),
        V::Array(a) => a.iter().map(short).collect::<Vec<_>>().join(", "),
        _ => v.to_string(),
    }
}
impl Deck {
    pub fn editor(&mut self, kind: &str, title: &str, mut v: V, w: &mut Window, cx: &mut Cx) {
        self.message.clear();
        if !v.is_object() {
            v = json!({})
        }
        self.action = kind.into();
        self.form.clear();
        v["_title"] = json!(title);
        for &(key, label) in fields(kind) {
            if key == "expires" && v["id"].is_string() {
                continue;
            }
            if flag(key) {
                continue;
            }
            let secret = matches!(key, "password" | "key" | "token");
            let default = if secret {
                String::new()
            } else {
                short(&v[key])
            };
            self.form
                .push((key.into(), edit(label, &default, secret, w, cx)))
        }
        self.detail = v;
        self.panel("editor", w, cx)
    }
    pub fn edit_view(&self, cx: &Cx) -> Div {
        let p = paint(cx);
        let mut out = col().gap_3();
        for &(key, label) in fields(&self.action) {
            if flag(key) {
                let on = self.detail[key] == true;
                out = out.child(
                    btn(
                        cx,
                        key,
                        if on { "check" } else { "square" },
                        label,
                        on,
                        move |s, _, _| s.detail[key] = json!(!on),
                    )
                    .justify_start(),
                )
            } else if let Some((_, input)) = self.form.iter().find(|(k, _)| k == key) {
                out = out.child(
                    col()
                        .gap_1()
                        .child(text(label, 12., p.dim))
                        .child(Input::new(input)),
                )
            }
        }
        if let Some(note) = self.detail["_note"].as_str() {
            out = out.child(div().text_color(p.dim).child(note.to_string()))
        }
        if self.action == "download" && self.detail["_body"].is_null() {
            return out;
        }
        if self.action == "soul" {
            out = out.child(btn(
                cx,
                "test-key",
                "activity",
                "Проверить связь",
                false,
                |s, w, cx| s.submit(true, w, cx),
            ))
        }
        out.child(primary_btn(
            cx,
            "save",
            "check",
            match self.action.as_str() {
                "delete" => "Подтвердить удаление",
                "query" => "Искать",
                "download" => "Скачать",
                "confirm" => "Подтвердить",
                _ => "Сохранить",
            },
            |s, w, cx| s.submit(false, w, cx),
        ))
    }
    fn submit(&mut self, test: bool, w: &mut Window, cx: &mut Cx) {
        let kind = self.action.clone();
        let mut body = json!({});
        let id = encode(field(&self.detail, "id"));
        for &(key, _) in fields(&kind) {
            if flag(key) {
                body[key] = json!(self.detail[key] == true);
                continue;
            }
            let Some((_, e)) = self.form.iter().find(|(k, _)| k == key) else {
                continue;
            };
            let raw = value(e, cx);
            let v = raw.trim();
            if matches!(key, "name" | "userName" | "streamUrl" | "query" | "token") && v.is_empty()
            {
                self.message = "Заполните обязательные поля".into();
                return;
            }
            if kind == "custom" {
                let Ok(color) = u32::from_str_radix(v.trim_start_matches('#'), 16) else {
                    self.message = "Используйте формат #RRGGBB".into();
                    return;
                };
                if v.trim_start_matches('#').len() != 6 {
                    self.message = "Нужно шесть цифр HEX".into();
                    return;
                }
                body[key] = json!(color);
                continue;
            }
            match key {
                "password" if raw.is_empty() && !id.is_empty() => continue,
                "password" => {
                    if raw.is_empty() {
                        self.message = "Введите пароль".into();
                        return;
                    }
                    body[key] = json!(raw);
                    if !id.is_empty() {
                        body["changePassword"] = json!(true)
                    }
                }
                "expires" if !v.is_empty() => body[key] = json!(format!("{v}T23:59:59Z")),
                "expires" => (),
                "maxBitRate" => body[key] = json!(v.parse::<u32>().unwrap_or_default()),
                "users" => {
                    body[key] = json!(
                        v.split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                    )
                }
                _ => body[key] = json!(v),
            }
        }
        if kind == "custom" {
            self.prefs["custom"] = body;
            self.prefs["explicit"] = json!(true);
            self.persist();
            self.restyle(w, cx);
            self.panel("settings", w, cx);
            return;
        }
        let mut path = kind.clone();
        let mut verb = "POST";
        let mut refresh = true;
        if !id.is_empty() {
            path = format!("{kind}/{id}");
            verb = "PUT"
        }
        match kind.as_str() {
            "tags" => {
                let changes = body.as_object_mut().unwrap();
                changes.retain(|key, value| {
                    self.detail[key] != *value && !(self.detail[key].is_null() && *value == "")
                });
                if changes.is_empty() {
                    self.drawer.clear();
                    return;
                }
                path = "gf/music/save".into();
                body = json!({"path":self.detail["_path"],"version":self.detail["_version"],"tags":changes})
            }
            "player" => {
                let mut all = self.detail.clone();
                let obj = all.as_object_mut().unwrap();
                obj.remove("_title");
                obj.extend(body.as_object().unwrap().clone());
                body = all
            }
            "share" if id.is_empty() => {
                for k in ["resourceType", "resourceIds"] {
                    body[k] = self.detail[k].clone()
                }
                refresh = false
            }
            "playlist" if id.is_empty() => body["_ids"] = self.detail["_ids"].clone(),
            "listenbrainz/link" => verb = "PUT",
            "delete" => {
                path = field(&self.detail, "_path").into();
                verb = "DELETE";
                body = V::Null
            }
            "confirm" => {
                path = field(&self.detail, "_path").into();
                body = self.detail["_body"].clone()
            }
            "query" => {
                self.soul_search(body, cx);
                return;
            }
            "download" => {
                path = "gf/soulseek/download".into();
                body = self.detail["_body"].clone();
                refresh = false
            }
            "soul" => {
                path = if test {
                    "gf/soulseek/test"
                } else {
                    "gf/soulseek/save"
                }
                .into();
                refresh = false
            }
            _ => (),
        }
        self.change(verb, path, body, refresh, cx)
    }
    pub fn change(
        &mut self,
        verb: &'static str,
        path: String,
        mut body: V,
        refresh: bool,
        cx: &mut Cx,
    ) {
        let Some(api) = self.api.clone() else { return };
        let session = self.session;
        let rev = self.revision;
        let op = path.clone();
        let share = op == "share" && verb == "POST";
        let testing = op == "gf/soulseek/test";
        if !testing {
            self.drawer.clear();
            self.form.clear();
            self.detail = V::Null
        }
        self.message = "Выполняется…".into();
        work(
            cx,
            move || {
                if let Some(method) = path.strip_prefix("gf/") {
                    return api.request(method, Some(body));
                }
                if !api.has_native() {
                    return subsonic_change(&api, verb, &path, body);
                }
                let ids = body.as_object_mut().and_then(|o| o.remove("_ids"));
                let r = api.native(verb, &path, if body.is_null() { None } else { Some(body) })?;
                if matches!(path.as_str(), "share" | "playlist")
                    && verb == "POST"
                    && field(&r, "id").is_empty()
                {
                    return Err(
                        "Сервер не вернул ID. Обновите список перед повторной попыткой".to_owned(),
                    );
                }
                if path == "playlist"
                    && let Some(ids) = ids
                    && ids.as_array().is_some_and(|a| !a.is_empty())
                {
                    api.native(
                        "POST",
                        &format!("playlist/{}/tracks", encode(field(&r, "id"))),
                        Some(json!({"ids":ids})),
                    )?;
                }
                Ok(r)
            },
            move |s, r, cx| {
                if s.session != session {
                    return;
                }
                match r {
                    Err(e) => {
                        s.message = e;
                    }
                    Ok(value) => {
                        if refresh && rev == s.revision {
                            if verb == "DELETE"
                                && op.starts_with("playlist/")
                                && !op.contains("/tracks")
                            {
                                s.go("Плейлисты", "getPlaylists", cx)
                            } else {
                                s.refresh(cx)
                            }
                        }
                        s.message = if share {
                            let url = s.share_link(&value);
                            cx.write_to_clipboard(ClipboardItem::new_string(url));
                            "Ссылка скопирована".into()
                        } else if testing {
                            "Соединение установлено".into()
                        } else {
                            "Готово".into()
                        }
                    }
                }
            },
        )
    }
    fn share_link(&self, v: &V) -> String {
        let direct = field(v, "url");
        if direct.starts_with("http://") || direct.starts_with("https://") {
            return direct.to_owned();
        }
        let origin = url::Url::parse(self.api.as_ref().unwrap().site())
            .unwrap()
            .origin()
            .ascii_serialization();
        format!("{origin}/share/{}", encode(field(v, "id")))
    }
    pub fn confirm_delete(&mut self, path: String, name: &str, w: &mut Window, cx: &mut Cx) {
        self.editor(
            "delete",
            "Удаление",
            json!({"_note":format!("Удалить «{name}»?"),"_path":path}),
            w,
            cx,
        )
    }
    pub fn share(&mut self, what: &str, v: &V, w: &mut Window, cx: &mut Cx) {
        self.editor(
            "share",
            "Создать ссылку",
            json!({"resourceIds":v["id"],"resourceType":what,"description":name(v)}),
            w,
            cx,
        )
    }
    pub fn manage(&self, cx: &Cx) -> Div {
        let p = paint(cx);
        let mut out = col().gap_2().flex_shrink_0();
        if let Some(path) = self.route.strip_prefix("files/") {
            if let Some((parent, _)) = path
                .rsplit_once('/')
                .or_else(|| (!path.is_empty()).then_some(("", "")))
            {
                let target = format!("files/{parent}");
                out = out.child(btn(
                    cx,
                    "up",
                    "arrow-up",
                    "Вверх",
                    false,
                    move |s, _, cx| s.go("Файлы", &target, cx),
                ))
            }
            if let Some(entries) = self.data["entries"].as_array() {
                for (i, item) in entries.iter().enumerate() {
                    let name = field(item, "name");
                    let file = if path.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{path}/{name}")
                    };
                    let folder = item["folder"] == true;
                    let mut line = row()
                        .gap_2()
                        .py_2()
                        .px_3()
                        .bg(p.card)
                        .border_1()
                        .border_color(p.line)
                        .rounded(px(8.));
                    if folder {
                        let route = format!("files/{file}");
                        let label = name.to_owned();
                        line = line.child(
                            btn(cx, ("open", i), "folder", name, false, move |s, _, cx| {
                                s.go(&label, &route, cx)
                            })
                            .justify_start()
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                        )
                    } else {
                        line = line.child(text(name.to_owned(), 14., p.fg).flex_1())
                    }
                    if item["editable"] == true {
                        let f = file.clone();
                        line = line.child(btn(
                            cx,
                            ("tags", i),
                            "pencil",
                            "",
                            false,
                            move |s, w, cx| s.read_metadata(true, f.clone(), w, cx),
                        ))
                    }
                    out=out.child(line.child(btn(cx,("file-del",i),"trash-2","",false,move|s,w,cx|{
                        let what=if folder{"папку со всем содержимым"}else{"файл"};
                        s.editor("confirm","Удаление с сервера",json!({"_note":format!("Безвозвратно удалить {what} «{file}»?"),"_path":"gf/music/delete","_body":{"path":file,"folder":folder}}),w,cx)
                    })))
                }
            }
            return out;
        }
        if self.route == "admin" {
            let mut links = if self.api.as_ref().unwrap().has_native() {
                vec![
                    ("users", "Пользователи", "nd/user"),
                    ("headphones", "Плееры", "nd/player"),
                    ("sliders-horizontal", "Транскодеры", "nd/transcoding"),
                    ("hard-drive", "Пропавшие файлы", "nd/missing"),
                    ("plug", "Плагины", "nd/plugin"),
                    ("library", "Библиотеки", "nd/library"),
                    ("activity", "Сканирование", "getScanStatus"),
                ]
            } else {
                vec![("activity", "Сканирование", "getScanStatus")]
            };
            if !self.api.as_ref().unwrap().direct() {
                links.push(("folder", "Файлы и теги", "files/"));
                links.push(("soulseek", "Настройки Soulseek", "soul-config"))
            }
            for (icon, title, path) in links {
                out = out.child(
                    btn(cx, path, icon, title, false, move |s, _, cx| {
                        s.go(title, path, cx)
                    })
                    .h(px(44.))
                    .justify_start()
                    .bg(p.card)
                    .border_1()
                    .border_color(p.line),
                )
            }
        }
        if self.route == "getScanStatus" {
            out = out.child(text(
                format!(
                    "Сканирование: {} · {}",
                    if self.data["scanStatus"]["scanning"] == true {
                        "идёт"
                    } else {
                        "завершено"
                    },
                    self.data["scanStatus"]["count"]
                ),
                14.,
                p.fg,
            ));
            for full in [false, true] {
                let label = if full {
                    "Полное сканирование"
                } else {
                    "Быстрое сканирование"
                };
                out = out.child(btn(
                    cx,
                    label,
                    "refresh-cw",
                    label,
                    false,
                    move |s, _, cx| {
                        s.change(
                            "POST",
                            "gf/startScan".into(),
                            json!({"fullScan":full}),
                            true,
                            cx,
                        )
                    },
                ))
            }
        }
        if self.route == "integrations" {
            for (label, k) in [("Last.fm", "lastfm"), ("ListenBrainz", "listenbrainz")] {
                let linked = self.data[k]["status"] == true;
                out = out.child(medium(label, 16., p.fg));
                if linked {
                    out = out.child(btn(
                        cx,
                        k,
                        "log-out",
                        "Отключить",
                        false,
                        move |s, w, cx| s.confirm_delete(format!("{k}/link"), label, w, cx),
                    ))
                } else if k == "listenbrainz" {
                    out = out.child(btn(
                        cx,
                        k,
                        "plus",
                        "Подключить",
                        false,
                        |s, w, cx| s.editor("listenbrainz/link", "ListenBrainz", json!({}), w, cx),
                    ))
                } else {
                    out = out.child(btn(
                        cx,
                        k,
                        "arrow-up-right",
                        "Открыть настройки Navidrome",
                        false,
                        |s, _, cx| {
                            let a = s.api.as_ref().unwrap();
                            let u = url::Url::parse(a.site()).unwrap();
                            cx.open_url(&format!("{}/app/", u.origin().ascii_serialization()))
                        },
                    ))
                }
            }
        }
        if self.route.starts_with("soul") {
            return self.soul_view(cx);
        }
        let Some(kind) = self.route.strip_prefix("nd/") else {
            return out;
        };
        if matches!(kind, "radio" | "user") {
            let k = kind.to_owned();
            out = out.child(
                btn(
                    cx,
                    "new",
                    "plus",
                    "Добавить",
                    false,
                    move |s, w, cx| s.editor(&k, "Добавить", json!({}), w, cx),
                )
                .justify_start(),
            )
        }
        if kind == "missing" {
            out = out.child(btn(
                cx,
                "purge",
                "trash-2",
                "Очистить список",
                false,
                |s, w, cx| {
                    s.confirm_delete("missing".into(), "Весь список отсутствующих файлов", w, cx)
                },
            ))
        }
        if kind == "plugin" {
            out = out.child(btn(
                cx,
                "rescan",
                "refresh-cw",
                "Пересканировать",
                false,
                |s, _, cx| s.change("POST", "plugin/rescan".into(), json!({}), true, cx),
            ))
        }
        let Some(arr) = self.data.as_array() else {
            return out;
        };
        if arr.is_empty() {
            out = out.child(text("Здесь пока пусто", 14., p.dim))
        }
        for (i, v) in arr.iter().enumerate() {
            let id = encode(field(v, "id"));
            let path = format!("{kind}/{id}");
            let label = ["name", "userName", "description", "title", "path", "id"]
                .iter()
                .map(|k| field(v, k))
                .find(|x| !x.is_empty())
                .unwrap_or("—")
                .to_owned();
            let secondary = match kind {
                "radio" => field(v, "streamUrl").into(),
                "share" => format!("Просмотров: {} · {}", v["visitCount"], self.share_link(v)),
                "player" => field(v, "userName").into(),
                "plugin" => field(v, "description").into(),
                _ => field(v, "id").into(),
            };
            let mut line = row()
                .w_full()
                .p_3()
                .gap_2()
                .rounded(px(8.))
                .bg(p.card)
                .border_1()
                .border_color(p.line)
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .child(medium(label.clone(), 14., p.fg))
                        .child(text(secondary, 12., p.dim)),
                );
            if kind == "radio" {
                line = line.child(btn(
                    cx,
                    ("listen", i),
                    "play",
                    "",
                    false,
                    move |s, _, cx| {
                        let mut station = s.data[i].clone();
                        station["artist"] = json!("Интернет-радио");
                        s.play_list(&[station], 0, cx)
                    },
                ))
            }
            if kind == "share" {
                line = line.child(btn(cx, ("copy", i), "copy", "", false, move |s, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(s.share_link(&s.data[i])));
                    s.message = "Скопировано".into()
                }))
            }
            if kind == "plugin" {
                let enabled = v["enabled"] == true;
                let url = path.clone();
                line = line.child(btn(
                    cx,
                    ("plugin", i),
                    "plug",
                    if enabled {
                        "Отключить"
                    } else {
                        "Включить"
                    },
                    enabled,
                    move |s, _, cx| {
                        s.change("PUT", url.clone(), json!({"enabled":!enabled}), true, cx)
                    },
                ))
            }
            if matches!(kind, "radio" | "user" | "player" | "share") {
                let key = kind.to_owned();
                line = line
                    .child(btn(
                        cx,
                        ("edit", i),
                        "pencil",
                        "",
                        false,
                        move |s, w, cx| s.editor(&key, "Изменить", s.data[i].clone(), w, cx),
                    ))
                    .child(btn(
                        cx,
                        ("delete", i),
                        "trash-2",
                        "",
                        false,
                        move |s, w, cx| s.confirm_delete(path.clone(), &label, w, cx),
                    ))
            }
            out = out.child(line)
        }
        out
    }
}
impl Deck {
    pub fn file_actions(&self, cx: &Cx) -> Div {
        let what = if self.drawer == "track" {
            "song"
        } else if self.route.starts_with("getAlbum") {
            "album"
        } else {
            "playlist"
        };
        let mut out = col().gap_1().child(btn(
            cx,
            "share",
            "share-2",
            "Поделиться",
            false,
            move |s, w, cx| s.share(what, &s.detail.clone(), w, cx),
        ));
        if what == "song" && self.api.as_ref().unwrap().user["isAdmin"] == true {
            out = out.child(btn(
                cx,
                "inspect",
                "info",
                "Метаданные сервера",
                false,
                |s, w, cx| s.read_metadata(false, field(&s.detail, "id").to_owned(), w, cx),
            ));
            let path = field(&self.detail, "path").to_owned();
            if !path.is_empty()
                && songs(&self.api.as_ref().unwrap().config["musicTagFormats"])
                    .iter()
                    .filter_map(V::as_str)
                    .any(|ext| path.to_lowercase().ends_with(ext))
            {
                out = out.child(btn(
                    cx,
                    "edit-tags",
                    "pencil",
                    "Изменить теги",
                    false,
                    move |s, w, cx| s.read_metadata(true, path.clone(), w, cx),
                ))
            }
        }
        out = out.child(btn(
            cx,
            "save-file",
            "download",
            if what == "song" {
                "Скачать файл"
            } else {
                "Скачать ZIP"
            },
            false,
            move |s, _, cx| s.export(what, cx),
        ));
        if what == "playlist" {
            out = out.child(btn(
                cx,
                "save-list",
                "file-text",
                "Экспорт M3U8",
                false,
                |s, _, cx| s.export("m3u8", cx),
            ))
        }
        if what == "song" {
            out = out.child(btn(
                cx,
                "add",
                "list-plus",
                "В плейлист",
                false,
                |s, w, cx| {
                    let api = s.api.clone().unwrap();
                    let rev = s.revision;
                    s.detail["_title"] = json!("Выберите плейлист");
                    s.panel("picker", w, cx);
                    work(
                        cx,
                        move || api.request("getPlaylists", None),
                        move |s, r, _| {
                            if s.revision == rev && s.drawer == "picker" {
                                match r {
                                    Ok(v) => s.detail["_list"] = v["playlists"]["playlist"].clone(),
                                    Err(e) => s.message = e,
                                }
                            }
                        },
                    )
                },
            ));
            let id = short(&self.detail["rowId"]);
            if let Some(pid) = self.route.strip_prefix("getPlaylist?id=") {
                let idx = self.detail["_index"].as_u64().unwrap_or(0) as usize;
                let path = format!("playlist/{pid}/tracks");
                if !id.is_empty() {
                    for (up, glyph, label) in
                        [(true, "arrow-up", "Выше"), (false, "arrow-down", "Ниже")]
                    {
                        if up && idx == 0 || !up && idx + 1 >= self.tracks.len() {
                            continue;
                        }
                        let before = self
                            .tracks
                            .get(if up { idx - 1 } else { idx + 2 })
                            .map(|v| short(&v["rowId"]))
                            .unwrap_or_default();
                        let url = format!("{path}/{}", encode(&id));
                        out = out.child(btn(cx, label, glyph, label, false, move |s, _, cx| {
                            s.change(
                                "PUT",
                                url.clone(),
                                json!({"insert_before":before}),
                                true,
                                cx,
                            )
                        }))
                    }
                    out = out.child(btn(
                        cx,
                        "remove-row",
                        "trash-2",
                        "Убрать из плейлиста",
                        false,
                        move |s, w, cx| {
                            s.confirm_delete(
                                format!("{path}?id={}", encode(&id)),
                                &name(&s.detail).to_owned(),
                                w,
                                cx,
                            )
                        },
                    ))
                } else if !self.api.as_ref().unwrap().has_native() {
                    out = out.child(btn(
                        cx,
                        "remove-row",
                        "trash-2",
                        "Убрать из плейлиста",
                        false,
                        move |s, w, cx| {
                            s.confirm_delete(
                                format!("{path}?index={idx}"),
                                &name(&s.detail).to_owned(),
                                w,
                                cx,
                            )
                        },
                    ))
                }
            }
        }
        out
    }
    pub fn picker(&self, cx: &Cx) -> Div {
        let mut out = col().gap_2();
        for (i, v) in songs(&self.detail["_list"]).iter().enumerate() {
            let path = format!("playlist/{}/tracks", encode(field(v, "id")));
            out = out.child(
                btn(
                    cx,
                    ("pick", i),
                    "list-music",
                    name(v),
                    false,
                    move |s, _, cx| {
                        s.change(
                            "POST",
                            path.clone(),
                            json!({"ids":[s.detail["id"]]}),
                            s.route.starts_with("getPlaylist"),
                            cx,
                        )
                    },
                )
                .justify_start(),
            )
        }
        out.child(btn(
            cx,
            "create-with",
            "plus",
            "Новый плейлист",
            false,
            |s, w, cx| {
                s.editor(
                    "playlist",
                    "Новый плейлист",
                    json!({"_ids":[s.detail["id"]]}),
                    w,
                    cx,
                )
            },
        ))
    }
    fn soul_search(&mut self, body: V, cx: &mut Cx) {
        let api = self.api.clone().unwrap();
        self.revision += 1;
        let rev = self.revision;
        self.drawer.clear();
        self.busy = true;
        self.message.clear();
        work(
            cx,
            move || {
                let id = if body["id"].is_null() {
                    api.request("soulseek/search", Some(body))?["id"].clone()
                } else {
                    body["id"].clone()
                };
                let mut r = api.request("soulseek/results", Some(json!({"id":id})))?;
                r["id"] = id;
                Ok(r)
            },
            move |s, r, cx| {
                if s.revision == rev {
                    s.busy = false;
                    match r {
                        Err(e) => s.message = e,
                        Ok(v) => {
                            let again = v["done"] == false;
                            s.data = v;
                            if again {
                                cx.spawn(async move |this, cx| {
                                    cx.background_executor().timer(Duration::from_secs(2)).await;
                                    let _ = this.update(cx, |s, cx| {
                                        if s.revision == rev && s.drawer.is_empty() {
                                            s.soul_search(json!({"id":s.data["id"]}), cx)
                                        }
                                    });
                                })
                                .detach()
                            }
                        }
                    }
                }
            },
        )
    }
    fn soul_view(&self, cx: &Cx) -> Div {
        let p = paint(cx);
        let mut out = col().gap_2();
        if self.route == "soul-config" {
            return out.child(btn(
                cx,
                "configure",
                "settings-2",
                "Настроить slskd",
                false,
                |s, w, cx| s.editor("soul", "Soulseek", s.data.clone(), w, cx),
            ));
        }
        if self.route == "soul-queue" {
            for v in songs(&self.data) {
                out = out.child(mono(
                    format!(
                        "{} · {}% · {}",
                        field(&v, "state"),
                        v["percentComplete"],
                        field(&v, "filename")
                    ),
                    13.,
                    p.fg,
                    cx,
                ))
            }
            return out.child(btn(
                cx,
                "update",
                "refresh-cw",
                "Обновить",
                false,
                |s, _, cx| s.refresh(cx),
            ));
        }
        out = out.child(
            row()
                .gap_2()
                .child(btn(
                    cx,
                    "query",
                    "search",
                    "Искать",
                    false,
                    |s, w, cx| s.editor("query", "Soulseek", json!({}), w, cx),
                ))
                .child(btn(
                    cx,
                    "jobs",
                    "download",
                    "Загрузки",
                    false,
                    |s, _, cx| s.go("Загрузки", "soul-queue", cx),
                )),
        );
        if self.data["done"] == false {
            out = out.child(btn(
                cx,
                "more",
                "refresh-cw",
                "Обновить результаты",
                false,
                |s, _, cx| s.soul_search(json!({"id":s.data["id"]}), cx),
            ))
        }
        if let Some(files) = self.data["files"].as_array() {
            if files.is_empty() {
                out = out.child(text("Нет результатов", 14., p.dim))
            }
            for (i, v) in files.iter().enumerate() {
                let file = field(v, "filename");
                let req = json!({"id":self.data["id"],"peer":v["peer"],"filename":file});
                let detail = json!({"_body":req,"_note":file});
                out = out.child(
                    row()
                        .gap_2()
                        .p_3()
                        .bg(p.card)
                        .border_1()
                        .border_color(p.line)
                        .rounded(px(8.))
                        .child(
                            col()
                                .min_w_0()
                                .flex_1()
                                .child(text(file.to_owned(), 14., p.fg))
                                .child(mono(
                                    format!(
                                        "{} · {:.1} MB",
                                        field(v, "peer"),
                                        v["size"].as_f64().unwrap_or_default() / 1e6
                                    ),
                                    12.,
                                    p.muted,
                                    cx,
                                )),
                        )
                        .child(btn(
                            cx,
                            ("one", i),
                            "download",
                            "",
                            false,
                            move |s, w, cx| {
                                s.editor("download", "Загрузить файл", detail.clone(), w, cx)
                            },
                        ))
                        .child(btn(
                            cx,
                            ("folder", i),
                            "folder",
                            "",
                            false,
                            move |s, w, cx| {
                                let api = s.api.clone().unwrap();
                                let mut body = req.clone();
                                let rev = s.revision;
                                s.editor(
                                    "download",
                                    "Загрузить папку",
                                    json!({"_note":"Получение списка…"}),
                                    w,
                                    cx,
                                );
                                let request = body.clone();
                                work(
                                    cx,
                                    move || api.request("soulseek/folder", Some(request)),
                                    move |s, r, _| {
                                        if s.revision == rev
                                            && s.drawer == "editor"
                                            && s.action == "download"
                                        {
                                            match r {
                                                Err(e) => s.message = e,
                                                Ok(v) => {
                                                    body["token"] = v["token"].clone();
                                                    s.detail["_body"] = body;
                                                    s.detail["_note"] = json!(
                                                        v["tracks"]
                                                            .as_object()
                                                            .into_iter()
                                                            .flat_map(|m| m.keys())
                                                            .cloned()
                                                            .collect::<Vec<_>>()
                                                            .join("\n")
                                                    )
                                                }
                                            }
                                        }
                                    },
                                )
                            },
                        )),
                )
            }
        }
        out
    }
}
impl Deck {
    fn read_metadata(&mut self, edit_tags: bool, path: String, w: &mut Window, cx: &mut Cx) {
        let api = self.api.clone().unwrap();
        self.detail = json!({"_title":"Метаданные","_text":"Загрузка…","_path":path});
        self.panel("metadata", w, cx);
        let rev = self.revision;
        let key = path.clone();
        let job = cx.background_spawn(async move {
            if edit_tags {
                api.request("music/tags", Some(json!({"path":key})))
            } else {
                api.native("GET", &format!("inspect?id={}", encode(&key)), None)
            }
        });
        cx.spawn_in(w, async move |this, cx| {
            let result = job.await;
            let _ = this.update_in(cx, |s, w, cx| {
                if s.revision != rev || s.drawer != "metadata" || s.detail["_path"] != path {
                    return;
                }
                match result {
                    Ok(mut v) if edit_tags && v["tags"].is_object() => {
                        let mut tags = v["tags"].take();
                        tags["_version"] = v["version"].take();
                        tags["_path"] = json!(path);
                        s.editor("tags", "Изменить теги", tags, w, cx)
                    }
                    Ok(v) => {
                        s.detail["_text"] =
                            json!(serde_json::to_string_pretty(&v).unwrap_or_default())
                    }
                    Err(e) => s.detail["_text"] = json!(e),
                }
                cx.notify()
            });
        })
        .detach()
    }
}
