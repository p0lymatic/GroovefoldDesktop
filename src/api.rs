use curl::easy::{Easy, List};
use serde_json::{Value, json};
use std::time::Duration;
use url::Url;

#[derive(Clone, Default)]
pub struct Api {
    base: String,
    subsonic: Option<String>,
    pub cookie: String,
}
pub type Result<T> = std::result::Result<T, String>;

impl Api {
    pub fn login(base: String, user: String, password: String) -> Result<Self> {
        let url = Url::parse(&base).map_err(|_| "Укажите URL Navidrome или Groovefold")?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Проверьте адрес сервера".into());
        }
        let mut api = Self {
            base: format!("{}/", url.as_str().trim_end_matches('/')),
            ..Self::default()
        };
        // Probe without credentials. Never replay the password on a redirect or failed login.
        let direct = api
            .send("rest/ping.view?f=json", None)
            .ok()
            .and_then(|(bytes, _)| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|v| v["subsonic-response"]["type"] == "navidrome");
        let login = if direct { "auth/login" } else { "api/login" };
        let (bytes, cookie) =
            api.send(login, Some(json!({"username":user,"password":password})))?;
        if direct {
            let v: Value =
                serde_json::from_slice(&bytes).map_err(|_| "Некорректный ответ Navidrome")?;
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
        if cookie.starts_with("__Secure-") && url.scheme() != "https" {
            return Err("Для этой сессии нужен HTTPS".into());
        }
        api.cookie = cookie;
        Ok(api)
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
        let mut h = Easy::new();
        let mut bytes = Vec::new();
        let mut cookie = String::new();
        let run = || -> std::result::Result<(), curl::Error> {
            h.url(&format!("{}{path}", self.base))?;
            h.timeout(Duration::from_secs(25))?;
            if !self.cookie.is_empty() {
                h.cookie(&self.cookie)?;
            }
            if let Some(b) = body {
                if self.subsonic.is_some() {
                    h.post_fields_copy(form(&b).as_bytes())?;
                } else {
                    let mut headers = List::new();
                    headers.append("X-Player: 1")?;
                    headers.append("Content-Type: application/json")?;
                    headers.append(&format!(
                        "Origin: {}",
                        Url::parse(&self.base)
                            .unwrap()
                            .origin()
                            .ascii_serialization()
                    ))?;
                    h.http_headers(headers)?;
                    h.post_fields_copy(b.to_string().as_bytes())?;
                }
            }
            let mut t = h.transfer();
            t.header_function(|line| {
                if let Ok(s) = std::str::from_utf8(line)
                    && let Some((key, value)) = s.split_once(':')
                    && key.eq_ignore_ascii_case("set-cookie")
                {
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
            200..=299 => Ok((bytes, cookie)),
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
