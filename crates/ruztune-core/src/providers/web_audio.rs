//! Zero-account, region-independent public audio search & streaming fallback.
//! Runs transparently behind the scenes when a track's primary source is restricted
//! (e.g. free tier, region block, or no secondary service linked).

use super::super::*;
use std::collections::HashMap;

const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";

#[derive(Clone, Debug)]
struct CachedWebTrack {
    url: String,
    referer: String,
    expires_at: Instant,
}

static WEB_CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, CachedWebTrack>>> =
    std::sync::OnceLock::new();

fn web_cache() -> &'static std::sync::Mutex<HashMap<String, CachedWebTrack>> {
    WEB_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

#[derive(Clone, Debug)]
struct WebCandidate {
    artist: String,
    title: String,
    duration: u64,
    url: String,
    referer: String,
}

pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp + 1..];
        if let Some(semi) = tail.find(';').filter(|&i| i <= 12) {
            let ent = &tail[..semi];
            let decoded = match ent {
                "amp" => Some("&".to_owned()),
                "quot" => Some("\"".to_owned()),
                "apos" => Some("'".to_owned()),
                "lt" => Some("<".to_owned()),
                "gt" => Some(">".to_owned()),
                "nbsp" => Some(" ".to_owned()),
                "laquo" => Some("«".to_owned()),
                "raquo" => Some("»".to_owned()),
                "ndash" => Some("–".to_owned()),
                "mdash" => Some("—".to_owned()),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string()),
                _ if ent.starts_with('#') => ent[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string()),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push_str(&ch);
                rest = &tail[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn strip_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_html_entities(&out).trim().to_owned()
}

pub fn parse_mmss(raw: &str) -> u64 {
    let clean = raw.trim();
    let mut parts = clean.split(':').filter_map(|p| p.trim().parse::<u64>().ok());
    match (parts.next(), parts.next(), parts.next()) {
        (Some(h), Some(m), Some(s)) => h * 3600 + m * 60 + s,
        (Some(m), Some(s), None) => m * 60 + s,
        (Some(s), None, None) => s,
        _ => 0,
    }
}

fn between<'a>(hay: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let (_, after) = hay.split_once(start)?;
    let (val, _) = after.split_once(end)?;
    Some(val)
}

pub fn parse_lightaudio_html(html: &str) -> Vec<WebCandidate> {
    let mut out = Vec::new();
    for block in html.split("<div class=\"item\"").skip(1).take(35) {
        let title_raw = between(block, "itemprop=\"name\">", "</span>").unwrap_or("");
        let artist_raw = between(block, "itemprop=\"byArtist\">", "</span>").unwrap_or("");
        let dur_raw = between(block, "<span class=\"d\">", "</span>").unwrap_or("");
        let down_part = block.split_once("class=\"down\"").map(|(_, t)| t).unwrap_or("");
        let href = between(down_part, "href=\"", "\"").unwrap_or("").trim();
        if href.is_empty() {
            continue;
        }
        let url = if href.starts_with("//") {
            format!("https:{href}")
        } else if href.starts_with('/') {
            format!("https://lightaudio.ru{href}")
        } else if href.starts_with("http") {
            href.to_owned()
        } else {
            continue;
        };
        let title = strip_tags(title_raw);
        let artist = strip_tags(artist_raw);
        if title.is_empty() {
            continue;
        }
        let duration = parse_mmss(dur_raw);
        out.push(WebCandidate {
            artist,
            title,
            duration,
            url,
            referer: "https://lightaudio.ru/".to_owned(),
        });
    }
    out
}

pub fn parse_hitmotop_html(html: &str) -> Vec<WebCandidate> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some((_, after)) = rest.split_once("data-musmeta='") {
        let Some((raw_json, tail)) = after.split_once('\'') else {
            break;
        };
        rest = tail;
        let decoded = decode_html_entities(raw_json);
        let Ok(v) = serde_json::from_str::<Value>(&decoded) else {
            continue;
        };
        let artist = v["artist"].as_str().unwrap_or("").trim().to_owned();
        let title = v["title"].as_str().unwrap_or("").trim().to_owned();
        let raw_url = v["url"].as_str().unwrap_or("").trim();
        if title.is_empty() || raw_url.is_empty() {
            continue;
        }
        let url = if raw_url.starts_with('/') {
            format!("https://rus.hitmotop.com{raw_url}")
        } else if raw_url.starts_with("http") {
            raw_url.to_owned()
        } else {
            continue;
        };
        let dur_raw = between(&tail[..tail.len().min(900)], "track__fulltime\">", "</div>")
            .unwrap_or("");
        let duration = parse_mmss(dur_raw);
        out.push(WebCandidate {
            artist,
            title,
            duration,
            url,
            referer: "https://rus.hitmotop.com/".to_owned(),
        });
        if out.len() >= 25 {
            break;
        }
    }
    out
}

fn rank_web_candidates(
    artist: &str,
    title: &str,
    duration: u64,
    cands: &[WebCandidate],
) -> Vec<(i32, WebCandidate)> {
    let mut ranked: Vec<(i32, WebCandidate)> = cands
        .iter()
        .filter_map(|c| {
            let sc = super::score_track_match(artist, title, duration, &c.artist, &c.title, c.duration);
            (sc >= 60).then(|| (sc, c.clone()))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    ranked
}

async fn search_lightaudio(a: &App, query: &str) -> Vec<WebCandidate> {
    let url = format!("https://lightaudio.ru/mp3/{}", library::encode(query));
    let Ok(Ok(res)) = tokio::time::timeout(
        Duration::from_secs(6),
        a.client
            .get(&url)
            .header(header::USER_AGENT, WEB_UA)
            .header(header::ACCEPT_LANGUAGE, "ru-RU,ru;q=0.9,en;q=0.8")
            .send(),
    )
    .await
    else {
        return vec![];
    };
    if !res.status().is_success() {
        return vec![];
    }
    let Ok(html) = res.text().await else {
        return vec![];
    };
    parse_lightaudio_html(&html)
}

async fn search_hitmotop(a: &App, query: &str) -> Vec<WebCandidate> {
    let url = format!("https://rus.hitmotop.com/search?q={}", library::encode(query));
    let Ok(Ok(res)) = tokio::time::timeout(
        Duration::from_secs(6),
        a.client
            .get(&url)
            .header(header::USER_AGENT, WEB_UA)
            .header(header::ACCEPT_LANGUAGE, "ru-RU,ru;q=0.9,en;q=0.8")
            .send(),
    )
    .await
    else {
        return vec![];
    };
    if !res.status().is_success() {
        return vec![];
    }
    let Ok(html) = res.text().await else {
        return vec![];
    };
    parse_hitmotop_html(&html)
}

fn clean_queries(artist: &str, title: &str) -> Vec<String> {
    let full = format!("{} {}", artist.trim(), title.trim()).trim().to_owned();
    let primary_artist = artist
        .split([',', '&', '×', ';'])
        .next()
        .unwrap_or("")
        .trim();
    let norm_title = super::normalize_text(title);
    let simple = format!("{primary_artist} {norm_title}").trim().to_owned();
    let mut queries = Vec::new();
    if !full.is_empty() {
        queries.push(full);
    }
    if !simple.is_empty() && !queries.iter().any(|q| q.eq_ignore_ascii_case(&simple)) {
        queries.push(simple);
    }
    queries
}

/// Resolve top matching public audio candidates (URL + Referer) with zero accounts and zero VPN.
pub async fn resolve_audio_candidates(
    a: &App,
    artist: &str,
    title: &str,
    duration: u64,
) -> Vec<(String, String)> {
    let key = format!(
        "{}|{}",
        super::normalize_text(artist),
        super::normalize_text(title)
    );
    if key == "|" {
        return vec![];
    }
    let now = Instant::now();
    if let Ok(map) = web_cache().lock() {
        if let Some(hit) = map.get(&key) {
            if now < hit.expires_at {
                return vec![(hit.url.clone(), hit.referer.clone())];
            }
        }
    }

    let queries = clean_queries(artist, title);
    let mut ranked_all: Vec<(i32, WebCandidate)> = Vec::new();
    let mut seen_urls = std::collections::HashSet::new();

    for (idx, q) in queries.iter().enumerate() {
        let la = search_lightaudio(a, q).await;
        for (sc, cand) in rank_web_candidates(artist, title, duration, &la) {
            if seen_urls.insert(cand.url.clone()) {
                ranked_all.push((sc, cand));
            }
        }
        let best_so_far = ranked_all.iter().map(|(s, _)| *s).max().unwrap_or(0);
        if best_so_far >= 84 {
            break;
        }
        if idx == 0 && best_so_far < 76 {
            let hm = search_hitmotop(a, q).await;
            for (sc, cand) in rank_web_candidates(artist, title, duration, &hm) {
                if seen_urls.insert(cand.url.clone()) {
                    ranked_all.push((sc, cand));
                }
            }
        }
        if ranked_all.iter().map(|(s, _)| *s).max().unwrap_or(0) >= 78 {
            break;
        }
    }

    ranked_all.sort_by(|a, b| b.0.cmp(&a.0));
    ranked_all
        .into_iter()
        .take(4)
        .map(|(_, c)| (c.url, c.referer))
        .collect()
}

pub async fn resolve_audio(
    a: &App,
    artist: &str,
    title: &str,
    duration: u64,
) -> Option<(String, String)> {
    resolve_audio_candidates(a, artist, title, duration)
        .await
        .into_iter()
        .next()
}

pub async fn stream_match(
    a: &App,
    artist: &str,
    title: &str,
    duration: u64,
    headers: &HeaderMap,
) -> Api<Response> {
    let key = format!(
        "{}|{}",
        super::normalize_text(artist),
        super::normalize_text(title)
    );
    let cands = resolve_audio_candidates(a, artist, title, duration).await;
    for (url, referer) in cands {
        let mut hdrs = headers.clone();
        if let Ok(v) = referer.parse() {
            hdrs.insert("x-ruztune-referer", v);
        }
        if let Ok(resp) = media::proxy_url_with_mime(&url, &hdrs, false, None).await {
            if let Ok(mut map) = web_cache().lock() {
                let now = Instant::now();
                if map.len() > 128 {
                    map.retain(|_, v| now < v.expires_at);
                }
                map.insert(
                    key,
                    CachedWebTrack {
                        url,
                        referer,
                        expires_at: now + Duration::from_secs(600),
                    },
                );
            }
            return Ok(resp);
        }
    }
    if let Ok(mut map) = web_cache().lock() {
        map.remove(&key);
    }
    Err(bad("Не удалось загрузить трек"))
}

pub async fn fetch_bytes_match(
    a: &App,
    artist: &str,
    title: &str,
    duration: u64,
) -> Api<Vec<u8>> {
    let cands = resolve_audio_candidates(a, artist, title, duration).await;
    for (url, referer) in cands {
        let mut hdrs = HeaderMap::new();
        if let Ok(v) = referer.parse() {
            hdrs.insert("x-ruztune-referer", v);
        }
        if let Ok(res) = media::fetch_remote_url(&url, &hdrs).await {
            if res.status().is_success() {
                if let Ok(bytes) = media::read_bounded(res).await {
                    if !bytes.is_empty() {
                        return Ok(bytes);
                    }
                }
            }
        }
    }
    Err(bad("Не удалось загрузить трек"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lightaudio_and_hitmotop() {
        let la_html = r#"<div class="item" id="id-1"><div class="title"><span class="title" itemprop="name">Look At Me!</span><span class="autor" itemprop="byArtist"><a href="/mp3/xxxtentacion">XXXTENTACION</a></span></div><span class="d">2:06</span><a class="down" href="//storage4.lightaudio.ru/dm/test/track.mp3?d=126"></a></div>"#;
        let items = parse_lightaudio_html(la_html);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].artist, "XXXTENTACION");
        assert_eq!(items[0].title, "Look At Me!");
        assert_eq!(items[0].duration, 126);
        assert_eq!(
            items[0].url,
            "https://storage4.lightaudio.ru/dm/test/track.mp3?d=126"
        );

        let hm_html = r#"<li data-musmeta='{"artist":"DVRST","title":"Komarovo","url":"https://rus.hitmotop.com/get/test.mp3"}'><div class="track__fulltime">2:25</div></li>"#;
        let hm = parse_hitmotop_html(hm_html);
        assert_eq!(hm.len(), 1);
        assert_eq!(hm[0].artist, "DVRST");
        assert_eq!(hm[0].duration, 145);
    }
}
