use crate::api::{Api, encode};
use crate::catalog::{field, name, songs};
use curl::easy::{Easy, List};
use serde_json::Value as V;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub start: f64,
    pub end: Option<f64>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub text: String,
    pub words: Vec<Word>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackLyrics {
    pub lines: Vec<Line>,
    pub synced: bool,
    pub enhanced: bool,
    pub source: String,
}

impl TrackLyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn active_index(&self, pos: f64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        self.lines
            .iter()
            .rposition(|l| l.start.is_some_and(|t| t <= pos + 0.05))
    }

    /// Returns normalized progress (0.0..=1.0) during an instrumental break
    /// before the first line or during a long pause between lines.
    pub fn interlude(&self, pos: f64) -> Option<f32> {
        if !self.synced || self.lines.is_empty() {
            return None;
        }
        let first = self.lines.first()?.start?;
        if pos + 0.05 < first {
            if first >= 2.2 {
                return Some((pos / first).clamp(0.0, 1.0) as f32);
            }
            return None;
        }
        let idx = self.active_index(pos)?;
        let cur = &self.lines[idx];
        let next = self.lines.get(idx + 1).and_then(|l| l.start)?;
        // Explicit empty line acts as instrumental break, or a gap after known line end.
        if cur.text.trim().is_empty() {
            let start = cur.start?;
            let span = (next - start).max(0.1);
            if span >= 2.0 {
                return Some(((pos - start) / span).clamp(0.0, 1.0) as f32);
            }
        } else if let Some(end) = cur.end
            && pos > end + 0.4
            && next - end >= 3.0
        {
            let span = (next - end).max(0.1);
            return Some(((pos - end) / span).clamp(0.0, 1.0) as f32);
        }
        None
    }

    pub fn line_end(&self, idx: usize) -> Option<f64> {
        self.lines
            .get(idx)
            .and_then(|l| l.end)
            .or_else(|| self.lines.get(idx + 1).and_then(|l| l.start))
    }
}

pub fn word_progress(word: &Word, next_start: Option<f64>, line_end: Option<f64>, pos: f64) -> f32 {
    if pos < word.start {
        return 0.0;
    }
    let end = word
        .end
        .or(next_start)
        .or(line_end)
        .unwrap_or(word.start + 0.45)
        .max(word.start + 0.08);
    if pos >= end {
        1.0
    } else {
        ((pos - word.start) / (end - word.start)).clamp(0.0, 1.0) as f32
    }
}

fn parse_ts(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    let (m_str, s_str) = raw.split_once(':')?;
    let mins: f64 = m_str.trim().parse().ok()?;
    let secs: f64 = s_str.trim().replace(':', ".").parse().ok()?;
    if mins < 0.0 || secs < 0.0 {
        return None;
    }
    Some(mins * 60.0 + secs)
}

/// Parses inline ELRC word timestamps like `<00:12.34>word <00:12.80>next`.
fn parse_elrc_words(body: &str, offset_s: f64) -> (String, Vec<Word>) {
    let mut words = Vec::new();
    let mut plain = String::new();
    let mut rest = body;
    let mut cur_ts: Option<f64> = None;

    while let Some(open) = rest.find('<') {
        let before = &rest[..open];
        if !before.is_empty() {
            plain.push_str(before);
            if let Some(t) = cur_ts {
                words.push(Word {
                    start: (t + offset_s).max(0.0),
                    end: None,
                    text: before.to_string(),
                });
            }
        }
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('>') {
            let tag = &after_open[..close];
            if let Some(ts) = parse_ts(tag) {
                cur_ts = Some(ts);
                rest = &after_open[close + 1..];
                continue;
            }
        }
        // Not a valid timestamp tag — treat '<' literally.
        plain.push('<');
        if let Some(last) = words.last_mut() {
            last.text.push('<');
        }
        rest = after_open;
    }
    if !rest.is_empty() {
        plain.push_str(rest);
        if let Some(t) = cur_ts {
            words.push(Word {
                start: (t + offset_s).max(0.0),
                end: None,
                text: rest.to_string(),
            });
        }
    }
    // Fill word end timestamps from subsequent word start (or trailing bare timestamp).
    let trailing_end = if cur_ts.is_some() && rest.is_empty() {
        cur_ts.map(|t| (t + offset_s).max(0.0))
    } else {
        None
    };
    for i in 0..words.len() {
        if i + 1 < words.len() {
            words[i].end = Some(words[i + 1].start);
        } else if let Some(end) = trailing_end {
            words[i].end = Some(end);
        }
    }
    // Drop pure whitespace empty trailing markers.
    words.retain(|w| !w.text.is_empty());
    (plain.trim().to_string(), words)
}

/// Parses LRC, Enhanced LRC (ELRC), or plain lyrics text.
pub fn parse_lrc(raw: &str, source: &str) -> TrackLyrics {
    let mut offset_s = 0.0f64;
    let mut timed: Vec<Line> = Vec::new();
    let mut untimed: Vec<Line> = Vec::new();
    let mut enhanced = false;

    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        // Check metadata tags like [offset:250] or [ar:...]
        if let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
            && let Some((k, v)) = inner.split_once(':')
        {
            let key = k.trim().to_ascii_lowercase();
            if key == "offset"
                && let Ok(ms) = v.trim().parse::<f64>()
            {
                offset_s = -ms / 1000.0;
                continue;
            }
            if matches!(
                key.as_str(),
                "ar" | "ti" | "al" | "au" | "by" | "length" | "re" | "ve" | "tool"
            ) {
                continue;
            }
        }

        // Extract one or more leading [mm:ss.xx] timestamps.
        let mut rest = line;
        let mut starts = Vec::new();
        while let Some(after_open) = rest.strip_prefix('[') {
            if let Some(close) = after_open.find(']') {
                let tag = &after_open[..close];
                if let Some(ts) = parse_ts(tag) {
                    starts.push(ts);
                    rest = &after_open[close + 1..];
                    continue;
                }
            }
            break;
        }

        if starts.is_empty() {
            untimed.push(Line {
                start: None,
                end: None,
                text: line.to_string(),
                words: vec![],
            });
            continue;
        }

        let (plain, words) = parse_elrc_words(rest, offset_s);
        let has_words = !words.is_empty();
        if has_words {
            enhanced = true;
        }
        let first_ts = starts[0];
        for ts in starts {
            let shifted = (ts + offset_s).max(0.0);
            let line_words = if has_words {
                let delta = ts - first_ts;
                words
                    .iter()
                    .map(|w| Word {
                        start: (w.start + delta).max(0.0),
                        end: w.end.map(|e| (e + delta).max(0.0)),
                        text: w.text.clone(),
                    })
                    .collect()
            } else {
                vec![]
            };
            let end = line_words.last().and_then(|w| w.end);
            timed.push(Line {
                start: Some(shifted),
                end,
                text: plain.clone(),
                words: line_words,
            });
        }
    }

    if !timed.is_empty() {
        timed.sort_by(|a, b| {
            a.start
                .unwrap_or(0.0)
                .partial_cmp(&b.start.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        // Trim leading empty entries and deduplicate consecutive empties.
        while timed.first().is_some_and(|l| l.text.trim().is_empty()) {
            timed.remove(0);
        }
        let mut clean: Vec<Line> = Vec::with_capacity(timed.len());
        for l in timed {
            if l.text.trim().is_empty() && clean.last().is_some_and(|p| p.text.trim().is_empty()) {
                continue;
            }
            clean.push(l);
        }
        TrackLyrics {
            lines: clean,
            synced: true,
            enhanced,
            source: source.to_string(),
        }
    } else {
        TrackLyrics {
            lines: untimed,
            synced: false,
            enhanced: false,
            source: source.to_string(),
        }
    }
}

/// Parses NetEase Cloud Music word-synced YRC format:
/// `[line_start_ms,line_dur_ms](word_start_ms,word_dur_ms,0)word...`
pub fn parse_yrc(raw: &str, source: &str) -> TrackLyrics {
    let mut lines = Vec::new();
    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if !line.starts_with('[') {
            continue;
        }
        let Some((header, mut rest)) = line[1..].split_once(']') else {
            continue;
        };
        let Some((s_ms, d_ms)) = header.split_once(',') else {
            continue;
        };
        let (Ok(start_ms), Ok(dur_ms)) = (s_ms.trim().parse::<f64>(), d_ms.trim().parse::<f64>())
        else {
            continue;
        };
        let mut words = Vec::new();
        let mut full = String::new();
        while let Some(open) = rest.find('(') {
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find(')') else {
                break;
            };
            let meta = &after_open[..close];
            let after_close = &after_open[close + 1..];
            let next_open = after_close.find('(').unwrap_or(after_close.len());
            let token = &after_close[..next_open];
            let parts: Vec<&str> = meta.split(',').collect();
            if parts.len() >= 2
                && let (Ok(ws), Ok(wd)) = (parts[0].parse::<f64>(), parts[1].parse::<f64>())
                && !token.is_empty()
            {
                full.push_str(token);
                words.push(Word {
                    start: ws / 1000.0,
                    end: Some((ws + wd) / 1000.0),
                    text: token.to_string(),
                });
            }
            rest = &after_close[next_open..];
        }
        let trimmed = full.trim().to_string();
        if !trimmed.is_empty() {
            lines.push(Line {
                start: Some(start_ms / 1000.0),
                end: Some((start_ms + dur_ms) / 1000.0),
                text: trimmed,
                words,
            });
        }
    }
    let enhanced = lines.iter().any(|l| !l.words.is_empty());
    TrackLyrics {
        synced: !lines.is_empty(),
        enhanced,
        lines,
        source: source.to_string(),
    }
}

fn parse_structured_subsonic(v: &V) -> Option<TrackLyrics> {
    let entries = v["lyricsList"]["structuredLyrics"].as_array()?;
    let mut best: Option<TrackLyrics> = None;

    for entry in entries {
        let synced = entry["synced"].as_bool().unwrap_or(false);
        let offset_s = entry["offset"].as_f64().unwrap_or(0.0) / 1000.0;
        let raw_lines = songs(&entry["line"]);
        if raw_lines.is_empty() {
            continue;
        }
        let mut parsed = Vec::with_capacity(raw_lines.len());
        let mut any_ts = false;
        let mut any_elrc = false;
        for item in &raw_lines {
            let start = item["start"]
                .as_f64()
                .map(|ms| (ms / 1000.0 + offset_s).max(0.0));
            if start.is_some() {
                any_ts = true;
            }
            let raw_val = field(item, "value");
            let (plain, words) = parse_elrc_words(raw_val, offset_s);
            if !words.is_empty() {
                any_elrc = true;
            }
            let end = words.last().and_then(|w| w.end);
            parsed.push(Line {
                start,
                end,
                text: if plain.is_empty() && words.is_empty() {
                    raw_val.trim().to_string()
                } else {
                    plain
                },
                words,
            });
        }
        let candidate = TrackLyrics {
            lines: parsed,
            synced: synced || any_ts,
            enhanced: any_elrc,
            source: if any_elrc {
                "Navidrome · ELRC".into()
            } else {
                "Navidrome".into()
            },
        };
        let better = match &best {
            None => true,
            Some(prev) => {
                (candidate.enhanced && !prev.enhanced)
                    || (candidate.synced && !prev.synced)
                    || (candidate.synced == prev.synced && candidate.lines.len() > prev.lines.len())
            }
        };
        if better {
            best = Some(candidate);
        }
    }
    best.filter(|l| !l.is_empty())
}

pub fn clean_title(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some(i) = s.find(open) {
            if let Some(j) = s[i..].find(close) {
                let inside = s[i + 1..i + j].to_ascii_lowercase();
                if inside.contains("remaster")
                    || inside.contains("feat")
                    || inside.contains("ft.")
                    || inside.contains("deluxe")
                    || inside.contains("explicit")
                    || inside.contains("bonus")
                    || inside.contains("edition")
                    || inside.contains("version")
                    || inside.contains("mono")
                    || inside.contains("stereo")
                {
                    s.replace_range(i..=i + j, "");
                    continue;
                }
            }
            break;
        }
    }
    if let Some(idx) = s.find(" - ") {
        let tail = s[idx + 3..].to_ascii_lowercase();
        if tail.contains("remaster") || tail.contains("radio edit") || tail.contains("single") {
            s.truncate(idx);
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn http_get_json(url: &str, extra_headers: &[&str]) -> Option<V> {
    let mut h = Easy::new();
    let mut bytes = Vec::new();
    h.url(url).ok()?;
    h.connect_timeout(Duration::from_secs(4)).ok()?;
    h.timeout(Duration::from_secs(6)).ok()?;
    h.follow_location(true).ok()?;
    let mut list = List::new();
    list.append(
        "User-Agent: GroovefoldDesktop/0.1.1 (https://github.com/p0lymatic/GroovefoldDesktop)",
    )
    .ok()?;
    list.append("Accept: application/json").ok()?;
    for hdr in extra_headers {
        let _ = list.append(hdr);
    }
    h.http_headers(list).ok()?;
    {
        let mut t = h.transfer();
        t.write_function(|data| {
            if bytes.len() + data.len() > 2 * 1024 * 1024 {
                return Ok(0);
            }
            bytes.extend_from_slice(data);
            Ok(data.len())
        })
        .ok()?;
        t.perform().ok()?;
    }
    if h.response_code().ok()? != 200 {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

fn from_lrclib_item(v: &V) -> Option<TrackLyrics> {
    if let Some(synced) = v["syncedLyrics"].as_str().filter(|s| !s.trim().is_empty()) {
        let mut parsed = parse_lrc(synced, "LRCLIB");
        if parsed.enhanced {
            parsed.source = "LRCLIB · ELRC".into();
        }
        if !parsed.is_empty() {
            return Some(parsed);
        }
    }
    if let Some(plain) = v["plainLyrics"].as_str().filter(|s| !s.trim().is_empty()) {
        let parsed = parse_lrc(plain, "LRCLIB");
        if !parsed.is_empty() {
            return Some(parsed);
        }
    }
    None
}

fn fetch_lrclib(title: &str, artist: &str, album: &str, duration: f64) -> Option<TrackLyrics> {
    if title.is_empty() || artist.is_empty() {
        return None;
    }
    // 1. Exact lookup
    let mut exact_url = format!(
        "https://lrclib.net/api/get?track_name={}&artist_name={}",
        encode(title),
        encode(artist)
    );
    if !album.is_empty() {
        exact_url.push_str(&format!("&album_name={}", encode(album)));
    }
    if duration > 1.0 {
        exact_url.push_str(&format!("&duration={}", duration.round() as u64));
    }
    if let Some(v) = http_get_json(&exact_url, &[])
        && let Some(res) = from_lrclib_item(&v)
        && res.synced
    {
        return Some(res);
    }

    // 2. Search fallback with cleaned title (handles Remastered / feat. suffixes)
    let cleaned = clean_title(title);
    let primary_artist = artist
        .split([',', '&', ';'])
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(artist);
    let search_url = format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        encode(&cleaned),
        encode(primary_artist)
    );
    let list = http_get_json(&search_url, &[])?;
    let items = list.as_array()?;
    let mut best: Option<(i64, TrackLyrics)> = None;
    for item in items {
        let Some(parsed) = from_lrclib_item(item) else {
            continue;
        };
        let dur_diff = item["duration"]
            .as_f64()
            .filter(|_| duration > 1.0)
            .map(|d| (d - duration).abs())
            .unwrap_or(0.0);
        if duration > 1.0 && dur_diff > 12.0 {
            continue;
        }
        let mut score = 0i64;
        if parsed.enhanced {
            score += 200;
        }
        if parsed.synced {
            score += 100;
        }
        score -= (dur_diff * 4.0) as i64;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, parsed));
        }
    }
    best.map(|(_, l)| l)
}

fn fetch_netease(title: &str, artist: &str, duration: f64) -> Option<TrackLyrics> {
    let cleaned = clean_title(title);
    let q = format!("{artist} {cleaned}");
    let search_url = format!(
        "https://music.163.com/api/search/get?s={}&type=1&limit=5",
        encode(&q)
    );
    let res = http_get_json(&search_url, &["Referer: https://music.163.com/"])?;
    let list = res["result"]["songs"].as_array()?;
    let target_ms = duration * 1000.0;
    let song_id = list
        .iter()
        .min_by_key(|s| {
            let d = s["duration"].as_f64().unwrap_or(target_ms);
            if duration > 1.0 {
                (d - target_ms).abs() as u64
            } else {
                0
            }
        })
        .and_then(|s| s["id"].as_u64())?;

    let lyric_url = format!("https://music.163.com/api/song/lyric?id={song_id}&lv=1&yv=1&tv=-1");
    let lyr = http_get_json(&lyric_url, &["Referer: https://music.163.com/"])?;
    if let Some(yrc) = lyr["yrc"]["lyric"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
    {
        let parsed = parse_yrc(yrc, "NetEase · ELRC");
        if !parsed.is_empty() {
            return Some(parsed);
        }
    }
    if let Some(lrc) = lyr["lrc"]["lyric"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
    {
        let parsed = parse_lrc(lrc, "NetEase");
        if !parsed.is_empty() {
            return Some(parsed);
        }
    }
    None
}

fn fetch_lyrics_ovh(title: &str, artist: &str) -> Option<TrackLyrics> {
    let cleaned = clean_title(title);
    let primary_artist = artist
        .split([',', '&', ';'])
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(artist);
    let url = format!(
        "https://api.lyrics.ovh/v1/{}/{}",
        encode(primary_artist),
        encode(&cleaned)
    );
    let v = http_get_json(&url, &[])?;
    let raw = v["lyrics"].as_str().filter(|s| !s.trim().is_empty())?;
    let parsed = parse_lrc(raw, "lyrics.ovh");
    (!parsed.is_empty()).then_some(parsed)
}

/// Fetches lyrics with cascading priority:
/// 1. Navidrome / Groovefold `getLyricsBySongId` (ELRC / synced / plain)
/// 2. Embedded song `lyrics` tag
/// 3. Online streaming/lyric fallbacks when enabled: LRCLIB (ELRC/LRC/plain) -> NetEase (YRC/LRC) -> lyrics.ovh
pub fn fetch_for_song(api: &Api, song: &V, online_fallback: bool) -> TrackLyrics {
    let id = field(song, "id");
    let title = name(song);
    let artist = field(song, "artist");
    let album = field(song, "album");
    let duration = song["duration"].as_f64().unwrap_or(0.0);

    let mut plain_candidate: Option<TrackLyrics> = None;

    // 1. Server Subsonic structuredLyrics
    if !id.is_empty()
        && let Ok(v) = api.request(&format!("getLyricsBySongId?id={}", encode(id)), None)
        && let Some(parsed) = parse_structured_subsonic(&v)
    {
        if parsed.enhanced || (parsed.synced && !online_fallback) {
            return parsed;
        }
        if parsed.synced {
            // Keep synced Navidrome lyrics immediately unless we only had unsynced.
            return parsed;
        }
        plain_candidate = Some(parsed);
    }

    // 2. Embedded lyrics field in track JSON
    let embedded = field(song, "lyrics");
    if !embedded.trim().is_empty() {
        let parsed = parse_lrc(embedded, "Встроенный");
        if parsed.synced {
            return parsed;
        }
        if plain_candidate.is_none() && !parsed.is_empty() {
            plain_candidate = Some(parsed);
        }
    }

    // 3. Online fallbacks (LRCLIB -> NetEase -> lyrics.ovh)
    if online_fallback && !title.is_empty() && title != "—" && !artist.is_empty() {
        if let Some(lrc) = fetch_lrclib(title, artist, album, duration) {
            if lrc.synced {
                return lrc;
            }
            if plain_candidate.is_none() {
                plain_candidate = Some(lrc);
            }
        }
        if let Some(ne) = fetch_netease(title, artist, duration) {
            if ne.synced {
                return ne;
            }
            if plain_candidate.is_none() {
                plain_candidate = Some(ne);
            }
        }
        if plain_candidate.is_none()
            && let Some(ovh) = fetch_lyrics_ovh(title, artist)
        {
            plain_candidate = Some(ovh);
        }
    }

    plain_candidate.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_elrc_word_timestamps() {
        let raw = "[00:10.00]<00:10.00>I'm <00:10.40>living <00:10.90>in <00:11.20>21st <00:11.80>\n[00:13.00]Plain synced line";
        let res = parse_lrc(raw, "LRCLIB");
        assert!(res.synced);
        assert!(res.enhanced);
        assert_eq!(res.lines.len(), 2);
        assert_eq!(res.lines[0].text, "I'm living in 21st");
        assert_eq!(res.lines[0].words.len(), 4);
        assert_eq!(res.lines[0].words[0].text, "I'm ");
        assert!((res.lines[0].words[0].start - 10.0).abs() < 1e-4);
        assert!((res.lines[0].words[0].end.unwrap() - 10.4).abs() < 1e-4);
        assert_eq!(res.lines[0].words[3].end, Some(11.8));
        assert!(word_progress(&res.lines[0].words[0], Some(10.4), None, 10.2) > 0.45);
        assert_eq!(res.active_index(10.5), Some(0));
        assert_eq!(res.active_index(13.1), Some(1));
    }

    #[test]
    fn parses_yrc_word_synced_lyrics() {
        let raw = "[12000,2500](12000,500,0)Let (12500,400,0)it (12900,800,0)go";
        let res = parse_yrc(raw, "NetEase · ELRC");
        assert!(res.synced);
        assert!(res.enhanced);
        assert_eq!(res.lines.len(), 1);
        assert_eq!(res.lines[0].text, "Let it go");
        assert_eq!(res.lines[0].words.len(), 3);
        assert!((res.lines[0].words[2].start - 12.9).abs() < 1e-4);
        assert!((res.lines[0].words[2].end.unwrap() - 13.7).abs() < 1e-4);
    }

    #[test]
    fn detects_interlude_and_cleans_titles() {
        let raw = "[00:08.00]First line\n[00:12.00]Second line";
        let res = parse_lrc(raw, "Test");
        let p = res.interlude(4.0).unwrap();
        assert!((p - 0.5).abs() < 1e-3);
        assert!(res.interlude(9.0).is_none());
        assert_eq!(clean_title("POWER (2010 Remastered) [Explicit]"), "POWER");
        assert_eq!(clean_title("Dreams - 2004 Remaster"), "Dreams");
    }
}
