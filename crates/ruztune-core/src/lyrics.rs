//! Multi-source synchronized lyrics engine (Yandex LRC + Spotify spclient + LRCLIB + NetEase LRC + Genius + VK).
use super::*;
use std::collections::{HashMap, HashSet};

const LRCLIB_UA: &str = "RuzTune/0.2.5 (https://github.com/ruzzik-off/ruztune)";
const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";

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

fn is_credit_only_line(text: &str) -> bool {
    let t = text.trim();
    for prefix in [
        "作词", "作曲", "编曲", "制作人", "混音", "母带", "录音", "和声", "出品",
        "Lyricist", "Composer", "Arranger", "Producer",
    ] {
        if t.starts_with(prefix) && (t.contains(':') || t.contains('：')) {
            return true;
        }
    }
    false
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
                rest = rest[end + 1..].trim_start();
            }
        }
        if timestamps.is_empty() {
            continue;
        }
        let cleaned = strip_inline_karaoke_tags(rest).trim().to_owned();
        if cleaned.is_empty() || is_credit_only_line(&cleaned) {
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

pub fn clean_query_title(title: &str) -> String {
    let mut s = title.trim().to_owned();
    // Strip trailing parenthetical/bracket noise tags common on VK & SoundCloud
    let mut changed = true;
    while changed {
        changed = false;
        let low = s.to_lowercase();
        for (open, close) in [('(', ')'), ('[', ']')] {
            if let (Some(oi), Some(ci)) = (s.rfind(open), s.rfind(close)) {
                if oi < ci && ci + 1 == s.len() {
                    let inner = &low[oi + 1..ci];
                    let is_noise = [
                        "feat", "ft.", "official", "explicit", "clean", "audio", "video",
                        "lyric", "prod", "slowed", "reverb", "sped up", "speed up", "nightcore",
                        "remix", "edit", "version", "live", "bonus", "remaster", "bass",
                    ]
                    .iter()
                    .any(|kw| inner.contains(kw));
                    if is_noise {
                        s.truncate(oi);
                        s = s.trim().to_owned();
                        changed = true;
                        break;
                    }
                }
            }
        }
    }
    for marker in [
        " feat.", " ft.", " (feat.", " (ft.", " [feat.", " [ft.", " prod.", " prod by",
    ] {
        let low = s.to_lowercase();
        if let Some(idx) = low.find(marker) {
            s.truncate(idx);
            s = s.trim().to_owned();
        }
    }
    s
}

/// Extract prioritized (artist, title) search pairs — handles SoundCloud "Artist - Title" & multi-artist credits!
pub fn extract_search_pairs(artist: &str, title: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut seen = HashSet::new();
    let mut push_pair = |a: &str, t: &str| {
        let ca = a.trim().to_owned();
        let ct = clean_query_title(t);
        if ct.is_empty() {
            return;
        }
        let key = format!("{}|{}", ca.to_lowercase(), ct.to_lowercase());
        if seen.insert(key) {
            pairs.push((ca, ct));
        }
    };

    let primary_artist = crate::artist::split_artist_names(artist)
        .into_iter()
        .next()
        .unwrap_or_else(|| artist.trim().to_owned());

    // 1. If SoundCloud/VK/local put "Artist - Track" inside `title`, extract that pair first!
    for sep in [" - ", " — ", " – "] {
        if let Some((left, right)) = title.split_once(sep) {
            let l = left.trim();
            let r = right.trim();
            if !l.is_empty() && !r.is_empty() {
                let l_primary = crate::artist::split_artist_names(l)
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| l.to_owned());
                push_pair(&l_primary, r);
            }
        }
    }

    // 2. Primary artist + cleaned title
    push_pair(&primary_artist, title);

    // 3. Full artist string + cleaned title (when different)
    if !artist.trim().eq_ignore_ascii_case(&primary_artist) {
        push_pair(artist, title);
    }

    pairs
}

/// Forgiving lyrics matcher: matches strong title + artist even when track has soundtrack subtitle or slowed/reverb edit!
fn score_lyrics_match(
    artist_a: &str,
    title_a: &str,
    dur_a: u64,
    artist_b: &str,
    title_b: &str,
    dur_b: u64,
) -> i32 {
    let base = providers::score_track_match(artist_a, title_a, dur_a, artist_b, title_b, dur_b);
    let no_dur = providers::score_track_match(artist_a, title_a, 0, artist_b, title_b, 0);
    let clean_tb = clean_query_title(title_b);
    let clean_score = if clean_tb != title_b {
        providers::score_track_match(artist_a, title_a, dur_a, artist_b, &clean_tb, dur_b)
            .max(providers::score_track_match(artist_a, title_a, 0, artist_b, &clean_tb, 0) - 6)
    } else {
        0
    };
    base.max(no_dur - 8).max(clean_score)
}

async fn http_get_follow(
    client: &reqwest::Client,
    url: &str,
    query: &[(&str, String)],
    ua: &str,
    referer: Option<&str>,
) -> Option<String> {
    let mut cur = if query.is_empty() {
        url.to_owned()
    } else {
        Url::parse_with_params(url, query).ok()?.to_string()
    };
    for _ in 0..4 {
        let mut req = client
            .get(&cur)
            .header(header::USER_AGENT, ua)
            .header(header::ACCEPT, "application/json, text/html;q=0.9, */*;q=0.8");
        if let Some(r) = referer {
            req = req.header(header::REFERER, r);
        }
        let res = req.send().await.ok()?;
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
        return res.text().await.ok();
    }
    None
}

async fn http_get_json(
    client: &reqwest::Client,
    url: &str,
    query: &[(&str, String)],
    ua: &str,
    referer: Option<&str>,
) -> Option<Value> {
    let txt = http_get_follow(client, url, query, ua, referer).await?;
    serde_json::from_str(&txt).ok()
}

async fn fetch_lrclib(a: &App, pairs: &[(String, String)], duration: u64) -> Option<(bool, String)> {
    let mut plain_fallback: Option<String> = None;

    // Run direct /api/get AND primary /api/search IN PARALLEL so synced LRC returns in 1 roundtrip!
    let (art0, tit0) = pairs
        .first()
        .cloned()
        .unwrap_or_else(|| (String::new(), String::new()));
    let q_primary = format!("{art0} {tit0}").trim().to_owned();

    let get_fut = async {
        if art0.is_empty() || tit0.is_empty() {
            return None;
        }
        let get_q = vec![("artist_name", art0.clone()), ("track_name", tit0.clone())];
        http_get_json(&a.client, "https://lrclib.net/api/get", &get_q, LRCLIB_UA, None).await
    };
    let search_fut = async {
        if q_primary.is_empty() {
            return None;
        }
        http_get_json(
            &a.client,
            "https://lrclib.net/api/search",
            &[("q", q_primary.clone())],
            LRCLIB_UA,
            None,
        )
        .await
        .and_then(|v| v.as_array().cloned())
    };

    let (direct_res, primary_arr) = tokio::join!(get_fut, search_fut);

    if let Some(v) = direct_res {
        if let Some(synced) = v["syncedLyrics"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if parse_lrc(synced).len() >= 3 {
                return Some((true, synced.to_owned()));
            }
        }
        if let Some(plain) = v["plainLyrics"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            plain_fallback = Some(plain.to_owned());
        }
    }

    let pick_from_arr = |arr: &[Value], plain_fb: &mut Option<String>| -> Option<String> {
        let mut best_synced: Option<(i32, String)> = None;
        let mut best_plain: Option<(i32, String)> = None;
        for item in arr.iter().take(20) {
            let ca = item["artistName"].as_str().unwrap_or("");
            let ct = item["trackName"].as_str().unwrap_or("");
            let cd = item["duration"].as_f64().unwrap_or(0.0).round() as u64;
            let sc = pairs
                .iter()
                .map(|(pa, pt)| score_lyrics_match(pa, pt, duration, ca, ct, cd))
                .max()
                .unwrap_or(0);
            if sc < 52 {
                continue;
            }
            if let Some(synced) = item["syncedLyrics"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if parse_lrc(synced).len() >= 3
                    && best_synced.as_ref().is_none_or(|(b, _)| sc > *b)
                {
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
        if plain_fb.is_none() {
            *plain_fb = best_plain.map(|(_, p)| p);
        }
        best_synced.map(|(_, lrc)| lrc)
    };

    if let Some(arr) = primary_arr {
        if let Some(lrc) = pick_from_arr(&arr, &mut plain_fallback) {
            return Some((true, lrc));
        }
    }

    // Secondary fuzzy queries (alt pairs + title-only) only if primary search didn't yield synced LRC
    let mut extra_queries: Vec<String> = Vec::new();
    for (art, tit) in pairs.iter().skip(1).take(2) {
        let q = format!("{art} {tit}").trim().to_owned();
        if !q.is_empty() && q != q_primary && !extra_queries.contains(&q) {
            extra_queries.push(q);
        }
    }
    let tq = tit0.trim().to_owned();
    if tq.len() >= 3 && tq != q_primary && !extra_queries.contains(&tq) {
        extra_queries.push(tq);
    }
    for search_q in extra_queries {
        let Some(arr) = http_get_json(
            &a.client,
            "https://lrclib.net/api/search",
            &[("q", search_q)],
            LRCLIB_UA,
            None,
        )
        .await
        .and_then(|v| v.as_array().cloned()) else {
            continue;
        };
        if let Some(lrc) = pick_from_arr(&arr, &mut plain_fallback) {
            return Some((true, lrc));
        }
    }

    plain_fallback.map(|p| (false, p))
}

async fn fetch_netease(a: &App, pairs: &[(String, String)], duration: u64) -> Option<(bool, String)> {
    let (art, tit) = pairs.first()?;
    let q = format!("{art} {tit}").trim().to_owned();
    if q.is_empty() {
        return None;
    }
    let search_v = http_get_json(
        &a.client,
        "https://music.163.com/api/search/get",
        &[("type", "1".into()), ("limit", "6".into()), ("s", q)],
        WEB_UA,
        Some("https://music.163.com"),
    )
    .await?;
    let songs = search_v["result"]["songs"].as_array()?;
    let mut best_id: Option<(i32, i64)> = None;
    for s in songs.iter().take(6) {
        let Some(sid) = s["id"].as_i64() else {
            continue;
        };
        let cname = s["name"].as_str().unwrap_or("");
        let cart = s["artists"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let cdur = s["duration"].as_u64().unwrap_or(0) / 1000;
        let sc = pairs
            .iter()
            .map(|(pa, pt)| score_lyrics_match(pa, pt, duration, &cart, cname, cdur))
            .max()
            .unwrap_or(0);
        if sc >= 62 && best_id.as_ref().is_none_or(|(b, _)| sc > *b) {
            best_id = Some((sc, sid));
        }
    }
    let (_, song_id) = best_id?;
    let lv = http_get_json(
        &a.client,
        "https://music.163.com/api/song/lyric",
        &[
            ("os", "pc".into()),
            ("id", song_id.to_string()),
            ("lv", "-1".into()),
        ],
        WEB_UA,
        Some("https://music.163.com"),
    )
    .await?;
    let raw_lrc = lv["lrc"]["lyric"].as_str()?.trim();
    if raw_lrc.is_empty() {
        return None;
    }
    let parsed = parse_lrc(raw_lrc);
    if parsed.len() >= 4 {
        Some((true, raw_lrc.to_owned()))
    } else {
        None
    }
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

/// Extract clean plain lyrics text from Genius song HTML `<div data-lyrics-container="true">...</div>`.
pub fn extract_genius_lyrics_html(html: &str) -> Option<String> {
    let mut collected = String::new();
    let mut rest = html;
    while let Some(pos) = rest.find("data-lyrics-container=\"true\"") {
        let after_attr = &rest[pos..];
        let Some(open_end) = after_attr.find('>') else {
            break;
        };
        let mut cursor = &after_attr[open_end + 1..];
        // Walk balanced <div>...</div> depth to capture full lyrics container
        let mut depth = 1i32;
        let mut end_idx = cursor.len();
        let mut scan = 0usize;
        let bytes = cursor.as_bytes();
        while scan < bytes.len() && depth > 0 {
            if bytes[scan] == b'<' {
                let tail = &cursor[scan..];
                if tail.starts_with("<div") {
                    depth += 1;
                    scan += 4;
                    continue;
                } else if tail.starts_with("</div") {
                    depth -= 1;
                    if depth == 0 {
                        end_idx = scan;
                        break;
                    }
                    scan += 5;
                    continue;
                }
            }
            scan += 1;
        }
        let block = &cursor[..end_idx];
        // Skip Genius embedded contributor header blocks inside container
        let mut cleaned_block = block.to_owned();
        while let Some(ex) = cleaned_block.find("data-exclude-from-selection=\"true\"") {
            if let Some(div_start) = cleaned_block[..ex].rfind("<div") {
                let after = &cleaned_block[ex..];
                if let Some(rel_close) = after.find("</div>") {
                    let cut_end = ex + rel_close + 6;
                    cleaned_block.replace_range(div_start..cut_end, "");
                    continue;
                }
            }
            break;
        }
        // Convert <br> tags to newlines and strip remaining HTML tags
        let with_nl = cleaned_block
            .replace("<br/>", "\n")
            .replace("<br />", "\n")
            .replace("<br>", "\n")
            .replace("</p>", "\n");
        let mut plain_chunk = String::with_capacity(with_nl.len());
        let mut in_tag = false;
        for ch in with_nl.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => plain_chunk.push(ch),
                _ => {}
            }
        }
        let decoded = decode_html_entities(&plain_chunk);
        if !decoded.trim().is_empty() {
            if !collected.is_empty() {
                collected.push('\n');
            }
            collected.push_str(decoded.trim());
        }
        cursor = &cursor[end_idx..];
        rest = cursor;
    }
    let lines: Vec<&str> = collected
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() >= 3 {
        Some(lines.join("\n"))
    } else {
        None
    }
}

async fn fetch_genius(a: &App, pairs: &[(String, String)]) -> Option<String> {
    let (art, tit) = pairs.first()?;
    let q = format!("{art} {tit}").trim().to_owned();
    if q.is_empty() {
        return None;
    }
    let sv = http_get_json(
        &a.client,
        "https://genius.com/api/search/multi",
        &[("q", q)],
        WEB_UA,
        Some("https://genius.com/"),
    )
    .await?;
    let sections = sv["response"]["sections"].as_array()?;
    let mut best_url: Option<(i32, String)> = None;
    for sec in sections {
        let stype = sec["type"].as_str().unwrap_or("");
        if stype != "song" && stype != "top_hit" {
            continue;
        }
        let Some(hits) = sec["hits"].as_array() else {
            continue;
        };
        for hit in hits.iter().take(6) {
            if hit["type"].as_str() != Some("song") {
                continue;
            }
            let r = &hit["result"];
            let ctitle = r["title"].as_str().unwrap_or("");
            let cartist = r["artist_names"]
                .as_str()
                .or_else(|| r["primary_artist"]["name"].as_str())
                .unwrap_or("");
            let Some(url) = r["url"].as_str().filter(|u| u.starts_with("https://genius.com/")) else {
                continue;
            };
            let sc = pairs
                .iter()
                .map(|(pa, pt)| score_lyrics_match(pa, pt, 0, cartist, ctitle, 0))
                .max()
                .unwrap_or(0);
            if sc >= 60 && best_url.as_ref().is_none_or(|(b, _)| sc > *b) {
                best_url = Some((sc, url.to_owned()));
            }
        }
    }
    let (_, song_url) = best_url?;
    let html = http_get_follow(&a.client, &song_url, &[], WEB_UA, Some("https://genius.com/")).await?;
    extract_genius_lyrics_html(&html)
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

    let pairs = extract_search_pairs(artist, title);
    let (lead_artist, lead_title) = pairs
        .first()
        .cloned()
        .unwrap_or_else(|| (artist.to_owned(), title.to_owned()));

    let cache_key = format!(
        "{}|{}|{}",
        providers::normalize_text(&lead_artist),
        providers::normalize_text(&lead_title),
        req.duration / 8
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
    let sp_native = if req.source == "spotify" {
        req.native_id.trim()
    } else {
        ""
    };
    let la_ref = lead_artist.as_str();
    let lt_ref = lead_title.as_str();
    let pairs_ref = pairs.as_slice();

    // Stage 1: Fetch synced LRC in parallel from Yandex, Spotify (spclient), LRCLIB, and NetEase!
    let ym_fut = async {
        tokio::time::timeout(
            Duration::from_secs(8),
            providers::yandex::fetch_lyrics_internal(&a, ym_native, la_ref, lt_ref, req.duration),
        )
        .await
        .ok()
        .flatten()
    };
    let sp_fut = async {
        tokio::time::timeout(
            Duration::from_secs(8),
            providers::spotify::fetch_lyrics_internal(&a, sp_native, la_ref, lt_ref, req.duration),
        )
        .await
        .ok()
        .flatten()
    };
    let lrc_fut = async {
        tokio::time::timeout(
            Duration::from_secs(12),
            fetch_lrclib(&a, pairs_ref, req.duration),
        )
        .await
        .ok()
        .flatten()
    };
    let ne_fut = async {
        tokio::time::timeout(
            Duration::from_secs(12),
            fetch_netease(&a, pairs_ref, req.duration),
        )
        .await
        .ok()
        .flatten()
    };

    let (ym_res, sp_res, lrc_res, ne_res) = tokio::join!(ym_fut, sp_fut, lrc_fut, ne_fut);

    let mut chosen_synced: Option<(String, Vec<LyricLine>, String)> = None;
    let mut chosen_plain: Option<(String, String)> = None;

    // 1. Check Yandex LRC
    if let Some((is_lrc, raw_text)) = ym_res {
        if is_lrc {
            let parsed = parse_lrc(&raw_text);
            if parsed.len() >= 3 {
                let plain = parsed.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                chosen_synced = Some(("yandex".into(), parsed, plain));
            } else if !raw_text.trim().is_empty() {
                chosen_plain = Some(("yandex".into(), raw_text));
            }
        } else if !raw_text.trim().is_empty() {
            chosen_plain = Some(("yandex".into(), raw_text));
        }
    }

    // 2. Check Spotify native synced lyrics (Musixmatch via spclient)
    if let Some((is_synced, lines)) = sp_res {
        let plain = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        if is_synced && lines.len() >= 3 && chosen_synced.is_none() {
            chosen_synced = Some(("spotify".into(), lines, plain));
        } else if !plain.is_empty() && chosen_plain.is_none() {
            chosen_plain = Some(("spotify".into(), plain));
        }
    }

    // 3. Check LRCLIB & NetEase synced LRC
    for (src_name, res) in [("lrclib", lrc_res), ("netease", ne_res)] {
        if let Some((is_lrc, raw_text)) = res {
            if is_lrc {
                let parsed = parse_lrc(&raw_text);
                if parsed.len() >= 3 && chosen_synced.is_none() {
                    let plain = parsed.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                    chosen_synced = Some((src_name.into(), parsed, plain));
                } else if chosen_plain.is_none() && !raw_text.trim().is_empty() && src_name == "lrclib" {
                    chosen_plain = Some((src_name.into(), raw_text));
                }
            } else if chosen_plain.is_none() && !raw_text.trim().is_empty() {
                chosen_plain = Some((src_name.into(), raw_text));
            }
        }
    }

    // Stage 2: If no synced lyrics yet, query VK (which may have timed LRC) + Genius in parallel!
    if chosen_synced.is_none() {
        let need_plain = chosen_plain.is_none();
        let genius_fut = async {
            if need_plain {
                tokio::time::timeout(Duration::from_secs(9), fetch_genius(&a, pairs_ref))
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            }
        };
        let vk_fut = async {
            tokio::time::timeout(
                Duration::from_secs(6),
                vk::fetch_lyrics_internal(
                    &a,
                    req.vk_owner_id,
                    req.vk_audio_id,
                    req.lyrics_id,
                    la_ref,
                    lt_ref,
                ),
            )
            .await
            .ok()
            .flatten()
        };
        let (genius_res, vk_res) = tokio::join!(genius_fut, vk_fut);
        if let Some(vk_txt) = vk_res {
            let parsed = parse_lrc(&vk_txt);
            if parsed.len() >= 3 {
                let plain = parsed.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                chosen_synced = Some(("vk".into(), parsed, plain));
            } else if !vk_txt.trim().is_empty() {
                chosen_plain = Some(("vk".into(), vk_txt));
            }
        }
        if chosen_synced.is_none() && chosen_plain.is_none() {
            if let Some(g_txt) = genius_res {
                chosen_plain = Some(("genius".into(), g_txt));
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
[00:00.000] 作词 : Test Writer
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
        assert_eq!(lines[4].time_ms, 103_000);
    }

    #[test]
    fn extracts_soundcloud_and_vk_search_pairs() {
        let sc_pairs = extract_search_pairs("random_reupload", "Big Baby Tape - BENZIN (slowed + reverb)");
        assert_eq!(sc_pairs[0], ("Big Baby Tape".into(), "BENZIN".into()));

        let vk_pairs = extract_search_pairs("Big Baby Tape, Молодой Платон", "BENZIN (Explicit)");
        assert_eq!(vk_pairs[0], ("Big Baby Tape".into(), "BENZIN".into()));
    }

    #[test]
    fn extracts_genius_lyrics_containers() {
        let html = r#"
          <html><body>
            <div data-lyrics-container="true" class="Lyrics__Container">
              <div data-exclude-from-selection="true">12 Contributors</div>
              Line one &amp; two<br/>Line three&#x27;s here<br>Line four
            </div>
          </body></html>
        "#;
        let extracted = extract_genius_lyrics_html(html).unwrap();
        assert!(extracted.contains("Line one & two"));
        assert!(extracted.contains("Line three's here"));
        assert!(extracted.contains("Line four"));
        assert!(!extracted.contains("12 Contributors"));
    }
}
