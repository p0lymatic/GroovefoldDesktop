use curl::easy::{Easy, List};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

pub const MAX_REDIRECTS: usize = 8;

enum ExecError {
    Redirect(String),
    Other(String),
}

impl From<ExecError> for String {
    fn from(e: ExecError) -> Self {
        match e {
            ExecError::Redirect(s) | ExecError::Other(s) => s,
        }
    }
}

struct Probe {
    value: Value,
    final_url: Option<Url>,
    auth_gated: bool,
}

fn is_navidrome_ping(v: &Value) -> bool {
    v["subsonic-response"]["type"] == "navidrome"
}

fn is_subsonic_ping(v: &Value) -> bool {
    is_navidrome_ping(v) || v["subsonic-response"]["version"].is_string()
}

fn looks_like_html(bytes: &[u8]) -> bool {
    let trimmed = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map(|i| &bytes[i..])
        .unwrap_or(&[]);
    if trimmed.starts_with(b"<") {
        return true;
    }
    let lower = String::from_utf8_lossy(trimmed).to_ascii_lowercase();
    lower.contains("<html") || lower.contains("<!doctype")
}

fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76a_a478,
        0xe8c7_b756,
        0x2420_70db,
        0xc1bd_ceee,
        0xf57c_0faf,
        0x4787_c62a,
        0xa830_4613,
        0xfd46_9501,
        0x6980_98d8,
        0x8b44_f7af,
        0xffff_5bb1,
        0x895c_d7be,
        0x6b90_1122,
        0xfd98_7193,
        0xa679_438e,
        0x49b4_0821,
        0xf61e_2562,
        0xc040_b340,
        0x265e_5a51,
        0xe9b6_c7aa,
        0xd62f_105d,
        0x0244_1453,
        0xd8a1_e681,
        0xe7d3_fbc8,
        0x21e1_cde6,
        0xc337_07d6,
        0xf4d5_0d87,
        0x455a_14ed,
        0xa9e3_e905,
        0xfcef_a3f8,
        0x676f_02d9,
        0x8d2a_4c8a,
        0xfffa_3942,
        0x8771_f681,
        0x6d9d_6122,
        0xfde5_380c,
        0xa4be_ea44,
        0x4bde_cfa9,
        0xf6bb_4b60,
        0xbebf_bc70,
        0x289b_7ec6,
        0xeaa1_27fa,
        0xd4ef_3085,
        0x0488_1d05,
        0xd9d4_d039,
        0xe6db_99e5,
        0x1fa2_7cf8,
        0xc4ac_5665,
        0xf429_2244,
        0x432a_ff97,
        0xab94_23a7,
        0xfc93_a039,
        0x655b_59c3,
        0x8f0c_cc92,
        0xffef_f47d,
        0x8584_5dd1,
        0x6fa8_7e4f,
        0xfe2c_e6e0,
        0xa301_4314,
        0x4e08_11a1,
        0xf753_7e82,
        0xbd3a_f235,
        0x2ad7_d2bb,
        0xeb86_d391,
    ];
    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            *word = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let next = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(next.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

fn random_salt() -> String {
    use std::io::Read;
    let mut buf = [0u8; 8];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .is_err()
    {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let pid = std::process::id();
        let mut h = RandomState::new().build_hasher();
        h.write_u128(nanos);
        h.write_u32(pid);
        let a = h.finish() as u32;
        let mut h2 = RandomState::new().build_hasher();
        h2.write_u64(u64::from(a) ^ (nanos as u64));
        let b = h2.finish() as u32;
        buf[..4].copy_from_slice(&a.to_le_bytes());
        buf[4..].copy_from_slice(&b.to_le_bytes());
    }
    let mut out = String::with_capacity(16);
    for byte in buf {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

struct Response {
    status: u32,
    bytes: Vec<u8>,
    cookie: String,
    total: Option<usize>,
    final_url: Url,
    redirects: Vec<Url>,
}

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
        let mut matched = false;
        let mut subsonic_ready = false;
        let mut navidrome_ping = false;
        let mut auth_gated = false;
        if mode != LoginMode::Navidrome {
            let probe = api.probe("api/config");
            auth_gated |= probe.auth_gated;
            api.config = probe.value.clone();
            if probe.value["appName"] == "Groovefold" {
                matched = true;
                if let Some(u) = probe.final_url {
                    api.update_base_from_probe(&u, "api/config", true);
                }
            } else {
                if let Some(u) = probe.final_url {
                    api.update_base_from_probe(&u, "api/config", false);
                }
                if mode == LoginMode::Auto {
                    let ping = api.probe("rest/ping.view?f=json");
                    auth_gated |= ping.auth_gated;
                    if is_subsonic_ping(&ping.value) {
                        direct = true;
                        matched = true;
                        subsonic_ready = true;
                        navidrome_ping = is_navidrome_ping(&ping.value);
                        if let Some(u) = ping.final_url {
                            api.update_base_from_probe(&u, "rest/ping.view", true);
                        }
                    } else if let Some(u) = ping.final_url {
                        api.update_base_from_probe(&u, "rest/ping.view", false);
                    }
                }
                if !matched && Url::parse(&api.base).unwrap().path() == "/" {
                    let listen = api.probe("listen/api/config");
                    auth_gated |= listen.auth_gated;
                    if listen.value["appName"] == "Groovefold" {
                        matched = true;
                        api.config = listen.value;
                        if let Some(b) = listen
                            .final_url
                            .and_then(|u| strip_probe_suffix(&u, "api/config"))
                        {
                            api.base = b;
                        } else {
                            api.base.push_str("listen/");
                        }
                    }
                }
            }
        } else {
            let ping = api.probe("rest/ping.view?f=json");
            auth_gated |= ping.auth_gated;
            let is_sub = is_subsonic_ping(&ping.value);
            matched = is_sub;
            subsonic_ready = is_sub;
            navidrome_ping = is_navidrome_ping(&ping.value);
            if let Some(u) = ping.final_url {
                api.update_base_from_probe(&u, "rest/ping.view", is_sub);
            }
        }
        if !matched && Url::parse(&api.base).unwrap().path() == "/" {
            let (found, root_gated) = api.discover_from_root(mode);
            auth_gated |= root_gated;
            if let Some((found_direct, found_nd_ping, found_base, found_config)) = found {
                api.base = found_base;
                if let Some(cfg) = found_config {
                    api.config = cfg;
                }
                direct = found_direct;
                matched = true;
                subsonic_ready = found_direct;
                navidrome_ping = found_nd_ping;
            }
        }
        if !matched && auth_gated {
            let origin_root = format!(
                "{}/",
                Url::parse(&api.base)
                    .unwrap()
                    .origin()
                    .ascii_serialization()
            );
            let root_probe = Self {
                base: origin_root.clone(),
                ..Self::default()
            };
            let ping = root_probe.probe("rest/ping.view?f=json");
            if is_subsonic_ping(&ping.value) {
                api.base = origin_root;
                if let Some(u) = ping.final_url {
                    api.update_base_from_probe(&u, "rest/ping.view", true);
                }
                direct = true;
                subsonic_ready = true;
                navidrome_ping = is_navidrome_ping(&ping.value);
            }
        }
        if direct && subsonic_ready && (auth_gated || !navidrome_ping) {
            api.connect_subsonic(user, &password)?;
            return Ok(api);
        }
        let login = if direct { "auth/login" } else { "api/login" };
        let start_url = Url::parse(&format!("{}{login}", api.base))
            .map_err(|_| "Некорректный адрес запроса".to_string())?;
        let res = match api.execute_inner(
            "POST",
            start_url,
            Some(json!({"username":user,"password":password})),
            false,
            false,
            false,
        ) {
            Ok(res) => res,
            Err(ExecError::Redirect(_)) if direct && subsonic_ready => {
                api.connect_subsonic(user, &password)?;
                return Ok(api);
            }
            Err(e) => return Err(e.into()),
        };
        if direct && subsonic_ready {
            if res.status == 429 {
                return Err(
                    status_result(res.status, res.bytes, res.cookie, res.total).unwrap_err()
                );
            }
            if (200..=299).contains(&res.status)
                && let Ok(v) = serde_json::from_slice::<Value>(&res.bytes)
                && v["username"].as_str().is_some_and(|s| !s.is_empty())
                && v["subsonicToken"].as_str().is_some_and(|s| !s.is_empty())
                && v["subsonicSalt"].as_str().is_some_and(|s| !s.is_empty())
            {
                api.user = json!({"username":v["username"],"id":v["id"],"isAdmin":v["isAdmin"],"soulseek":v["soulseek"]});
                *api.jwt.lock().unwrap() = v["token"].as_str().unwrap_or_default().into();
                let mut auth = url::form_urlencoded::Serializer::new(String::new());
                for (key, field) in [
                    ("u", "username"),
                    ("t", "subsonicToken"),
                    ("s", "subsonicSalt"),
                ] {
                    auth.append_pair(key, v[field].as_str().unwrap());
                }
                auth.extend_pairs([("v", "1.16.1"), ("c", "GroovefoldDesktop"), ("f", "json")]);
                api.subsonic = Some(auth.finish());
                return Ok(api);
            }
            api.connect_subsonic(user, &password)?;
            return Ok(api);
        }
        let (bytes, cookie, _) = status_result(res.status, res.bytes, res.cookie, res.total)?;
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
        if cookie.starts_with("__Secure-") && res.final_url.scheme() != "https" {
            return Err("Для этой сессии нужен HTTPS".into());
        }
        api.update_base_from_probe(&res.final_url, login, false);
        api.cookie = cookie;
        api.user = api
            .request("me", None)
            .map_err(|e| format!("Groovefold не подтвердил сессию. {e}"))?;
        Ok(api)
    }
    fn connect_subsonic(&mut self, user: &str, password: &str) -> Result<()> {
        let salt = random_salt();
        let token = md5_hex(format!("{password}{salt}").as_bytes());
        let mut auth = url::form_urlencoded::Serializer::new(String::new());
        auth.extend_pairs([
            ("u", user),
            ("t", token.as_str()),
            ("s", salt.as_str()),
            ("v", "1.16.1"),
            ("c", "GroovefoldDesktop"),
            ("f", "json"),
        ]);
        self.subsonic = Some(auth.finish());
        let bytes = match self.fetch("ping", None) {
            Ok((bytes, _)) => bytes,
            Err(e) => {
                self.subsonic = None;
                return Err(e);
            }
        };
        let mut value: Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => {
                self.subsonic = None;
                return Err("Ожидался JSON от музыкального сервера".into());
            }
        };
        let Some(sub) = value.get_mut("subsonic-response").map(Value::take) else {
            self.subsonic = None;
            return Err("Некорректный ответ Subsonic".into());
        };
        if sub["status"] != "ok" {
            self.subsonic = None;
            if sub["error"]["code"].as_u64() == Some(40) {
                return Err("Проверьте логин и пароль или войдите заново".into());
            }
            return Err(sub["error"]["message"]
                .as_str()
                .unwrap_or("Ошибка Subsonic")
                .into());
        }
        *self.jwt.lock().unwrap() = String::new();
        self.user = match self.request(&format!("getUser?username={}", encode(user)), None) {
            Ok(v) if v["user"].is_object() => json!({
                "username": v["user"]["username"].as_str().unwrap_or(user),
                "id": "",
                "isAdmin": v["user"]["adminRole"].as_bool().unwrap_or(false),
                "soulseek": false
            }),
            _ => json!({
                "username": user,
                "id": "",
                "isAdmin": false,
                "soulseek": false
            }),
        };
        Ok(())
    }
    fn update_base_from_probe(&mut self, final_url: &Url, suffix: &str, verified: bool) {
        let Some(candidate) = strip_probe_suffix(final_url, suffix) else {
            return;
        };
        if candidate == self.base {
            return;
        }
        if verified {
            self.base = candidate;
            return;
        }
        if let (Ok(old), Ok(new)) = (Url::parse(&self.base), Url::parse(&candidate))
            && same_origin_or_upgrade(&old, &new)
        {
            self.base = candidate;
        }
    }
    fn discover_from_root(
        &self,
        mode: LoginMode,
    ) -> (Option<(bool, bool, String, Option<Value>)>, bool) {
        let Ok(start_url) = Url::parse(&self.base) else {
            return (None, false);
        };
        let Ok(res) = self.execute_inner("GET", start_url.clone(), None, false, false, true) else {
            return (None, false);
        };
        let mut auth_gated = !same_origin_or_upgrade(&start_url, &res.final_url);
        if res.redirects.is_empty() {
            return (None, auth_gated);
        }
        let mut candidates = Vec::new();
        for target in &res.redirects {
            let mut u = target.clone();
            u.set_query(None);
            u.set_fragment(None);
            let path = u.path().to_owned();
            if path.ends_with('/') {
                let s: String = u.clone().into();
                if s != self.base && !candidates.contains(&s) {
                    candidates.push(s);
                }
            }
            if let Some(stripped) = path.strip_suffix("/app/") {
                let mut parent = u;
                parent.set_path(&if stripped.is_empty() {
                    "/".to_string()
                } else {
                    format!("{stripped}/")
                });
                let s: String = parent.into();
                if s != self.base && !candidates.contains(&s) {
                    candidates.push(s);
                }
            }
        }
        for candidate in candidates.into_iter().take(4) {
            let mut probe_api = Self {
                base: candidate,
                ..Self::default()
            };
            if mode != LoginMode::Navidrome {
                let cfg = probe_api.probe("api/config");
                auth_gated |= cfg.auth_gated;
                if cfg.value["appName"] == "Groovefold" {
                    if let Some(u) = cfg.final_url {
                        probe_api.update_base_from_probe(&u, "api/config", true);
                    }
                    return (
                        Some((false, false, probe_api.base, Some(cfg.value))),
                        auth_gated,
                    );
                }
            }
            if mode != LoginMode::Groovefold {
                let ping = probe_api.probe("rest/ping.view?f=json");
                auth_gated |= ping.auth_gated;
                if is_subsonic_ping(&ping.value) {
                    if let Some(u) = ping.final_url {
                        probe_api.update_base_from_probe(&u, "rest/ping.view", true);
                    }
                    return (
                        Some((true, is_navidrome_ping(&ping.value), probe_api.base, None)),
                        auth_gated,
                    );
                }
            }
        }
        (None, auth_gated)
    }
    fn probe(&self, path: &str) -> Probe {
        let Ok(start_url) = Url::parse(&format!("{}{path}", self.base)) else {
            return Probe {
                value: Value::Null,
                final_url: None,
                auth_gated: false,
            };
        };
        match self.execute_inner("GET", start_url.clone(), None, false, false, true) {
            Ok(res) => {
                let cross_origin = !same_origin_or_upgrade(&start_url, &res.final_url);
                let parsed = serde_json::from_slice::<Value>(&res.bytes).ok();
                let value = if (200..=299).contains(&res.status) {
                    parsed.clone().unwrap_or_default()
                } else {
                    Value::Null
                };
                let auth_gated =
                    cross_origin || (matches!(res.status, 401 | 403) && parsed.is_none());
                Probe {
                    value,
                    final_url: Some(res.final_url),
                    auth_gated,
                }
            }
            Err(_) => Probe {
                value: Value::Null,
                final_url: None,
                auth_gated: false,
            },
        }
    }
    pub fn direct(&self) -> bool {
        self.subsonic.is_some()
    }
    pub fn has_native(&self) -> bool {
        !self.direct() || !self.jwt.lock().unwrap().is_empty()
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
        if !self.has_native() {
            return Err("Эта функция недоступна в режиме Subsonic".into());
        }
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
        let start_url = Url::parse(&format!("{}{path}", self.base))
            .map_err(|_| "Некорректный адрес запроса".to_string())?;
        let send_auth = !self.cookie.is_empty() || (native && self.direct());
        let res = self.execute(verb, start_url, body, native, send_auth, true)?;
        status_result(res.status, res.bytes, res.cookie, res.total)
    }
    fn execute(
        &self,
        verb: &str,
        initial_url: Url,
        body: Option<Value>,
        native: bool,
        send_auth: bool,
        allow_303: bool,
    ) -> Result<Response> {
        self.execute_inner(verb, initial_url, body, native, send_auth, allow_303)
            .map_err(Into::into)
    }
    fn execute_inner(
        &self,
        verb: &str,
        initial_url: Url,
        body: Option<Value>,
        native: bool,
        send_auth: bool,
        allow_303: bool,
    ) -> std::result::Result<Response, ExecError> {
        let is_form = self.direct() && !native;
        let mut current_verb = verb;
        let mut current_body = body.map(|b| if is_form { form(&b) } else { b.to_string() });
        let mut current_url = initial_url.clone();
        let mut trusted = true;
        let mut cookie = String::new();
        let mut redirects = Vec::new();
        let mut visited = HashSet::from([(current_verb, current_url.to_string())]);
        let mut h = Easy::new();
        let mut bytes = Vec::new();

        loop {
            h.reset();
            bytes.clear();
            let mut total = None;
            let mut location: Option<String> = None;
            let mut run = || -> std::result::Result<(), curl::Error> {
                h.url(current_url.as_str())?;
                h.connect_timeout(Duration::from_secs(8))?;
                h.timeout(Duration::from_secs(35))?;
                if trusted && send_auth && !self.cookie.is_empty() {
                    h.cookie(&self.cookie)?;
                }
                let mut headers = List::new();
                if trusted && send_auth && native && self.direct() {
                    headers.append(&format!(
                        "X-ND-Authorization: Bearer {}",
                        self.jwt.lock().unwrap()
                    ))?;
                }
                if trusted && !matches!(current_verb, "GET" | "HEAD") {
                    headers.append("X-Player: 1")?;
                    headers.append(&format!(
                        "Origin: {}",
                        current_url.origin().ascii_serialization()
                    ))?;
                }
                if let Some(b) = &current_body {
                    if !is_form {
                        headers.append("Content-Type: application/json")?;
                    }
                    h.post_fields_copy(b.as_bytes())?;
                }
                h.custom_request(current_verb)?;
                h.http_headers(headers)?;
                let mut t = h.transfer();
                t.header_function(|line| {
                    if let Ok(s) = std::str::from_utf8(line) {
                        if s.starts_with("HTTP/") {
                            location = None;
                            total = None;
                        } else if let Some((key, value)) = s.split_once(':') {
                            if native && key.eq_ignore_ascii_case("X-Total-Count") {
                                total = value.trim().parse().ok();
                            }
                            if trusted
                                && native
                                && self.direct()
                                && key.eq_ignore_ascii_case("X-ND-Authorization")
                            {
                                let token = value.trim().trim_start_matches("Bearer ");
                                if !token.is_empty() {
                                    *self.jwt.lock().unwrap() = token.into()
                                }
                            }
                            if key.eq_ignore_ascii_case("location") {
                                location = Some(value.trim().to_owned());
                            }
                            if trusted && key.eq_ignore_ascii_case("set-cookie") {
                                let v = value.split(';').next().unwrap().trim();
                                if v.starts_with("groovefold=")
                                    || v.starts_with("__Secure-groovefold=")
                                {
                                    cookie = v.into()
                                }
                            }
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
            run().map_err(|e| ExecError::Other(e.to_string()))?;
            let status = h.response_code().unwrap_or_default();
            if is_redirect_status(status) {
                if redirects.len() >= MAX_REDIRECTS {
                    return Err(ExecError::Other(format!(
                        "Слишком много перенаправлений (больше {MAX_REDIRECTS}). Проверьте настройки сервера"
                    )));
                }
                let loc = location.as_deref().ok_or_else(|| {
                    ExecError::Other(format!("Перенаправление ({status}) без адреса Location"))
                })?;
                let next = resolve_redirect(&current_url, loc).map_err(ExecError::Other)?;
                let next_trusted = trusted && same_origin_or_upgrade(&initial_url, &next);
                if matches!(status, 307 | 308) {
                    if !matches!(current_verb, "GET" | "HEAD") && !next_trusted {
                        return Err(ExecError::Redirect(format!(
                            "Сервер перенаправил {current_verb}-запрос на другой адрес ({}). Укажите конечный адрес сервера",
                            display_url(&next)
                        )));
                    }
                } else if !matches!(current_verb, "GET" | "HEAD") {
                    if status == 303 && allow_303 {
                        current_verb = "GET";
                        current_body = None;
                    } else {
                        return Err(ExecError::Redirect(format!(
                            "Перенаправление ({status}) при {current_verb} на {}. Укажите конечный адрес сервера",
                            display_url(&next)
                        )));
                    }
                }
                if !visited.insert((current_verb, next.to_string())) {
                    return Err(ExecError::Other(format!(
                        "Обнаружен цикл перенаправлений ({})",
                        display_url(&next)
                    )));
                }
                redirects.push(next.clone());
                trusted = next_trusted;
                current_url = next;
                continue;
            }
            return Ok(Response {
                status,
                bytes,
                cookie,
                total,
                final_url: current_url,
                redirects,
            });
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
fn status_result(
    status: u32,
    bytes: Vec<u8>,
    cookie: String,
    total: Option<usize>,
) -> Result<(Vec<u8>, String, Option<usize>)> {
    match status {
        200..=299 => Ok((bytes, cookie, total)),
        403 => Err("Нет доступа. Проверьте права и публичный адрес сервера (Origin)".into()),
        404 => Err("Адрес API не найден. Проверьте префикс пути и способ входа".into()),
        429 => Err("Слишком много попыток. Попробуйте позже".into()),
        401 => {
            if looks_like_html(&bytes) {
                Err("Сервер требует внешнюю авторизацию (OAuth / прокси)".into())
            } else {
                Err("Проверьте логин и пароль или войдите заново".into())
            }
        }
        code => Err(format!(
            "HTTP {code} · {}",
            serde_json::from_slice::<Value>(&bytes).unwrap_or_default()["error"]
                .as_str()
                .unwrap_or("Проверьте адрес сервера")
        )),
    }
}
pub fn is_redirect_status(code: u32) -> bool {
    matches!(code, 301 | 302 | 303 | 307 | 308)
}
pub fn display_url(url: &Url) -> String {
    let mut clean = url.clone();
    clean.set_query(None);
    clean.set_fragment(None);
    clean.into()
}
pub fn resolve_redirect(current: &Url, location: &str) -> Result<Url> {
    let location = location.trim();
    if location.is_empty() {
        return Err("Перенаправление без адреса Location".into());
    }
    let mut next = current
        .join(location)
        .map_err(|_| "Некорректный адрес перенаправления".to_string())?;
    next.set_fragment(None);
    if !matches!(next.scheme(), "http" | "https") {
        return Err(format!(
            "Неподдерживаемый протокол перенаправления ({})",
            next.scheme()
        ));
    }
    if !next.username().is_empty() || next.password().is_some() {
        return Err("Некорректный адрес перенаправления".into());
    }
    if current.scheme() == "https" && next.scheme() == "http" {
        return Err(format!(
            "Небезопасное перенаправление с HTTPS на HTTP ({})",
            display_url(&next)
        ));
    }
    Ok(next)
}
pub fn same_origin_or_upgrade(from: &Url, to: &Url) -> bool {
    if from.origin() == to.origin() {
        return true;
    }
    from.scheme() == "http"
        && to.scheme() == "https"
        && from.host() == to.host()
        && from.port_or_known_default() == Some(80)
        && to.port_or_known_default() == Some(443)
}
fn strip_probe_suffix(final_url: &Url, suffix: &str) -> Option<String> {
    let mut u = final_url.clone();
    u.set_query(None);
    u.set_fragment(None);
    let path = u.path().trim_end_matches('/');
    let needle = format!("/{}", suffix.trim_matches('/'));
    let base_path = path.strip_suffix(&needle)?;
    let new_path = if base_path.is_empty() {
        "/".to_string()
    } else {
        format!("{base_path}/")
    };
    u.set_path(&new_path);
    Some(u.into())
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

#[cfg(test)]
impl Api {
    pub fn connect_for_test(base: String, cookie: String) -> Self {
        Self {
            base,
            cookie,
            ..Self::default()
        }
    }
}

#[test]
fn redirect_helpers() {
    let https = Url::parse("https://music.example.org/listen/api/config").unwrap();
    let http = Url::parse("http://music.example.org/api/config").unwrap();
    assert_eq!(
        resolve_redirect(&https, "../v2/api/config#frag")
            .unwrap()
            .as_str(),
        "https://music.example.org/listen/v2/api/config"
    );
    assert_eq!(
        resolve_redirect(&https, "/other/api/config")
            .unwrap()
            .as_str(),
        "https://music.example.org/other/api/config"
    );
    assert_eq!(
        resolve_redirect(&https, "//cdn.example.org/cover.jpg")
            .unwrap()
            .as_str(),
        "https://cdn.example.org/cover.jpg"
    );
    assert!(resolve_redirect(&https, "").is_err());
    assert!(resolve_redirect(&https, "file:///etc/passwd").is_err());
    assert!(resolve_redirect(&https, "https://u:p@example.org/").is_err());
    assert!(resolve_redirect(&https, "http://music.example.org/listen/").is_err());
    assert!(same_origin_or_upgrade(&http, &https));
    assert!(!same_origin_or_upgrade(&https, &http));
    assert!(!same_origin_or_upgrade(
        &Url::parse("http://music.example.org:8080/").unwrap(),
        &Url::parse("https://music.example.org:8443/").unwrap()
    ));
    assert!(!same_origin_or_upgrade(
        &https,
        &Url::parse("https://cdn.example.org/").unwrap()
    ));
    assert_eq!(
        display_url(&Url::parse("https://example.org/rest/stream.view?u=a&t=secret#x").unwrap()),
        "https://example.org/rest/stream.view"
    );
    assert_eq!(
        strip_probe_suffix(&https, "api/config").as_deref(),
        Some("https://music.example.org/listen/")
    );
    assert_eq!(
        strip_probe_suffix(
            &Url::parse("https://music.example.org/listen/api/config/").unwrap(),
            "api/config"
        )
        .as_deref(),
        Some("https://music.example.org/listen/")
    );
    assert_eq!(
        strip_probe_suffix(
            &Url::parse("https://music.example.org/music/rest/ping.view?f=json").unwrap(),
            "rest/ping.view"
        )
        .as_deref(),
        Some("https://music.example.org/music/")
    );
    assert!(strip_probe_suffix(&https, "rest/ping.view").is_none());
    assert!(
        strip_probe_suffix(
            &Url::parse("https://music.example.org/not-api/config").unwrap(),
            "api/config"
        )
        .is_none()
    );
    assert!(is_redirect_status(301));
    assert!(is_redirect_status(308));
    assert!(!is_redirect_status(304));
}

#[cfg(test)]
fn read_http_request(socket: &std::net::TcpStream) -> (String, String) {
    use std::io::{BufRead, BufReader, Read};
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut input = BufReader::new(socket);
    let mut headers = String::new();
    while !headers.ends_with("\r\n\r\n") {
        assert_ne!(input.read_line(&mut headers).unwrap(), 0);
    }
    let body = if let Some(n) = headers.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.eq_ignore_ascii_case("content-length")
            .then(|| v.trim().parse::<usize>().ok())?
    }) {
        let mut buf = vec![0; n];
        input.read_exact(&mut buf).unwrap();
        String::from_utf8(buf).unwrap()
    } else {
        String::new()
    };
    (headers, body)
}

#[cfg(test)]
fn write_http_response(socket: &mut std::net::TcpStream, status: &str, extra: &str, body: &str) {
    use std::io::Write;
    write!(
        socket,
        "HTTP/1.1 {status}\r\n{extra}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
}

#[test]
fn connect_follows_probe_and_root_redirects() {
    use std::net::TcpListener;
    // Groovefold redirect on api/config -> /listen/api/config.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let cases = [
            (
                "GET /api/config ",
                "302 Found",
                "Location: /listen/api/config\r\n",
                "",
            ),
            (
                "GET /listen/api/config ",
                "200 OK",
                "",
                r#"{"appName":"Groovefold"}"#,
            ),
            (
                "POST /listen/api/login ",
                "200 OK",
                "Set-Cookie: groovefold=redir; Path=/listen/; HttpOnly\r\n",
                "{}",
            ),
            ("GET /listen/api/me ", "200 OK", "", r#"{"username":"u"}"#),
        ];
        for (prefix, status, extra, body) in cases {
            let (mut sock, _) = listener.accept().unwrap();
            let (hdr, _) = read_http_request(&sock);
            assert!(hdr.starts_with(prefix), "expected {prefix}, got {hdr}");
            write_http_response(&mut sock, status, extra, body);
        }
    });
    let api = Api::connect(base.clone(), "u".into(), "p".into(), LoginMode::Auto).unwrap();
    assert_eq!(api.site(), format!("{base}listen/"));
    server.join().unwrap();

    // Navidrome mode follows rest/ping.view redirect before posting credentials.
    let nd_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let nd_base = format!("http://{}/", nd_listener.local_addr().unwrap());
    let nd_server = std::thread::spawn(move || {
        let (mut sock, _) = nd_listener.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("GET /rest/ping.view?f=json "), "{hdr}");
        write_http_response(
            &mut sock,
            "301 Moved Permanently",
            "Location: /music/rest/ping.view?f=json\r\n",
            "",
        );
        let (mut sock, _) = nd_listener.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(
            hdr.starts_with("GET /music/rest/ping.view?f=json "),
            "{hdr}"
        );
        write_http_response(
            &mut sock,
            "200 OK",
            "",
            r#"{"subsonic-response":{"type":"navidrome","status":"failed"}}"#,
        );
        let (mut sock, _) = nd_listener.accept().unwrap();
        let (hdr, body) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /music/auth/login "), "{hdr}");
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap()["username"],
            "nd"
        );
        write_http_response(
            &mut sock,
            "200 OK",
            "",
            r#"{"username":"nd","id":"1","token":"jwt","subsonicToken":"tok","subsonicSalt":"salt"}"#,
        );
    });
    let api = Api::connect(
        nd_base.clone(),
        "nd".into(),
        "pw".into(),
        LoginMode::Navidrome,
    )
    .unwrap();
    assert_eq!(api.site(), format!("{nd_base}music/"));
    assert!(api.direct());
    nd_server.join().unwrap();

    // Root redirect fallback discovers /sub/ when / -> /sub/ -> /sub/app/.
    let root_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let root_base = format!("http://{}/", root_listener.local_addr().unwrap());
    let root_server = std::thread::spawn(move || {
        for (prefix, status, extra, body) in [
            ("GET /api/config ", "404 Not Found", "", "{}"),
            ("GET /rest/ping.view?f=json ", "404 Not Found", "", "{}"),
            ("GET /listen/api/config ", "404 Not Found", "", "{}"),
            ("GET / HTTP/", "302 Found", "Location: /sub/\r\n", ""),
            (
                "GET /sub/ HTTP/",
                "302 Found",
                "Location: /sub/app/\r\n",
                "",
            ),
            ("GET /sub/app/ HTTP/", "200 OK", "", "<html></html>"),
            (
                "GET /sub/api/config ",
                "200 OK",
                "",
                r#"{"appName":"Groovefold"}"#,
            ),
            (
                "POST /sub/api/login ",
                "200 OK",
                "Set-Cookie: groovefold=sub; Path=/sub/; HttpOnly\r\n",
                "{}",
            ),
            ("GET /sub/api/me ", "200 OK", "", r#"{"username":"subu"}"#),
        ] {
            let (mut sock, _) = root_listener.accept().unwrap();
            let (hdr, _) = read_http_request(&sock);
            assert!(hdr.starts_with(prefix), "expected {prefix}, got {hdr}");
            write_http_response(&mut sock, status, extra, body);
        }
    });
    let api = Api::connect(
        root_base.clone(),
        "subu".into(),
        "pw".into(),
        LoginMode::Auto,
    )
    .unwrap();
    assert_eq!(api.site(), format!("{root_base}sub/"));
    root_server.join().unwrap();
}

#[test]
fn transfer_redirect_methods_auth_and_loops() {
    use std::net::TcpListener;
    let main = TcpListener::bind("127.0.0.1:0").unwrap();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let main_base = format!("http://{}/", main.local_addr().unwrap());
    let other_base = format!("http://{}/", other.local_addr().unwrap());
    let other_base_srv = other_base.clone();
    let main_base_other = main_base.clone();

    let server = std::thread::spawn(move || {
        // 1. 307 preserves POST method, body, Cookie, Origin, X-Player.
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, body) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /api/a307 "), "{hdr}");
        assert!(hdr.contains("Cookie: groovefold=secret"));
        assert!(hdr.contains("X-Player: 1"));
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            json!({"k":1})
        );
        write_http_response(
            &mut sock,
            "307 Temporary Redirect",
            "Location: /api/b307\r\n",
            "",
        );
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, body) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /api/b307 "), "{hdr}");
        assert!(hdr.contains("Cookie: groovefold=secret"));
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            json!({"k":1})
        );
        write_http_response(&mut sock, "200 OK", "", r#"{"ok":307}"#);

        // 2. 308 preserves POST method and body.
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /api/a308 "), "{hdr}");
        write_http_response(
            &mut sock,
            "308 Permanent Redirect",
            "Location: /api/b308\r\n",
            "",
        );
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, body) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /api/b308 "), "{hdr}");
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            json!({"k":2})
        );
        write_http_response(&mut sock, "200 OK", "", r#"{"ok":308}"#);

        // 3. 303 on non-login POST switches to GET and drops body & Content-Type.
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /api/a303 "), "{hdr}");
        write_http_response(
            &mut sock,
            "303 See Other",
            "Location: /api/result303\r\n",
            "",
        );
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, body) = read_http_request(&sock);
        assert!(hdr.starts_with("GET /api/result303 "), "{hdr}");
        assert!(!hdr.to_ascii_lowercase().contains("content-type:"));
        assert!(body.is_empty());
        write_http_response(&mut sock, "200 OK", "", r#"{"ok":303}"#);

        // 4. 302 on POST is refused with target URL (query redacted).
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /api/p302 "), "{hdr}");
        write_http_response(
            &mut sock,
            "302 Found",
            "Location: /api/login?token=hidden\r\n",
            "",
        );

        // 5. Cross-origin 307 on POST is refused (never forwarded to `other`).
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /api/x307 "), "{hdr}");
        write_http_response(
            &mut sock,
            "307 Temporary Redirect",
            &format!("Location: {other_base_srv}steal\r\n"),
            "",
        );

        // 6. Cross-origin GET A -> B -> A strips Cookie and never regains trust or accepts Set-Cookie.
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("GET /api/bounce "), "{hdr}");
        assert!(hdr.contains("Cookie: groovefold=secret"));
        write_http_response(
            &mut sock,
            "302 Found",
            &format!("Location: {other_base_srv}hop\r\n"),
            "",
        );
        let (mut sock, _) = main.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("GET /api/back "), "{hdr}");
        assert!(
            !hdr.to_ascii_lowercase().contains("cookie:"),
            "leaked cookie on bounce back: {hdr}"
        );
        write_http_response(
            &mut sock,
            "200 OK",
            "Set-Cookie: groovefold=poison; Path=/\r\n",
            r#"{"ok":"bounce"}"#,
        );

        // 7. Redirect loop detection.
        let (mut sock, _) = main.accept().unwrap();
        let _ = read_http_request(&sock);
        write_http_response(&mut sock, "302 Found", "Location: /api/loop2\r\n", "");
        let (mut sock, _) = main.accept().unwrap();
        let _ = read_http_request(&sock);
        write_http_response(&mut sock, "302 Found", "Location: /api/loop1\r\n", "");

        // 8. Missing Location header.
        let (mut sock, _) = main.accept().unwrap();
        let _ = read_http_request(&sock);
        write_http_response(&mut sock, "302 Found", "", "");

        // 9. Too many redirects (> MAX_REDIRECTS).
        for i in 0..=MAX_REDIRECTS {
            let (mut sock, _) = main.accept().unwrap();
            let _ = read_http_request(&sock);
            write_http_response(
                &mut sock,
                "302 Found",
                &format!("Location: /api/chain/{}\r\n", i + 1),
                "",
            );
        }
    });

    let other_server = std::thread::spawn(move || {
        let (mut sock, _) = other.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("GET /hop "), "{hdr}");
        assert!(
            !hdr.to_ascii_lowercase().contains("cookie:"),
            "leaked cookie cross-origin: {hdr}"
        );
        write_http_response(
            &mut sock,
            "302 Found",
            &format!(
                "Location: {main_base_other}api/back\r\nSet-Cookie: groovefold=evil; Path=/\r\n"
            ),
            "",
        );
    });

    let api = Api {
        base: main_base.clone(),
        cookie: "groovefold=secret".into(),
        ..Api::default()
    };
    assert_eq!(
        api.request("a307", Some(json!({"k":1}))).unwrap()["ok"],
        307
    );
    assert_eq!(
        api.request("a308", Some(json!({"k":2}))).unwrap()["ok"],
        308
    );
    assert_eq!(
        api.request("a303", Some(json!({"k":3}))).unwrap()["ok"],
        303
    );
    let err = api.request("p302", Some(json!({"k":4}))).unwrap_err();
    assert!(
        err.contains("302") && err.contains("/api/login") && !err.contains("hidden"),
        "{err}"
    );
    let err = api.request("x307", Some(json!({"k":5}))).unwrap_err();
    assert!(err.contains("другой адрес"), "{err}");
    let (_, cookie, _) = api.transfer("GET", "api/bounce", None, false).unwrap();
    assert!(cookie.is_empty(), "accepted untrusted Set-Cookie: {cookie}");
    let err = api.request("loop1", None).unwrap_err();
    assert!(err.contains("цикл"), "{err}");
    let err = api.request("noloc", None).unwrap_err();
    assert!(err.contains("Location"), "{err}");
    let err = api.request("chain/0", None).unwrap_err();
    assert!(err.contains("Слишком много"), "{err}");

    server.join().unwrap();
    other_server.join().unwrap();
}

#[test]
fn md5_rfc1321_vectors() {
    let cases = [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        (
            "abcdefghijklmnopqrstuvwxyz",
            "c3fcd3d76192e4007dfb496cca67e13b",
        ),
        (
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            "d174ab98d277d9f5a5611c2c9f419d9f",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(md5_hex(input.as_bytes()), expected, "input={input:?}");
    }
    for (len, expected) in [
        (55, "ef1772b6dff9a122358552954ad0df65"),
        (56, "3b0c8ac703f828b04c6c197006d17218"),
        (63, "b06521f39153d618550606be297466d5"),
        (64, "014842d480b571495a4a0363793f7367"),
    ] {
        assert_eq!(md5_hex(&vec![b'a'; len]), expected, "len={len}");
    }
}

#[test]
fn connect_subsonic_fallback_behind_oauth_proxy() {
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};

    let main_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let oauth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let main_addr = main_listener.local_addr().unwrap();
    let oauth_addr = oauth_listener.local_addr().unwrap();
    let main_base = format!("http://{main_addr}/");
    let oauth_base = format!("http://{oauth_addr}/");
    let stop = Arc::new(AtomicBool::new(false));
    let stop_main = stop.clone();
    let stop_oauth = stop.clone();
    let oauth_base_srv = oauth_base.clone();

    let oauth_server = std::thread::spawn(move || {
        let mut saw_forbidden = false;
        while let Ok((mut sock, _)) = oauth_listener.accept() {
            if stop_oauth.load(Ordering::SeqCst) {
                break;
            }
            let (hdr, body) = read_http_request(&sock);
            let first = hdr.lines().next().unwrap_or_default();
            if !first.starts_with("GET ")
                || first.contains("password")
                || first.contains("t=")
                || body.contains("password")
                || body.contains("secret")
            {
                saw_forbidden = true;
            }
            let page = "<html><body>Sign in</body></html>";
            write!(
                sock,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            )
            .unwrap();
        }
        assert!(!saw_forbidden, "credentials or POST leaked to oauth server");
    });

    let main_server = std::thread::spawn(move || {
        while let Ok((mut sock, _)) = main_listener.accept() {
            if stop_main.load(Ordering::SeqCst) {
                break;
            }
            let (hdr, _) = read_http_request(&sock);
            let target = hdr
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .unwrap_or_default();
            let method = hdr
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().next())
                .unwrap_or_default();
            let (path, query) = target.split_once('?').unwrap_or((target, ""));
            match (method, path) {
                ("GET", "/") => {
                    write_http_response(&mut sock, "302 Found", "Location: /listen/\r\n", "");
                }
                ("GET", "/listen/")
                | ("GET", "/api/config")
                | ("POST", "/api/login")
                | ("POST", "/auth/login") => {
                    write_http_response(
                        &mut sock,
                        "302 Found",
                        &format!("Location: {oauth_base_srv}authorize\r\n"),
                        "",
                    );
                }
                ("GET", "/listen/api/config")
                | ("POST", "/listen/api/login")
                | ("GET", "/listen/rest/ping.view") => {
                    let html = "<html><head><title>401 Authorization Required</title></head><body>nginx</body></html>";
                    write!(
                        sock,
                        "HTTP/1.1 401 Unauthorized\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                        html.len()
                    )
                    .unwrap();
                }
                ("GET", "/rest/ping.view") => {
                    let params: std::collections::HashMap<_, _> =
                        url::form_urlencoded::parse(query.as_bytes())
                            .map(|(k, v)| (k.into_owned(), v.into_owned()))
                            .collect();
                    if let (Some(u), Some(t), Some(s)) =
                        (params.get("u"), params.get("t"), params.get("s"))
                    {
                        if u == "testuser" && *t == md5_hex(format!("secret+{s}").as_bytes()) {
                            write_http_response(
                                &mut sock,
                                "200 OK",
                                "",
                                r#"{"subsonic-response":{"status":"ok","version":"1.16.1","type":"navidrome","openSubsonic":true}}"#,
                            );
                        } else {
                            write_http_response(
                                &mut sock,
                                "200 OK",
                                "",
                                r#"{"subsonic-response":{"status":"failed","version":"1.16.1","type":"navidrome","error":{"code":40,"message":"Wrong username or password"}}}"#,
                            );
                        }
                    } else {
                        write_http_response(
                            &mut sock,
                            "200 OK",
                            "",
                            r#"{"subsonic-response":{"status":"failed","version":"1.16.1","type":"navidrome","error":{"code":10,"message":"missing parameter: 'u'"}}}"#,
                        );
                    }
                }
                ("GET", "/rest/getUser.view") => {
                    write_http_response(
                        &mut sock,
                        "200 OK",
                        "",
                        r#"{"subsonic-response":{"status":"ok","version":"1.16.1","type":"navidrome","user":{"username":"testuser","adminRole":false}}}"#,
                    );
                }
                other => panic!("unexpected request: {other:?} ({hdr})"),
            }
        }
    });

    for url in [main_base.clone(), format!("{main_base}listen/")] {
        for mode in [LoginMode::Auto, LoginMode::Navidrome, LoginMode::Groovefold] {
            let api = Api::connect(url.clone(), "testuser".into(), "secret+".into(), mode).unwrap();
            assert_eq!(api.site(), main_base);
            assert!(api.direct());
            assert!(!api.has_native());
            assert_eq!(api.user["username"], "testuser");
            assert_eq!(api.user["isAdmin"], false);
            assert!(api.native("GET", "song", None).is_err());
        }
    }

    let wrong = Api::connect(
        main_base.clone(),
        "testuser".into(),
        "wrong".into(),
        LoginMode::Auto,
    )
    .err()
    .unwrap();
    assert_eq!(wrong, "Проверьте логин и пароль или войдите заново");

    stop.store(true, Ordering::SeqCst);
    let _ = TcpStream::connect(main_addr);
    let _ = TcpStream::connect(oauth_addr);
    main_server.join().unwrap();
    oauth_server.join().unwrap();

    // Verify 429 on POST auth/login does NOT fall back to Subsonic.
    let rl_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let rl_base = format!("http://{}/", rl_listener.local_addr().unwrap());
    let rl_server = std::thread::spawn(move || {
        let (mut sock, _) = rl_listener.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("GET /rest/ping.view?f=json "), "{hdr}");
        write_http_response(
            &mut sock,
            "200 OK",
            "",
            r#"{"subsonic-response":{"status":"failed","version":"1.16.1","type":"navidrome"}}"#,
        );
        let (mut sock, _) = rl_listener.accept().unwrap();
        let (hdr, _) = read_http_request(&sock);
        assert!(hdr.starts_with("POST /auth/login "), "{hdr}");
        write_http_response(&mut sock, "429 Too Many Requests", "", "{}");
    });
    let rl_err = Api::connect(
        rl_base,
        "testuser".into(),
        "secret+".into(),
        LoginMode::Navidrome,
    )
    .err()
    .unwrap();
    assert!(rl_err.contains("Слишком много"), "{rl_err}");
    rl_server.join().unwrap();

    // Verify HTML 401 vs JSON/empty 401 error messages.
    let html_err = status_result(
        401,
        b"<html><title>401</title></html>".to_vec(),
        String::new(),
        None,
    )
    .unwrap_err();
    assert!(html_err.contains("OAuth"), "{html_err}");
    assert_eq!(
        status_result(401, Vec::new(), String::new(), None).unwrap_err(),
        "Проверьте логин и пароль или войдите заново"
    );
    assert_eq!(
        status_result(401, br#"{"error":"bad"}"#.to_vec(), String::new(), None).unwrap_err(),
        "Проверьте логин и пароль или войдите заново"
    );
}
