use super::*;
pub const QUALITY: &[(&str, &str)] = &[
    ("Оригинал", "raw"),
    ("Opus 96", "opus&maxBitRate=96"),
    ("Opus 160", "opus&maxBitRate=160"),
    ("Opus 256", "opus&maxBitRate=256"),
    ("MP3 128", "mp3&maxBitRate=128"),
    ("MP3 192", "mp3&maxBitRate=192"),
    ("MP3 320", "mp3&maxBitRate=320"),
];
pub struct Music {
    pub audio: Audio,
    pub queue: Vec<V>,
    pub index: usize,
    pub paused: bool,
    pub active: bool,
    pub shuffle: bool,
    pub repeat: u8,
    pub volume: f64,
    pub position: f64,
    pub duration: f64,
    pub radio: bool,
    pub last: Instant,
    pub submitted: bool,
    pub fallback: bool,
    pub started: Instant,
    pub sync_at: Option<Instant>,
    pub live_at: Instant,
}
impl Music {
    pub fn new(api: &Api, v: &V) -> Result<Self, String> {
        let mut p = Self {
            audio: Audio::new(&api.cookie)?,
            queue: vec![],
            index: 0,
            paused: true,
            active: false,
            shuffle: false,
            repeat: 0,
            volume: 0.,
            position: 0.,
            duration: 0.,
            radio: false,
            last: Instant::now(),
            submitted: false,
            fallback: false,
            started: Instant::now(),
            sync_at: None,
            live_at: Instant::now(),
        };
        p.volume(v["volume"].as_f64().unwrap_or(72.));
        p.gain(field(v, "gain"));
        Ok(p)
    }
    pub fn current(&self) -> Option<&V> {
        self.queue.get(self.index)
    }
    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
        self.audio
            .cmd(&["set", "pause", if paused { "yes" } else { "no" }])
    }
    pub fn volume(&mut self, n: f64) {
        self.volume = n.clamp(0., 100.);
        self.audio.cmd(&["set", "volume", &self.volume.to_string()])
    }
    pub fn gain(&self, g: &str) {
        self.audio.cmd(&[
            "set",
            "replaygain",
            match g {
                "album" => "album",
                "track" => "track",
                _ => "no",
            },
        ])
    }
    pub fn stop(&mut self) {
        self.audio.cmd(&["stop"]);
        self.paused = true;
        self.active = false;
        self.position = 0.;
        self.duration = 0.
    }
    pub fn seek(&self, n: f64) {
        if self.active && !self.radio {
            self.audio
                .cmd(&["seek", &n.max(0.).to_string(), "absolute"])
        }
    }
    pub fn change(&mut self) {
        self.sync_at = Some(Instant::now())
    }
    pub fn swap(&mut self, i: usize, j: usize) {
        if i >= self.queue.len() || j >= self.queue.len() {
            return;
        }
        self.queue.swap(i, j);
        if self.index == i {
            self.index = j
        } else if self.index == j {
            self.index = i
        }
        self.change()
    }
    pub fn remove(&mut self, i: usize) {
        if i >= self.queue.len() {
            return;
        }
        if i == self.index {
            self.stop()
        } else if i < self.index {
            self.index -= 1
        }
        self.queue.remove(i);
        self.index = self.index.min(self.queue.len().saturating_sub(1));
        self.change()
    }
}
impl Deck {
    pub fn play(&mut self, i: usize, cx: &mut Cx) {
        self.follow.clear();
        self.start(i, false, cx)
    }
    pub fn start(&mut self, i: usize, retry: bool, cx: &mut Cx) {
        let (Some(api), Some(p)) = (&self.api, &mut self.music) else {
            return;
        };
        let Some(v) = p.queue.get(i) else { return };
        let radio = field(v, "streamUrl");
        let id = field(v, "id").to_owned();
        let url = if !radio.is_empty() {
            if !radio.starts_with("https://") && !radio.starts_with("http://") {
                self.message = "Нужен HTTP(S) поток".into();
                return;
            }
            radio.to_owned()
        } else {
            let quality = if retry {
                "mp3&maxBitRate=320"
            } else {
                QUALITY
                    [(self.prefs["quality"].as_u64().unwrap_or(0) as usize).min(QUALITY.len() - 1)]
                .1
            };
            api.url(&format!("stream?id={}&format={quality}", encode(&id)))
        };
        // Radio URLs must never inherit the Groovefold cookie.
        if p.radio == radio.is_empty() {
            match Audio::new(if radio.is_empty() { &api.cookie } else { "" }) {
                Ok(audio) => p.audio = audio,
                Err(e) => {
                    self.message = e;
                    return;
                }
            }
            p.radio = !radio.is_empty();
            p.volume(p.volume);
            p.gain(field(&self.prefs, "gain"));
        }
        p.index = i;
        p.started = Instant::now();
        p.last = p.started;
        p.submitted = false;
        p.fallback = retry;
        p.active = true;
        p.position = 0.;
        p.duration = 0.;
        p.change();
        p.audio.cmd(&["loadfile", &url, "replace"]);
        p.pause(false);
        self.lyrics = lyrics::TrackLyrics::default();
        self.lyrics_for.clear();
        self.lyrics_loading = false;
        self.lyrics_offset = 0.0;
        self.lyrics_manual_at = None;
        self.last_lyric_line = None;
        if !p.radio {
            self.post("scrobble", json!({"id":id,"submission":false}), cx);
            if self.drawer == "lyrics" || self.fullscreen {
                self.load_lyrics(cx)
            }
        }
    }
    pub fn toggle(&mut self, cx: &mut Cx) {
        if let Some(p) = &mut self.music {
            if p.active {
                p.pause(!p.paused)
            } else {
                let i = p.index;
                self.play(i, cx)
            }
        }
    }
    pub fn step(&mut self, d: isize, cx: &mut Cx) {
        let Some(p) = &self.music else { return };
        let n = p.queue.len();
        if n == 0 {
            return;
        }
        let i = if p.shuffle && n > 1 {
            (p.index + 1 + random(n - 1)) % n
        } else {
            (p.index as isize + d).rem_euclid(n as isize) as usize
        };
        self.play(i, cx)
    }
    pub fn post(&self, path: &'static str, data: V, cx: &mut Cx) {
        let Some(api) = self.api.clone() else { return };
        let session = self.session;
        work(
            cx,
            move || api.request(path, Some(data)),
            move |s, r, _| {
                if s.session == session
                    && let Err(e) = r
                {
                    s.message = e
                }
            },
        )
    }
    pub fn load_lyrics(&mut self, cx: &mut Cx) {
        let Some(song) = self.music.as_ref().and_then(Music::current).cloned() else {
            self.lyrics = lyrics::TrackLyrics::default();
            self.lyrics_for.clear();
            self.lyrics_loading = false;
            return;
        };
        let id = field(&song, "id").to_owned();
        if id.is_empty() {
            return;
        }
        if self.lyrics_for == id && (!self.lyrics.is_empty() || self.lyrics_loading) {
            return;
        }
        if let Some(cached) = self.lyrics_cache.get(&id).cloned() {
            self.lyrics = cached;
            self.lyrics_for = id;
            self.lyrics_loading = false;
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let online = self.online_lyrics();
        let session = self.session;
        self.lyrics = lyrics::TrackLyrics::default();
        self.lyrics_for = id.clone();
        self.lyrics_loading = true;
        work(
            cx,
            move || lyrics::fetch_for_song(&api, &song, online),
            move |s, res, _| {
                if s.session != session {
                    return;
                }
                if !res.is_empty() {
                    if s.lyrics_cache.len() >= 64 {
                        s.lyrics_cache.clear();
                    }
                    s.lyrics_cache.insert(id.clone(), res.clone());
                }
                if s.music
                    .as_ref()
                    .and_then(Music::current)
                    .is_some_and(|cur| field(cur, "id") == id)
                {
                    s.lyrics = res;
                    s.lyrics_for = id;
                    s.lyrics_loading = false;
                    s.last_lyric_line = None;
                }
            },
        )
    }
    pub fn scroll_lyrics_to_active(&mut self) {
        let Some(m) = &self.music else { return };
        if !self.lyrics.synced || self.lyrics.is_empty() {
            return;
        }
        if self
            .lyrics_manual_at
            .is_some_and(|t| t.elapsed() < Duration::from_secs(4))
        {
            return;
        }
        let pos = (m.position + self.lyrics_offset).max(0.0);
        let Some(active) = self.lyrics.active_index(pos) else {
            return;
        };
        // Scroll child index offset: child 0 may be interlude spacer, we give the lines container its own scroll handle
        // where each line is a direct child at index `active`.
        let handle = &self.lyrics_scroll;
        let viewport = handle.bounds();
        if f32::from(viewport.size.height) <= 1.0 {
            return;
        }
        let Some(item) = handle.bounds_for_item(active) else {
            return;
        };
        let focal = viewport.top() + viewport.size.height * 0.36;
        let desired = f32::from(focal - item.top());
        let min_y = -f32::from(handle.max_offset().y).max(0.0);
        let target = desired.clamp(min_y, 0.0);
        let cur = f32::from(handle.offset().y);
        let next = if self.reduce_motion() || (target - cur).abs() < 0.75 {
            target
        } else {
            cur + (target - cur) * 0.22
        };
        if (next - cur).abs() > 0.2 || self.last_lyric_line != Some(active) {
            handle.set_offset(point(px(0.), px(next)));
            self.last_lyric_line = Some(active);
        }
    }
    pub fn tick_fast(&mut self, cx: &mut Cx) {
        let Some(p) = &mut self.music else { return };
        if !p.active || p.paused {
            return;
        }
        p.position = p.audio.number("time-pos");
        p.duration = p.audio.number("duration");
        self.scroll_lyrics_to_active();
        cx.notify();
    }
    pub fn tick(&mut self, cx: &mut Cx) {
        #[cfg(target_os = "linux")]
        bus::poll(self, cx);
        let Some(p) = &mut self.music else { return };
        if (self.route == "home" || self.route == "getNowPlaying" || !self.follow.is_empty())
            && p.live_at.elapsed().as_secs() >= 12
        {
            p.live_at = Instant::now();
            self.live(cx);
            return;
        }
        if p.sync_at.is_some_and(|t| t.elapsed().as_millis() > 1500) {
            p.sync_at = None;
            if self.prefs["sync"] == true && !p.queue.is_empty() && !p.radio {
                let ids = p.queue.iter().map(|v| v["id"].clone()).collect::<Vec<_>>();
                let current_idx = p.index;
                let current_id = p
                    .current()
                    .map(|v| field(v, "id").to_owned())
                    .unwrap_or_default();
                let pos_ms = (p.position * 1000.) as u64;
                let api = self.api.clone().unwrap();
                work(
                    cx,
                    move || {
                        if api.has_native() {
                            api.native(
                                "PUT",
                                "queue",
                                Some(
                                    json!({"ids": ids, "current": current_idx, "position": pos_ms}),
                                ),
                            )
                        } else {
                            api.request(
                                "savePlayQueue",
                                Some(json!({"id": ids, "current": current_id, "position": pos_ms})),
                            )
                        }
                    },
                    |s, r, _| {
                        if let Err(e) = r {
                            s.message = e
                        }
                    },
                )
            }
        }
        if !p.active {
            return;
        }
        if let Some(ok) = p.audio.ended() {
            let i = p.index;
            if !ok {
                if !p.fallback && !p.radio && self.prefs["quality"].as_u64().unwrap_or(0) == 0 {
                    self.start(i, true, cx)
                } else {
                    p.stop();
                    self.message = "Не удалось воспроизвести поток".into()
                }
            } else if p.repeat == 2 {
                self.play(i, cx)
            } else if p.repeat == 1 || i + 1 < p.queue.len() || p.shuffle {
                self.step(1, cx)
            } else {
                p.stop()
            }
            cx.notify();
            return;
        }
        if p.paused {
            return;
        }
        p.position = p.audio.number("time-pos");
        p.duration = p.audio.number("duration");
        let scrobble_id = if !p.radio && p.position > 0. {
            let submit =
                !p.submitted && p.duration > 0. && p.position >= (p.duration / 2.).min(240.);
            if submit || p.last.elapsed().as_secs() > 40 {
                p.submitted |= submit;
                p.last = Instant::now();
                Some((p.queue[p.index]["id"].clone(), submit))
            } else {
                None
            }
        } else {
            None
        };
        if self.drawer == "lyrics" || self.fullscreen {
            self.scroll_lyrics_to_active();
        }
        cx.notify();
        if let Some((id, submit)) = scrobble_id {
            self.post("scrobble", json!({"id":id,"submission":submit}), cx)
        }
    }
}
pub fn random(n: usize) -> usize {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as usize
        % n.max(1)
}
