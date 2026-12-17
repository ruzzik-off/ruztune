//! Multi-source synchronized lyrics engine (Yandex Music LRC + LRCLIB + VK fallback).
use super::*;
use std::collections::HashMap;

const LRCLIB_UA: &str = "RuzTune/0.2.2 (https://github.com/ruzzik-off/ruztune)";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct LyricsReq {
    pub track_id: String,
    pub source: String,
    pub native_id: String,
    pub artist: String,
    pub title: String,
    pub album: String,
    pub duration: u64,
    pub vk_owner_id: Option<i64>,
    pub vk_audio_id: Option<i64>,
    pub lyrics_id: Option<i64>,
}

static LYRICS_CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, (Instant, Value)>>> =
    std::sync::OnceLock::new();

fn lyrics_cache() -> &'static std::sync::Mutex<HashMap<String, (Instant, Value)>> {
    LYRICS_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn parse_timestamp_token(tok: &str) -> Option<u64> {
    let clean = tok.trim();
    let (min_s, rest) = clean.split_once(':')?;
    let mins: u64 = min_s.trim().parse().ok()?;
    let (sec_s, frac_s) = if let Some((s, f)) = rest.split_once('.') {
        (s, Some(f))
    } else if let Some((s, f)) = rest.split_once(':') {
        (s, Some(f))
    } else {
        (rest, None)
    };
    let secs: u64 = sec_s.trim().parse().ok()?;
    let ms: u64 = match frac_s.map(str::trim) {
        None | Some("") => 0,
        Some(f) => {
            let digits: String = f.chars().take_while(|c| c.is_ascii_digit()).collect();
            match digits.len() {
                0 => 0,
                1 => digits.parse::<u64>().unwrap_or(0) * 100,
                2 => digits.parse::<u64>().unwrap_or(0) * 10,
                _ => digits[..3].parse::<u64>().unwrap_or(0),
            }
        }
    };
    Some(mins * 60_000 + secs * 1_000 + ms)
}

fn strip_inline_karaoke_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            let mut closed = false;
            while let Some(&next) = chars.peek() {
                chars.next();
                if next == '>' {
                    closed = true;
                    break;
                }
                tag.push(next);
            }
            if !closed || parse_timestamp_token(&tag).is_none() {
                out.push('<');
                out.push_str(&tag);
                if closed {
                    out.push('>');
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Parse standard & enhanced LRC text into sorted timed lyric lines.
pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut offset_ms: i64 = 0;
    let mut lines: Vec<LyricLine> = Vec::new();

    for raw_line in raw.lines() {
        let mut rest = raw_line.trim();
        if rest.is_empty() {
            continue;
        }
        let mut timestamps: Vec<u64> = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..end];
            if let Some(off_str) = tag.strip_prefix("offset:") {
                if let Ok(v) = off_str.trim().parse::<i64>() {
                    offset_ms = v;
                }
                rest = rest[end + 1..].trim_start();
                continue;
            }
            if let Some(ms) = parse_timestamp_token(tag) {
                timestamps.push(ms);
                rest = &rest[end + 1..];
            } else {
                // Metadata tag like [ar:...], [ti:...], [al:...], [by:...]
                rest = rest[end + 1..].trim_start();
            }
        }
        if timestamps.is_empty() {
            continue;
        }
        let cleaned = strip_inline_karaoke_tags(rest).trim().to_owned();
        if cleaned.is_empty() {
            continue;
        }
        for ts in timestamps {
            let shifted = (ts as i64 - offset_ms).max(0) as u64;
            lines.push(LyricLine {
                time_ms: shifted,
                text: cleaned.clone(),
            });
        }
    }

    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn clean_query_title(title: &str) -> String {
    let mut s = title.trim().to_owned();
    for marker in [
        "(feat.", "(ft.", "[feat.", "[ft.", "(Official", "[Official", "(Explicit", "[Explicit",
        "(Audio", "[Audio", "(Lyric", "[Lyric",
    ] {
        let low = s.to_lowercase();
        let mlow = marker.to_lowercase();
        if let Some(idx) = low.find(&mlow) {
            s.truncate(idx);
            s = s.trim().to_owned();
        }
    }
    s
}

async fn lrclib_get_json(client: &reqwest::Client, url: &str, query: &[(&str, String)]) -> Option<Value> {
    let mut cur = Url::parse_with_params(url, query).ok()?.to_string();
    for _ in 0..4 {
        let res = client
            .get(&cur)
            .header(header::USER_AGENT, LRCLIB_UA)
            .header(header::ACCEPT, "application/json")
            .send()
            .await
            .ok()?;
        if res.status().is_redirection() {
            if let Some(loc) = res.headers().get(header::LOCATION).and_then(|v| v.to_str().ok()) {
                cur = if loc.starts_with("http") {
                    loc.to_owned()
                } else {
                    Url::parse(&cur).ok()?.join(loc).ok()?.to_string()
                };
                continue;
            }
        }
        if !res.status().is_success() {
            return None;
        }
        return res.json::<Value>().await.ok();
    }
    None
}

async fn fetch_lrclib(a: &App, artist: &str, title: &str, duration: u64) -> Option<(bool, String)> {
    let primary_artist = crate::artist::split_artist_names(artist)
        .into_iter()
        .next()
        .unwrap_or_else(|| artist.trim().to_owned());
    let clean_title = clean_query_title(title);
    if clean_title.is_empty() {
        return None;
    }

    let mut plain_fallback: Option<String> = None;

    // 1. Direct lookup via /api/get
    let mut get_q = vec![
        ("artist_name", primary_artist.clone()),
        ("track_name", clean_title.clone()),
    ];
    if duration > 0 {
        get_q.push(("duration", duration.to_string()));
    }
    if let Some(v) = lrclib_get_json(&a.client, "https://lrclib.net/api/get", &get_q).await {
        if let Some(synced) = v["syncedLyrics"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            return Some((true, synced.to_owned()));
        }
        if let Some(plain) = v["plainLyrics"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            plain_fallback = Some(plain.to_owned());
        }
    }

    // 2. Fuzzy search via /api/search (picks best synced match across Russian & international tracks)
    let search_q = format!("{primary_artist} {clean_title}").trim().to_owned();
    if let Some(arr) = lrclib_get_json(
        &a.client,
        "https://lrclib.net/api/search",
        &[("q", search_q)],
    )
    .await
    .and_then(|v| v.as_array().cloned())
    {
        let mut best_synced: Option<(i32, String)> = None;
        let mut best_plain: Option<(i32, String)> = None;
        for item in arr.iter().take(15) {
            let ca = item["artistName"].as_str().unwrap_or("");
            let ct = item["trackName"].as_str().unwrap_or("");
            let cd = item["duration"].as_f64().unwrap_or(0.0).round() as u64;
            let sc = providers::score_track_match(artist, title, duration, ca, ct, cd)
                .max(providers::score_track_match(&primary_artist, &clean_title, duration, ca, ct, cd));
            if sc < 58 {
                continue;
            }
            if let Some(synced) = item["syncedLyrics"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if best_synced.as_ref().is_none_or(|(b, _)| sc > *b) {
                    best_synced = Some((sc, synced.to_owned()));
                }
            } else if let Some(plain) = item["plainLyrics"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if best_plain.as_ref().is_none_or(|(b, _)| sc > *b) {
                    best_plain = Some((sc, plain.to_owned()));
                }
            }
        }
        if let Some((_, lrc)) = best_synced {
            return Some((true, lrc));
        }
        if plain_fallback.is_none() {
            plain_fallback = best_plain.map(|(_, p)| p);
        }
    }

    plain_fallback.map(|p| (false, p))
}

fn plain_to_lines(plain: &str) -> Vec<LyricLine> {
    plain
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| LyricLine {
            time_ms: 0,
            text: l.to_owned(),
        })
        .collect()
}

pub async fn fetch(State(a): State<Shared>, Json(req): Json<LyricsReq>) -> Api {
    let artist = req.artist.trim();
    let title = req.title.trim();
    if title.is_empty() && artist.is_empty() {
        return Ok(Json(json!({
            "ok": true,
            "found": false,
            "synced": false,
            "lines": [],
            "plain": "",
            "message": "Нет данных о треке для поиска текста"
        })));
    }

    let cache_key = format!(
        "{}|{}|{}",
        providers::normalize_text(artist),
        providers::normalize_text(title),
        req.duration / 5
    );
    if let Ok(map) = lyrics_cache().lock() {
        if let Some((ts, cached)) = map.get(&cache_key) {
            if ts.elapsed() < Duration::from_secs(1800) {
                return Ok(Json(cached.clone()));
            }
        }
    }

    let ym_native = if req.source == "yandex" {
        req.native_id.trim()
    } else {
        ""
    };

    let ym_fut = async {
        tokio::time::timeout(
            Duration::from_secs(7),
            providers::yandex::fetch_lyrics_internal(&a, ym_native, artist, title, req.duration),
        )
        .await
        .ok()
        .flatten()
    };
    let lrc_fut = async {
        tokio::time::timeout(
            Duration::from_secs(7),
            fetch_lrclib(&a, artist, title, req.duration),
        )
        .await
        .ok()
        .flatten()
    };

    let (ym_res, lrc_res) = tokio::join!(ym_fut, lrc_fut);

    let mut chosen_synced: Option<(String, Vec<LyricLine>, String)> = None;
    let mut chosen_plain: Option<(String, String)> = None;

    for (src_name, res) in [("yandex", ym_res), ("lrclib", lrc_res)] {
        if let Some((is_lrc, raw_text)) = res {
            if is_lrc {
                let parsed = parse_lrc(&raw_text);
                if parsed.len() >= 2 && chosen_synced.is_none() {
                    let plain = parsed
                        .iter()
                        .map(|l| l.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    chosen_synced = Some((src_name.into(), parsed, plain));
                } else if chosen_plain.is_none() && !raw_text.trim().is_empty() {
                    chosen_plain = Some((src_name.into(), raw_text));
                }
            } else if chosen_plain.is_none() && !raw_text.trim().is_empty() {
                chosen_plain = Some((src_name.into(), raw_text));
            }
        }
    }

    // Fallback to VK audio.getLyrics if no synced or plain lyrics found yet
    if chosen_synced.is_none() && chosen_plain.is_none() {
        if let Ok(Some(vk_txt)) = tokio::time::timeout(
            Duration::from_secs(6),
            vk::fetch_lyrics_internal(
                &a,
                req.vk_owner_id,
                req.vk_audio_id,
                req.lyrics_id,
                artist,
                title,
            ),
        )
        .await
        {
            let parsed = parse_lrc(&vk_txt);
            if parsed.len() >= 2 {
                let plain = parsed
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                chosen_synced = Some(("vk".into(), parsed, plain));
            } else {
                chosen_plain = Some(("vk".into(), vk_txt));
            }
        }
    }

    let result = if let Some((src, lines, plain)) = chosen_synced {
        json!({
            "ok": true,
            "found": true,
            "synced": true,
            "source": src,
            "lines": lines,
            "plain": plain
        })
    } else if let Some((src, plain)) = chosen_plain {
        let lines = plain_to_lines(&plain);
        json!({
            "ok": true,
            "found": !lines.is_empty(),
            "synced": false,
            "source": src,
            "lines": lines,
            "plain": plain
        })
    } else {
        json!({
            "ok": true,
            "found": false,
            "synced": false,
            "source": "",
            "lines": [],
            "plain": "",
            "message": "Текст для этой песни не найден"
        })
    };

    // Only cache positive hits for 30 min (allow instant retry on transient misses)
    if result["found"].as_bool() == Some(true) {
        if let Ok(mut map) = lyrics_cache().lock() {
            if map.len() > 256 {
                map.retain(|_, (ts, _)| ts.elapsed() < Duration::from_secs(1800));
            }
            map.insert(cache_key, (Instant::now(), result.clone()));
        }
    }

    Ok(Json(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_multi_and_enhanced_lrc() {
        let raw = r#"
[ar:Юлия Савичева]
[ti:COME ALIVE]
[offset:0]
[00:35.20]I gave you time I can't rewind
[00:40.150]Left <00:40.50>behind
[00:43.00][01:43.00]What have you done to me
[00:48.5]No, I won't let you feed the pain
"#;
        let lines = parse_lrc(raw);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0].time_ms, 35_200);
        assert_eq!(lines[0].text, "I gave you time I can't rewind");
        assert_eq!(lines[1].time_ms, 40_150);
        assert_eq!(lines[1].text, "Left behind");
        assert_eq!(lines[2].time_ms, 43_000);
        assert_eq!(lines[3].time_ms, 48_500);
        assert_eq!(lines[4].time_ms, 103_000);
        assert_eq!(lines[4].text, "What have you done to me");
    }
}
