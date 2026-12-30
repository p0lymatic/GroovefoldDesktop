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
    let mut h = curl::easy::Easy::new();
    h.url(&api.url(&format!("download?id={}", encode(id))))?;
    if !api.cookie.is_empty() {
        h.cookie(&api.cookie)?
    }
    h.connect_timeout(Duration::from_secs(10))?;
    h.low_speed_limit(10)?;
    h.low_speed_time(Duration::from_secs(60))?;
    h.fail_on_error(true)?;
    {
        let mut t = h.transfer();
        t.write_function(|chunk| {
            Ok(if out.write_all(chunk).is_ok() {
                chunk.len()
            } else {
                0
            })
        })?;
        t.perform()?;
    }
    let mime = h.content_type()?.unwrap_or_default();
    anyhow::ensure!(
        h.response_code()? == 200
            && h.download_size()? > 0.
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
