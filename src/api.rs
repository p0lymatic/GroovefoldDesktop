use curl::easy::{Easy, List};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum LoginMode {
    #[default]
    Auto,
    Groovefold,
    Navidrome,
}

#[derive(Clone, Default)]
pub struct Api {
    base: String,
    subsonic: Option<String>,
    pub cookie: String,
    jwt: Arc<Mutex<String>>,
    pub user: Value,
    pub config: Value,
}
pub type Result<T> = std::result::Result<T, String>;

impl Api {
    #[cfg(any(test, feature = "gtk"))]
    pub fn login(base: String, user: String, password: String) -> Result<Self> {
        Self::connect(base, user, password, LoginMode::Auto)
    }
    pub fn connect(base: String, user: String, password: String, mode: LoginMode) -> Result<Self> {
        let mut api = Self {
            base: normalize(&base)?,
            ..Self::default()
        };
        let user = user.trim();
        if user.is_empty() || password.is_empty() {
            return Err("Введите имя пользователя и пароль".into());
        }
        // Never retry credentials at a second endpoint. Probe only public metadata.
        let mut direct = mode == LoginMode::Navidrome;
        if mode != LoginMode::Navidrome {
            let config = api.probe("api/config");
            api.config = config.clone();
            if config["appName"] != "Groovefold" {
                if mode == LoginMode::Auto
                    && api.probe("rest/ping.view?f=json")["subsonic-response"]["type"]
                        == "navidrome"
                {
                    direct = true;
                } else if Url::parse(&api.base).unwrap().path() == "/" {
                    let config = api.probe("listen/api/config");
                    if config["appName"] == "Groovefold" {
                        api.base.push_str("listen/");
                        api.config = config;
                    }
                }
            }
        }
        let login = if direct { "auth/login" } else { "api/login" };
        let (bytes, cookie) =
            api.send(login, Some(json!({"username":user,"password":password})))?;
        let info: Value = serde_json::from_slice(&bytes)
            .map_err(|_| "Сервер вернул страницу вместо JSON. Проверьте адрес и способ входа.")?;
        api.user = json!({"username":info["username"],"id":info["id"],"isAdmin":info["isAdmin"],"soulseek":info["soulseek"]});
        if direct {
            let v = info;
            *api.jwt.lock().unwrap() = v["token"].as_str().unwrap_or_default().into();
            let mut auth = url::form_urlencoded::Serializer::new(String::new());
            for (key, field) in [
                ("u", "username"),
                ("t", "subsonicToken"),
                ("s", "subsonicSalt"),
            ] {
                let value = v[field]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("Navidrome не выдал токен Subsonic")?;
                auth.append_pair(key, value);
            }
            auth.extend_pairs([("v", "1.16.1"), ("c", "GroovefoldDesktop"), ("f", "json")]);
            api.subsonic = Some(auth.finish());
            return Ok(api);
        }
        if cookie.is_empty() {
            return Err("Сервер не выдал сессию".into());
        }
        if cookie.starts_with("__Secure-") && !api.base.starts_with("https://") {
            return Err("Для этой сессии нужен HTTPS".into());
        }
        api.cookie = cookie;
        api.user = api
            .request("me", None)
            .map_err(|e| format!("Groovefold не подтвердил сессию. {e}"))?;
        Ok(api)
    }
    fn probe(&self, path: &str) -> Value {
        self.send(path, None)
            .ok()
            .and_then(|(bytes, _)| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    pub fn direct(&self) -> bool {
        self.subsonic.is_some()
    }
    pub fn site(&self) -> &str {
        &self.base
    }
    pub fn native(&self, verb: &str, path: &str, body: Option<Value>) -> Result<Value> {
        self.native_page(verb, path, body).map(|p| p.0)
    }
    pub fn native_page(
        &self,
        verb: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<(Value, Option<usize>)> {
        let prefix = if self.direct() { "api/" } else { "api/nd/" };
        let (data, _, total) = self.transfer(verb, &format!("{prefix}{path}"), body, true)?;
        if data.is_empty() {
            return Ok((Value::Null, total));
        }
        serde_json::from_slice(&data)
            .map(|v| (v, total))
            .map_err(|_| "Ответ Navidrome не в формате JSON".into())
    }
    pub fn url(&self, method: &str) -> String {
        format!("{}{}", self.base, self.route(method))
    }
    fn route(&self, method: &str) -> String {
        match &self.subsonic {
            None => format!("api/{method}"),
            Some(auth) => {
                let (name, params) = method.split_once('?').unwrap_or((method, ""));
                let sep = if params.is_empty() { "" } else { "&" };
                format!("rest/{name}.view?{auth}{sep}{params}")
            }
        }
    }
    pub fn fetch(&self, method: &str, body: Option<Value>) -> Result<(Vec<u8>, String)> {
        self.send(&self.route(method), body)
    }
    fn send(&self, path: &str, body: Option<Value>) -> Result<(Vec<u8>, String)> {
        self.transfer(
            if body.is_some() { "POST" } else { "GET" },
            path,
            body,
            false,
        )
        .map(|(data, cookie, _)| (data, cookie))
    }
    fn transfer(
        &self,
        verb: &str,
        path: &str,
        body: Option<Value>,
        native: bool,
    ) -> Result<(Vec<u8>, String, Option<usize>)> {
        let mut total = None;
        let mut h = Easy::new();
        let mut bytes = Vec::new();
        let mut cookie = String::new();
        let run = || -> std::result::Result<(), curl::Error> {
            h.url(&format!("{}{path}", self.base))?;
            h.connect_timeout(Duration::from_secs(8))?;
            h.timeout(Duration::from_secs(35))?;
            if !self.cookie.is_empty() {
                h.cookie(&self.cookie)?;
            }
            let mut headers = List::new();
            if native && self.direct() {
                headers.append(&format!(
                    "X-ND-Authorization: Bearer {}",
                    self.jwt.lock().unwrap()
                ))?;
            }
            if verb != "GET" {
                headers.append("X-Player: 1")?;
                headers.append(&format!(
                    "Origin: {}",
                    Url::parse(&self.base)
                        .unwrap()
                        .origin()
                        .ascii_serialization()
                ))?;
            }
            if let Some(b) = body {
                if self.direct() && !native {
                    h.post_fields_copy(form(&b).as_bytes())?;
                } else {
                    headers.append("Content-Type: application/json")?;
                    h.post_fields_copy(b.to_string().as_bytes())?;
                }
            }
            h.custom_request(verb)?;
            h.http_headers(headers)?;
            let mut t = h.transfer();
            t.header_function(|line| {
                if let Ok(s) = std::str::from_utf8(line)
                    && let Some((key, value)) = s.split_once(':')
                {
                    if native && key.eq_ignore_ascii_case("X-Total-Count") {
                        total = value.trim().parse().ok();
                    }
                    if native && self.direct() && key.eq_ignore_ascii_case("X-ND-Authorization") {
                        let token = value.trim().trim_start_matches("Bearer ");
                        if !token.is_empty() {
                            *self.jwt.lock().unwrap() = token.into()
                        }
                    }
                    if !key.eq_ignore_ascii_case("set-cookie") {
                        return true;
                    }
                    let v = value.split(';').next().unwrap().trim();
                    if v.starts_with("groovefold=") || v.starts_with("__Secure-groovefold=") {
                        cookie = v.into()
                    }
                }
                true
            })?;
            t.write_function(|data| {
                if bytes.len() + data.len() > 16 * 1024 * 1024 {
                    return Ok(0);
                }
                bytes.extend(data);
                Ok(data.len())
            })?;
            t.perform()
        };
        run().map_err(|e| e.to_string())?;
        match h.response_code().unwrap_or_default() {
            200..=299 => Ok((bytes, cookie, total)),
            301..=308 => Err("Перенаправление. Укажите конечный HTTPS-адрес сервера".into()),
            403 => Err("Нет доступа. Проверьте права и публичный адрес сервера (Origin)".into()),
            404 => Err("Адрес API не найден. Проверьте префикс пути и способ входа".into()),
            429 => Err("Слишком много попыток. Попробуйте позже".into()),
            401 => Err("Проверьте логин и пароль или войдите заново".into()),
            code => Err(format!(
                "HTTP {code} · {}",
                serde_json::from_slice::<Value>(&bytes).unwrap_or_default()["error"]
                    .as_str()
                    .unwrap_or("Проверьте адрес сервера")
            )),
        }
    }
    pub fn request(&self, path: &str, data: Option<Value>) -> Result<Value> {
        if self.subsonic.is_some() && path == "logout" {
            return Ok(json!({}));
        }
        let mut value: Value = serde_json::from_slice(&self.fetch(path, data)?.0)
            .map_err(|_| "Ожидался JSON от музыкального сервера")?;
        if self.subsonic.is_some() {
            value = value
                .get_mut("subsonic-response")
                .ok_or("Некорректный ответ Subsonic")?
                .take();
            if value["status"] != "ok" {
                return Err(value["error"]["message"]
                    .as_str()
                    .unwrap_or("Ошибка Navidrome")
                    .into());
            }
        }
        Ok(value)
    }
}
fn normalize(raw: &str) -> Result<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("Введите адрес сервера".into());
    }
    let mut url = Url::parse(&if raw.contains("://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    })
    .map_err(|_| "Проверьте адрес сервера")?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Укажите URL без логина и пароля".into());
    }
    url.set_fragment(None);
    url.set_query(None);
    let path = url.as_str().trim_end_matches('/');
    let path = path
        .strip_suffix("/index.html")
        .or_else(|| path.strip_suffix("/api"))
        .unwrap_or(path);
    Ok(format!("{path}/"))
}
#[test]
fn login_paths() {
    for raw in [
        "nd.example/listen",
        "https://nd.example/listen/#/albums",
        "https://nd.example/listen/api/",
        " https://nd.example/listen/index.html ",
    ] {
        assert_eq!(normalize(raw).unwrap(), "https://nd.example/listen/");
    }
    assert!(normalize("https://a:b@example.org/").is_err());
}
fn form(data: &Value) -> String {
    let mut params = url::form_urlencoded::Serializer::new(String::new());
    if let Some(fields) = data.as_object() {
        for (k, v) in fields {
            let values = v
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_else(|| std::slice::from_ref(v));
            for item in values {
                if !item.is_null() {
                    params.append_pair(
                        k,
                        &item
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| item.to_string()),
                    );
                }
            }
        }
    }
    params.finish()
}
pub fn encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[test]
fn navidrome_routes() {
    let api = Api {
        base: "https://example.test/music/".into(),
        subsonic: Some("u=test".into()),
        ..Api::default()
    };
    assert_eq!(
        api.url("stream?id=a%2Bb"),
        "https://example.test/music/rest/stream.view?u=test&id=a%2Bb"
    );
    assert_eq!(
        form(&json!({"songId":["1","x & y"],"submission":false})),
        "songId=1&songId=x+%26+y&submission=false"
    );
    assert!(api.request("logout", Some(json!({}))).is_ok());
}

#[test]
#[ignore = "requires a test account; reads the password on stdin"]
fn live_library() {
    use crate::{audio::Audio, catalog::field};
    let mut password = String::new();
    std::io::stdin().read_line(&mut password).unwrap();
    let api = Api::login(
        std::env::var("GF_SERVER").unwrap(),
        std::env::var("GF_USER").unwrap(),
        password.trim_end_matches(['\r', '\n']).to_owned(),
    )
    .unwrap();
    println!(
        "signed in via {}",
        if api.cookie.is_empty() {
            "Navidrome"
        } else {
            "Groovefold"
        }
    );
    let albums = api
        .request("getAlbumList2?type=newest&size=1", None)
        .unwrap();
    let album = &albums["albumList2"]["album"][0];
    let detail = api
        .request(&format!("getAlbum?id={}", encode(field(album, "id"))), None)
        .unwrap();
    let song = &detail["album"]["song"][0];
    assert!(!field(song, "id").is_empty());
    println!("catalog ok");
    let audio = Audio::new(&api.cookie).unwrap();
    audio.cmd(&[
        "loadfile",
        &api.url(&format!("stream?id={}", encode(field(song, "id")))),
        "replace",
    ]);
    for _ in 0..200 {
        if audio.number("time-pos") > 0. {
            break;
        }
        if audio.ended().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let played = audio.number("time-pos") > 0.;
    drop(audio);
    api.request("logout", Some(json!({}))).unwrap();
    assert!(played, "no playback");
}

#[test]
fn groovefold_session_under_listen() {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for (route, body) in [
            ("GET /api/config", "{}"),
            ("GET /listen/api/config", r#"{"appName":"Groovefold"}"#),
            ("POST /listen/api/login", "{}"),
            ("GET /listen/api/me", r#"{"username":"fixture"}"#),
            ("GET /listen/api/nd/song", "[]"),
        ] {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut input = BufReader::new(&socket);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert_ne!(input.read_line(&mut headers).unwrap(), 0)
            }
            assert!(headers.starts_with(&format!("{route} HTTP/")));
            let mut extra = "";
            if route.starts_with("POST") {
                let n = headers
                    .lines()
                    .find_map(|l| l.strip_prefix("Content-Length: "))
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                let mut buf = vec![0; n];
                input.read_exact(&mut buf).unwrap();
                let v: Value = serde_json::from_slice(&buf).unwrap();
                assert_eq!(v, json!({"username":"fixture","password":"one + @ & two"}));
                assert!(headers.contains("X-Player: 1"));
                extra = "Set-Cookie: groovefold=fixture; Path=/listen/; HttpOnly\r\n"
            }
            if route.ends_with("me") || route.ends_with("song") {
                assert!(headers.contains("Cookie: groovefold=fixture"))
            }
            if route.ends_with("song") {
                extra = "X-Total-Count: 123\r\n"
            }
            write!(socket,"HTTP/1.1 200 OK\r\n{extra}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap()
        }
    });
    let api = Api::connect(
        base.clone(),
        "fixture".into(),
        "one + @ & two".into(),
        LoginMode::Groovefold,
    )
    .unwrap();
    assert_eq!(api.site(), format!("{base}listen/"));
    assert_eq!(api.user["username"], "fixture");
    assert_eq!(api.native_page("GET", "song", None).unwrap().1, Some(123));
    server.join().unwrap()
}
