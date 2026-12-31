use super::*;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn create(folder: &Path, title: &str, ext: &str) -> io::Result<(File, PathBuf)> {
    let safe: String = title
        .chars()
        .take(55)
        .map(|c| {
            if c.is_alphanumeric() || " -_()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ext = match ext.to_ascii_lowercase().as_str() {
        "flac" | "mp3" | "aac" | "m4a" | "alac" | "ogg" | "opus" | "wav" | "aiff" | "wma"
        | "ape" | "dsf" | "dff" | "zip" | "m3u8" => ext,
        _ => "bin",
    };
    for i in 0..1000 {
        let suffix = if i == 0 {
            String::new()
        } else {
            format!(" ({i})")
        };
        let path = folder.join(format!("Groovefold - {}{suffix}.{ext}", safe.trim()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            r => return r.map(|f| (f, path)),
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}
fn m3u(mut out: impl Write, tracks: &[V]) -> io::Result<()> {
    writeln!(out, "#EXTM3U")?;
    for t in tracks {
        let label = format!("{} - {}", field(t, "artist"), name(t)).replace(['\r', '\n'], " ");
        writeln!(
            out,
            "#EXTINF:{},{label}",
            t["duration"].as_f64().unwrap_or_default().round() as u64
        )?;
        let path = field(t, "path").replace(['\r', '\n'], " ");
        let path = if path.is_empty() { &label } else { &path };
        writeln!(
            out,
            "{}{path}",
            if path.starts_with('#') { "./" } else { "" }
        )?;
    }
    Ok(())
}
fn download(api: &Api, id: &str, out: &mut File) -> anyhow::Result<()> {
    let initial = url::Url::parse(&api.url(&format!("download?id={}", encode(id))))?;
    let mut current = initial.clone();
    let mut trusted = true;
    let mut visited = std::collections::HashSet::from([current.to_string()]);
    let mut h = curl::easy::Easy::new();
    let mut redirects = 0usize;
    let (code, mime, written) = loop {
        h.reset();
        h.url(current.as_str())?;
        if trusted && !api.cookie.is_empty() {
            h.cookie(&api.cookie)?;
        }
        h.connect_timeout(Duration::from_secs(10))?;
        h.low_speed_limit(10)?;
        h.low_speed_time(Duration::from_secs(60))?;
        h.fail_on_error(true)?;
        let status = std::cell::Cell::new(0u32);
        let mut location: Option<String> = None;
        let mut written = 0u64;
        let mut write_err = false;
        {
            let mut t = h.transfer();
            t.header_function(|line| {
                if let Ok(s) = std::str::from_utf8(line) {
                    if s.starts_with("HTTP/") {
                        status.set(
                            s.split_whitespace()
                                .nth(1)
                                .and_then(|c| c.parse().ok())
                                .unwrap_or(0),
                        );
                        location = None;
                    } else if let Some((key, value)) = s.split_once(':')
                        && key.eq_ignore_ascii_case("location")
                    {
                        location = Some(value.trim().to_owned());
                    }
                }
                true
            })?;
            t.write_function(|chunk| {
                if crate::api::is_redirect_status(status.get()) {
                    return Ok(chunk.len());
                }
                if out.write_all(chunk).is_ok() {
                    written += chunk.len() as u64;
                    Ok(chunk.len())
                } else {
                    write_err = true;
                    Ok(0)
                }
            })?;
            t.perform()?;
        }
        let code = h.response_code()?;
        if crate::api::is_redirect_status(code) {
            if redirects >= crate::api::MAX_REDIRECTS {
                anyhow::bail!(
                    "Слишком много перенаправлений (больше {})",
                    crate::api::MAX_REDIRECTS
                );
            }
            let loc = location
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("Перенаправление ({code}) без адреса Location"))?;
            let next = crate::api::resolve_redirect(&current, loc).map_err(anyhow::Error::msg)?;
            if !visited.insert(next.to_string()) {
                anyhow::bail!(
                    "Обнаружен цикл перенаправлений ({})",
                    crate::api::display_url(&next)
                );
            }
            trusted = trusted && crate::api::same_origin_or_upgrade(&initial, &next);
            current = next;
            redirects += 1;
            continue;
        }
        anyhow::ensure!(!write_err, "Ошибка записи файла");
        let mime = h.content_type()?.unwrap_or_default().to_ascii_lowercase();
        break (code, mime, written);
    };
    anyhow::ensure!(
        code == 200
            && written > 0
            && !mime.starts_with("text/")
            && !mime.contains("json")
            && !mime.contains("xml"),
        "Вместо файла сервер прислал ошибку"
    );
    out.sync_all()?;
    Ok(())
}
impl Deck {
    pub fn export(&mut self, kind: &'static str, cx: &mut Cx) {
        let api = self.api.clone().unwrap();
        let id = field(&self.detail, "id").to_owned();
        if id.is_empty() {
            self.message = "Нет ID для скачивания".into();
            return;
        }
        let title = name(&self.detail).to_owned();
        let ext = match kind {
            "song" => field(&self.detail, "suffix"),
            "m3u8" => "m3u8",
            _ => "zip",
        }
        .to_owned();
        let tracks = self.tracks.clone();
        let session = self.session;
        self.drawer.clear();
        self.message = "Сохранение в Загрузки…".into();
        work(
            cx,
            move || -> anyhow::Result<PathBuf> {
                let folder = dirs::download_dir()
                    .or_else(|| dirs::home_dir().map(|p| p.join("Downloads")))
                    .ok_or_else(|| anyhow::anyhow!("Папка загрузок не найдена"))?;
                std::fs::create_dir_all(&folder)?;
                let (mut out, path) = create(&folder, &title, &ext)?;
                let result = if kind == "m3u8" {
                    m3u(&mut out, &tracks)
                        .and_then(|_| out.sync_all())
                        .map_err(Into::into)
                } else {
                    download(&api, &id, &mut out)
                };
                drop(out);
                if let Err(e) = result {
                    let _ = std::fs::remove_file(&path);
                    return Err(e);
                }
                Ok(path)
            },
            move |s, r, _| {
                if s.session == session {
                    s.message = match r {
                        Ok(path) => format!("Сохранено в {}", path.display()),
                        Err(e) => format!("Не удалось сохранить файл. {e}"),
                    }
                }
            },
        )
    }
}
#[::core::prelude::v1::test]
fn export_is_local_and_single_line() {
    let mut buf = vec![];
    m3u(
        &mut buf,
        &[json!({"artist":"Test","title":"A\nB","path":"#file\r\nname","duration":5.7})],
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(buf).unwrap(),
        "#EXTM3U\n#EXTINF:6,Test - A B\n./#file  name\n"
    )
}
#[::core::prelude::v1::test]
fn filenames_are_unique_and_confined() {
    let dir = std::env::temp_dir().join(format!("groovefold-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let make = || create(&dir, "../escape:..", "../../bad").unwrap().1;
    let a = make();
    let b = make();
    assert_eq!(a.parent(), Some(dir.as_path()));
    assert_ne!(a, b);
    assert_eq!(a.extension().unwrap(), "bin");
    std::fs::remove_file(a).unwrap();
    std::fs::remove_file(b).unwrap();
    std::fs::remove_dir(dir).unwrap()
}

#[::core::prelude::v1::test]
fn download_follows_redirects_and_strips_cookie_cross_origin() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let cdn = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", origin.local_addr().unwrap());
    let cdn_url = format!("http://{}/file.flac", cdn.local_addr().unwrap());
    let cdn_url_srv = cdn_url.clone();
    let t1 = std::thread::spawn(move || {
        // First hop: same-origin redirect, keeps Cookie.
        let (mut s, _) = origin.accept().unwrap();
        let mut req = String::new();
        let mut r = BufReader::new(&s);
        while !req.ends_with("\r\n\r\n") {
            assert_ne!(r.read_line(&mut req).unwrap(), 0);
        }
        assert!(req.contains("Cookie: groovefold=dl"), "{req}");
        let body = "<html>redirect 1</html>";
        write!(
            s,
            "HTTP/1.1 302 Found\r\nLocation: /api/download2?id=1\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        // Second hop: same-origin, redirects cross-origin to CDN.
        let (mut s, _) = origin.accept().unwrap();
        let mut req = String::new();
        let mut r = BufReader::new(&s);
        while !req.ends_with("\r\n\r\n") {
            assert_ne!(r.read_line(&mut req).unwrap(), 0);
        }
        assert!(req.contains("Cookie: groovefold=dl"), "{req}");
        let body = "<html>redirect 2</html>";
        write!(
            s,
            "HTTP/1.1 302 Found\r\nLocation: {cdn_url_srv}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    let t2 = std::thread::spawn(move || {
        let (mut s, _) = cdn.accept().unwrap();
        let mut req = String::new();
        let mut r = BufReader::new(&s);
        while !req.ends_with("\r\n\r\n") {
            assert_ne!(r.read_line(&mut req).unwrap(), 0);
        }
        assert!(!req.to_ascii_lowercase().contains("cookie:"), "{req}");
        let payload = b"fLaC-mock-audio";
        write!(
            s,
            "HTTP/1.1 200 OK\r\nContent-Type: audio/flac\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            payload.len()
        )
        .unwrap();
        s.write_all(payload).unwrap();
    });
    let api = Api::connect_for_test(base, "groovefold=dl".into());
    let dir = std::env::temp_dir().join(format!("groovefold-dl-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let (mut file, path) = create(&dir, "track", "flac").unwrap();
    download(&api, "1", &mut file).unwrap();
    drop(file);
    let mut got = Vec::new();
    File::open(&path).unwrap().read_to_end(&mut got).unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
    assert_eq!(got, b"fLaC-mock-audio");
    t1.join().unwrap();
    t2.join().unwrap();
}
