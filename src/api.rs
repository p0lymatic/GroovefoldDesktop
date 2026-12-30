use curl::easy::{Easy, List};
use serde_json::{Value, json};
use std::time::Duration;
use url::Url;

#[derive(Clone, Default)]
pub struct Api {
    pub base: String,
    pub cookie: String,
}
pub type Result<T> = std::result::Result<T, String>;

impl Api {
    pub fn login(base: String, user: String, password: String) -> Result<Self> {
        let url = Url::parse(&base).map_err(|_| "Укажите полный URL Groovefold")?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Проверьте адрес сервера".into());
        }
        let mut api = Self {
            base: format!("{}/api/", url.as_str().trim_end_matches('/')),
            cookie: String::new(),
        };
        let (_, cookie) = api.fetch("login", Some(json!({"username":user,"password":password})))?;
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
        format!("{}{method}", self.base)
    }
    pub fn fetch(&self, method: &str, body: Option<Value>) -> Result<(Vec<u8>, String)> {
        let mut h = Easy::new();
        let mut bytes = Vec::new();
        let mut cookie = String::new();
        let run = || -> std::result::Result<(), curl::Error> {
            h.url(&self.url(method))?;
            h.timeout(Duration::from_secs(25))?;
            h.cookie(&self.cookie)?;
            if let Some(b) = body {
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
                    .unwrap_or("Проверьте адрес Groovefold")
            )),
        }
    }
    pub fn request(&self, path: &str, data: Option<Value>) -> Result<Value> {
        serde_json::from_slice(&self.fetch(path, data)?.0)
            .map_err(|_| "Ожидался JSON от Groovefold".into())
    }
}
pub fn encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}
