//! YouTube Music InnerTube provider (library, playlists, Home mixes, search, artists, likes, direct audio + smart fallback).
use super::super::*;
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub const YTM_ORIGIN: &str = "https://music.youtube.com";
pub const YTM_API: &str = "https://music.youtube.com/youtubei/v1";
pub const YTM_WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";
const YTM_CLIENT_VERSION: &str = "1.20260301.01.00";
const YT_IOS_UA: &str = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
const YT_VR_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.62.27 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
const YT_TV_UA: &str = "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/Version";

/// Pure-Rust RFC 3174 SHA-1 hex digest (zero external crates needed) for YouTube `SAPISIDHASH`.
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }
    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

pub fn build_sapisidhash(sapisid: &str, ts: u64) -> String {
    let payload = format!("{ts} {sapisid} {YTM_ORIGIN}");
    let digest = sha1_hex(payload.as_bytes());
    format!("SAPISIDHASH {ts}_{digest}")
}

pub fn extract_sapisid_from_cookie(cookie: &str) -> Option<String> {
    let mut fallback = None;
    for part in cookie.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if val.is_empty() {
                continue;
            }
            if key == "__Secure-3PAPISID" {
                return Some(val.to_owned());
            }
            if key == "SAPISID" || key == "__Secure-1PAPISID" {
                fallback = Some(val.to_owned());
            }
        }
    }
    fallback
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone)]
struct YtCachedStream {
    url: String,
    mime: String,
    ua: String,
    expires_at: Instant,
}

static YT_STREAM_CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, YtCachedStream>>> =
    std::sync::OnceLock::new();
static YT_LIB_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<(String, Instant, Vec<Value>)>>> =
    std::sync::OnceLock::new();

fn yt_stream_cache() -> &'static std::sync::Mutex<HashMap<String, YtCachedStream>> {
    YT_STREAM_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn yt_lib_cache() -> &'static std::sync::Mutex<Option<(String, Instant, Vec<Value>)>> {
    YT_LIB_CACHE.get_or_init(|| std::sync::Mutex::new(None))
}

async fn get_saved_auth(a: &App) -> (String, String) {
    let s = a.state.lock().await;
    let yt = &s["providers"]["youtube"];
    (
        yt["cookie"].as_str().unwrap_or("").to_owned(),
        yt["sapisid"].as_str().unwrap_or("").to_owned(),
    )
}

pub async fn is_connected(a: &App) -> bool {
    let (cookie, sapisid) = get_saved_auth(a).await;
    !cookie.is_empty() && !sapisid.is_empty()
}

fn web_remix_context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": YTM_CLIENT_VERSION,
            "hl": "ru",
            "gl": "US"
        }
    })
}

async fn ytm_post(
    a: &App,
    endpoint: &str,
    mut body: Value,
    auth: Option<(&str, &str)>,
    timeout_secs: u64,
) -> Api<Value> {
    if body.get("context").is_none() {
        body["context"] = web_remix_context();
    }
    let mut req = a
        .client
        .post(format!("{YTM_API}/{endpoint}?prettyPrint=false"))
        .timeout(Duration::from_secs(timeout_secs))
        .header(header::USER_AGENT, YTM_WEB_UA)
        .header(header::ORIGIN, YTM_ORIGIN)
        .header(header::REFERER, format!("{YTM_ORIGIN}/"))
        .header("X-Origin", YTM_ORIGIN)
        .header("X-YouTube-Client-Name", "67")
        .header("X-YouTube-Client-Version", YTM_CLIENT_VERSION)
        .header(header::ACCEPT_LANGUAGE, "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7")
        .json(&body);

    if let Some((cookie, sapisid)) = auth {
        if !cookie.is_empty() && !sapisid.is_empty() {
            let auth_hdr = build_sapisidhash(sapisid, unix_now());
            req = req
                .header(header::COOKIE, cookie)
                .header(header::AUTHORIZATION, auth_hdr)
                .header("X-Goog-AuthUser", "0");
        }
    }

    let res = req.send().await.map_err(|_| {
        Error(
            StatusCode::BAD_GATEWAY,
            "Нет ответа от YouTube Music (проверьте интернет или VPN)".into(),
        )
    })?;
    let status = res.status();
    let val = res.json::<Value>().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let msg = if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            "Сессия YouTube Music истекла — войдите снова в настройках"
        } else {
            val["error"]["message"]
                .as_str()
                .unwrap_or("Ошибка YouTube Music")
        };
        return Err(Error(
            if status.is_client_error() {
                status
            } else {
                StatusCode::BAD_GATEWAY
            },
            msg.to_owned(),
        ));
    }
    Ok(val)
}

fn runs_text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.trim().to_owned();
    }
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return s.trim().to_owned();
    }
    v.get("runs")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.get("text").and_then(Value::as_str))
                .collect::<String>()
                .trim()
                .to_owned()
        })
        .unwrap_or_default()
}

pub fn parse_duration_text(raw: &str) -> u64 {
    let clean = raw.trim();
    if clean.is_empty() {
        return 0;
    }
    let parts: Vec<u64> = clean
        .split(':')
        .filter_map(|p| p.trim().parse::<u64>().ok())
        .collect();
    match parts.as_slice() {
        [m, s] => m * 60 + s,
        [h, m, s] => h * 3600 + m * 60 + s,
        _ => 0,
    }
}

fn best_thumbnail(v: &Value) -> Value {
    let arr = v
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| v.pointer("/thumbnail/thumbnails"))
        .or_else(|| v.pointer("/thumbnails"))
        .and_then(Value::as_array);
    let Some(list) = arr else {
        return Value::Null;
    };
    let best = list
        .iter()
        .max_by_key(|t| t["width"].as_u64().unwrap_or(0))
        .and_then(|t| t["url"].as_str())
        .map(str::trim)
        .filter(|s| s.starts_with("http"));
    match best {
        Some(u) => {
            // Upgrade tiny lh3 thumbnail dimensions (w60-h60 / w120-h120) to crisp 544x544 square art
            let upgraded = if u.contains("lh3.googleusercontent.com") && u.contains("=w") {
                if let Some((prefix, _)) = u.split_once("=w") {
                    format!("{prefix}=w544-h544-l90-rj")
                } else {
                    u.to_owned()
                }
            } else {
                u.to_owned()
            };
            json!(upgraded)
        }
        None => Value::Null,
    }
}

fn build_track_json(
    video_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    cover: Value,
    duration: u64,
) -> Option<Value> {
    let vid = video_id.trim();
    let title = title.trim();
    if vid.is_empty() || title.is_empty() {
        return None;
    }
    let artist = if artist.trim().is_empty() {
        "YouTube Music"
    } else {
        artist.trim()
    };
    let album = if album.trim().is_empty() {
        "YouTube Music"
    } else {
        album.trim()
    };
    let cover_val = if cover.is_null() {
        json!(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"))
    } else {
        cover
    };
    let url = format!(
        "/api/youtube/stream?id={}&artist={}&title={}&duration={}",
        library::encode(vid),
        library::encode(artist),
        library::encode(title),
        duration
    );
    Some(json!({
        "id": format!("yt_{vid}"),
        "source": "youtube",
        "nativeId": vid,
        "artist": artist,
        "title": title,
        "album": album,
        "cover": cover_val,
        "duration": duration,
        "url": url,
        "rawUrl": "",
        "canDownload": true,
        "isPreviewOnly": false
    }))
}

fn extract_mrlir_track(item: &Value) -> Option<Value> {
    let video_id = item
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            item.pointer(
                "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId",
            )
        })
        .or_else(|| {
            item.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
        })
        .and_then(Value::as_str)?
        .trim();
    if video_id.is_empty() {
        return None;
    }
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let title = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    if title.is_empty() {
        return None;
    }

    let mut artists: Vec<String> = Vec::new();
    let mut album = String::new();
    let mut duration: u64 = 0;

    if let Some(col1) = cols.get(1) {
        if let Some(runs) = col1
            .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            .and_then(Value::as_array)
        {
            for r in runs {
                let txt = r["text"].as_str().unwrap_or("").trim();
                if txt.is_empty() || txt == "•" || txt == "·" || txt == "," || txt == "&" {
                    continue;
                }
                let page_type = r
                    .pointer(
                        "/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType",
                    )
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if page_type == "MUSIC_PAGE_TYPE_ARTIST"
                    || page_type == "MUSIC_PAGE_TYPE_USER_CHANNEL"
                {
                    artists.push(txt.to_owned());
                } else if page_type == "MUSIC_PAGE_TYPE_ALBUM" {
                    if album.is_empty() {
                        album = txt.to_owned();
                    }
                } else if txt.contains(':') && parse_duration_text(txt) > 0 {
                    duration = parse_duration_text(txt);
                } else if artists.is_empty()
                    && !matches!(
                        txt.to_lowercase().as_str(),
                        "песня"
                            | "трек"
                            | "видео"
                            | "song"
                            | "video"
                            | "single"
                            | "сингл"
                            | "ep"
                    )
                    && !txt.contains("прослуш")
                    && !txt.contains("views")
                    && !txt.contains("plays")
                {
                    artists.push(txt.to_owned());
                }
            }
        }
    }
    if album.is_empty() {
        if let Some(col2) = cols.get(2) {
            let t = col2
                .pointer("/musicResponsiveListItemFlexColumnRenderer/text")
                .map(runs_text)
                .unwrap_or_default();
            if !t.is_empty() && !t.contains("прослуш") && !t.contains("plays") {
                album = t;
            }
        }
    }
    if duration == 0 {
        if let Some(fixed) = item.get("fixedColumns").and_then(Value::as_array) {
            for fc in fixed {
                let txt = fc
                    .pointer("/musicResponsiveListItemFixedColumnRenderer/text")
                    .map(runs_text)
                    .unwrap_or_default();
                let d = parse_duration_text(&txt);
                if d > 0 {
                    duration = d;
                    break;
                }
            }
        }
    }

    build_track_json(
        video_id,
        &title,
        &artists.join(", "),
        &album,
        best_thumbnail(item),
        duration,
    )
}

fn extract_mtri_track(item: &Value) -> Option<Value> {
    let video_id = item
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .or_else(|| {
            item.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
        })
        .and_then(Value::as_str)?
        .trim();
    if video_id.is_empty() {
        return None;
    }
    let title = item.get("title").map(runs_text).unwrap_or_default();
    let sub = item.get("subtitle").map(runs_text).unwrap_or_default();
    let artist = sub
        .split('•')
        .map(str::trim)
        .find(|s| {
            !s.is_empty()
                && !matches!(
                    s.to_lowercase().as_str(),
                    "песня" | "song" | "видео" | "video" | "сингл" | "single"
                )
        })
        .unwrap_or("YouTube Music");
    build_track_json(
        video_id,
        &title,
        artist,
        "YouTube Music",
        best_thumbnail(item),
        0,
    )
}

fn collect_tracks_recursive(v: &Value, out: &mut Vec<Value>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if let Some(mrlir) = map.get("musicResponsiveListItemRenderer") {
                if let Some(t) = extract_mrlir_track(mrlir) {
                    if let Some(id) = t["id"].as_str() {
                        if seen.insert(id.to_owned()) {
                            out.push(t);
                        }
                    }
                }
            }
            if let Some(mtri) = map.get("musicTwoRowItemRenderer") {
                if let Some(t) = extract_mtri_track(mtri) {
                    if let Some(id) = t["id"].as_str() {
                        if seen.insert(id.to_owned()) {
                            out.push(t);
                        }
                    }
                }
            }
            if let Some(pvr) = map.get("playlistPanelVideoRenderer") {
                if let Some(vid) = pvr["videoId"].as_str() {
                    let title = pvr.get("title").map(runs_text).unwrap_or_default();
                    let sub = pvr
                        .get("longBylineText")
                        .or_else(|| pvr.get("shortBylineText"))
                        .map(runs_text)
                        .unwrap_or_default();
                    let artist = sub.split('•').next().unwrap_or("").trim();
                    let dur = pvr
                        .get("lengthText")
                        .map(runs_text)
                        .map(|s| parse_duration_text(&s))
                        .unwrap_or(0);
                    if let Some(t) = build_track_json(
                        vid,
                        &title,
                        artist,
                        "YouTube Music",
                        best_thumbnail(pvr),
                        dur,
                    ) {
                        if let Some(id) = t["id"].as_str() {
                            if seen.insert(id.to_owned()) {
                                out.push(t);
                            }
                        }
                    }
                }
            }
            for child in map.values() {
                collect_tracks_recursive(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_tracks_recursive(item, out, seen);
            }
        }
        _ => {}
    }
}

fn find_continuation(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(tok) = v
                .pointer("/nextContinuationData/continuation")
                .or_else(|| v.pointer("/continuationEndpoint/continuationCommand/token"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                return Some(tok.to_owned());
            }
            for child in map.values() {
                if let Some(found) = find_continuation(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = find_continuation(item) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn collect_playlists_recursive(v: &Value, out: &mut Vec<Value>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if let Some(mtri) = map.get("musicTwoRowItemRenderer") {
                if let Some(bid) = mtri
                    .pointer("/navigationEndpoint/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                {
                    if let Some(pid) = bid.strip_prefix("VL") {
                        if pid != "LM" && !pid.is_empty() && seen.insert(pid.to_owned()) {
                            let title = mtri.get("title").map(runs_text).unwrap_or_else(|| "Плейлист".into());
                            let sub = mtri.get("subtitle").map(runs_text).unwrap_or_default();
                            let count: u64 = sub
                                .split(|c: char| !c.is_ascii_digit())
                                .filter(|s| !s.is_empty())
                                .find_map(|s| s.parse::<u64>().ok())
                                .unwrap_or(0);
                            out.push(json!({
                                "id": format!("ytpl_{pid}"),
                                "source": "youtube",
                                "nativeId": pid,
                                "ytPlaylistId": pid,
                                "title": title,
                                "count": count,
                                "cover": best_thumbnail(mtri)
                            }));
                        }
                    }
                }
            }
            for child in map.values() {
                collect_playlists_recursive(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_playlists_recursive(item, out, seen);
            }
        }
        _ => {}
    }
}

pub async fn auth_login(State(a): State<Shared>) -> Api {
    let url = "https://accounts.google.com/ServiceLogin?service=youtube&uilel=3&passive=true&continue=https%3A%2F%2Fmusic.youtube.com%2F&hl=ru";
    a.bridge.open_provider_login("youtube", url);
    Ok(Json(json!({ "ok": true, "url": url })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct YtConnectReq {
    pub cookie: String,
    pub sapisid: String,
}

async fn browse_tracks_paginated(
    a: &App,
    browse_id: &str,
    auth: Option<(&str, &str)>,
    max_pages: usize,
) -> Vec<Value> {
    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    let Ok(first) = ytm_post(a, "browse", json!({ "browseId": browse_id }), auth, 12).await else {
        return tracks;
    };
    collect_tracks_recursive(&first, &mut tracks, &mut seen);
    let mut cont = find_continuation(&first);
    for _ in 1..max_pages {
        let Some(token) = cont.take() else {
            break;
        };
        let Ok(page) = ytm_post(a, "browse", json!({ "continuation": token }), auth, 10).await
        else {
            break;
        };
        let before = tracks.len();
        collect_tracks_recursive(&page, &mut tracks, &mut seen);
        if tracks.len() == before {
            break;
        }
        cont = find_continuation(&page);
    }
    tracks
}

fn extract_account_info(menu_res: &Value) -> Option<(String, Option<String>)> {
    fn find_header(v: &Value) -> Option<&Value> {
        match v {
            Value::Object(map) => {
                if let Some(h) = map.get("activeAccountHeaderRenderer") {
                    return Some(h);
                }
                for child in map.values() {
                    if let Some(found) = find_header(child) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(find_header),
            _ => None,
        }
    }
    let hdr = find_header(menu_res)?;
    let name = hdr
        .get("accountName")
        .map(runs_text)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "YouTube Music".into());
    let avatar = hdr
        .pointer("/accountPhoto/thumbnails")
        .and_then(Value::as_array)
        .and_then(|arr| arr.last())
        .and_then(|t| t["url"].as_str())
        .map(str::to_owned);
    Some((name, avatar))
}

pub async fn connect(State(a): State<Shared>, Json(req): Json<YtConnectReq>) -> Api {
    let (saved_cookie, saved_sapisid) = get_saved_auth(&a).await;
    let cookie = if !req.cookie.trim().is_empty() {
        req.cookie.trim().to_owned()
    } else {
        saved_cookie
    };
    let sapisid = if !req.sapisid.trim().is_empty() {
        req.sapisid.trim().to_owned()
    } else if let Some(extracted) = extract_sapisid_from_cookie(&cookie) {
        extracted
    } else {
        saved_sapisid
    };
    if cookie.is_empty() || sapisid.is_empty() {
        return Err(bad("Сначала войдите в аккаунт YouTube Music"));
    }

    let auth = Some((cookie.as_str(), sapisid.as_str()));
    let (menu_res, liked_tracks, pls_res) = tokio::join!(
        ytm_post(&a, "account/account_menu", json!({}), auth, 10),
        browse_tracks_paginated(&a, "FEmusic_liked_videos", auth, 4),
        ytm_post(
            &a,
            "browse",
            json!({ "browseId": "FEmusic_liked_playlists" }),
            auth,
            10
        )
    );

    let (display_name, avatar) = match menu_res {
        Ok(ref mv) => extract_account_info(mv)
            .ok_or_else(|| bad("Не удалось подтвердить сессию YouTube Music — войдите снова"))?,
        Err(e) => return Err(e),
    };

    let mut playlists = Vec::new();
    let mut seen_pl = HashSet::new();
    if let Ok(pv) = pls_res {
        collect_playlists_recursive(&pv, &mut playlists, &mut seen_pl);
    }

    let mut tracks = liked_tracks;
    if tracks.is_empty() {
        tracks = browse_tracks_paginated(&a, "VLLM", auth, 3).await;
    }

    let user = json!({
        "name": display_name,
        "avatar": avatar
    });

    let _ = a
        .update(|s| {
            if !s["providers"].is_object() {
                s["providers"] = json!({});
            }
            s["providers"]["youtube"] = json!({
                "cookie": cookie,
                "sapisid": sapisid,
                "name": display_name,
                "avatar": avatar
            });
        })
        .await?;

    if !tracks.is_empty() {
        if let Ok(mut guard) = yt_lib_cache().lock() {
            *guard = Some((sapisid, Instant::now(), tracks.clone()));
        }
    }

    a.bridge.close_provider_login("youtube");

    Ok(Json(json!({
        "ok": true,
        "user": user,
        "tracks": tracks,
        "totalCount": tracks.len(),
        "playlists": playlists
    })))
}

pub async fn disconnect(State(a): State<Shared>) -> Api {
    if let Ok(mut guard) = yt_lib_cache().lock() {
        *guard = None;
    }
    a.bridge.clear_provider_session("youtube");
    a.update(|s| {
        if let Some(obj) = s["providers"].as_object_mut() {
            obj.remove("youtube");
        }
    })
    .await
}

pub async fn library_cached(a: &App) -> Vec<Value> {
    let (cookie, sapisid) = get_saved_auth(a).await;
    if cookie.is_empty() || sapisid.is_empty() {
        return vec![];
    }
    if let Ok(guard) = yt_lib_cache().lock() {
        if let Some((cached_s, ts, list)) = guard.as_ref() {
            if cached_s == &sapisid && ts.elapsed() < Duration::from_secs(300) {
                return list.clone();
            }
        }
    }
    let list = browse_tracks_paginated(a, "FEmusic_liked_videos", Some((&cookie, &sapisid)), 2).await;
    if !list.is_empty() {
        if let Ok(mut guard) = yt_lib_cache().lock() {
            *guard = Some((sapisid, Instant::now(), list.clone()));
        }
    }
    list
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct YtPlReq {
    pub playlist_id: String,
}

pub async fn playlist_tracks(State(a): State<Shared>, Json(req): Json<YtPlReq>) -> Api {
    let pid = req.playlist_id.trim();
    if pid.is_empty() {
        return Err(bad("Некорректный ID плейлиста YouTube Music"));
    }
    let (cookie, sapisid) = get_saved_auth(&a).await;
    let auth = if !cookie.is_empty() && !sapisid.is_empty() {
        Some((cookie.as_str(), sapisid.as_str()))
    } else {
        None
    };
    let browse_id = if pid.starts_with("VL") || pid.starts_with("MPREb_") {
        pid.to_owned()
    } else {
        format!("VL{pid}")
    };
    let tracks = browse_tracks_paginated(&a, &browse_id, auth, 4).await;
    Ok(Json(json!({ "ok": true, "tracks": tracks, "totalCount": tracks.len() })))
}

pub async fn search_checked(a: &App, query: &str, limit: usize) -> Result<Vec<Value>, String> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    let (cookie, sapisid) = get_saved_auth(a).await;
    let auth = if !cookie.is_empty() && !sapisid.is_empty() {
        Some((cookie.as_str(), sapisid.as_str()))
    } else {
        None
    };
    // Filter param "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D" = YouTube Music Songs filter
    let body = json!({
        "query": query.trim(),
        "params": "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D"
    });
    let res = ytm_post(a, "search", body, auth, 8)
        .await
        .map_err(|e| e.1)?;
    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    collect_tracks_recursive(&res, &mut tracks, &mut seen);
    tracks.truncate(limit);
    Ok(tracks)
}

pub async fn search_internal(a: &App, query: &str, limit: usize) -> Vec<Value> {
    search_checked(a, query, limit).await.unwrap_or_default()
}

pub async fn like_internal(a: &App, video_id: &str, liked: bool) -> bool {
    let (cookie, sapisid) = get_saved_auth(a).await;
    if cookie.is_empty() || sapisid.is_empty() || video_id.trim().is_empty() {
        return false;
    }
    let endpoint = if liked { "like/like" } else { "like/removelike" };
    ytm_post(
        a,
        endpoint,
        json!({ "target": { "videoId": video_id.trim() } }),
        Some((&cookie, &sapisid)),
        8,
    )
    .await
    .is_ok()
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct YtTrackReq {
    #[serde(alias = "videoId")]
    pub track_id: String,
}

pub async fn modify_like(
    State(a): State<Shared>,
    Path(action): Path<String>,
    Json(req): Json<YtTrackReq>,
) -> Api {
    let liked = match action.as_str() {
        "add" => true,
        "delete" | "remove" => false,
        _ => return Err(bad("Unknown action")),
    };
    if !like_internal(&a, &req.track_id, liked).await {
        return Err(bad("Не удалось обновить медиатеку YouTube Music"));
    }
    Ok(ok())
}

pub async fn mix_pools_internal(a: &App, nonce: usize) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let (cookie, sapisid) = get_saved_auth(a).await;
    if cookie.is_empty() || sapisid.is_empty() {
        return (vec![], vec![], vec![]);
    }
    let auth = Some((cookie.as_str(), sapisid.as_str()));
    let (lib, home, explore) = tokio::join!(
        library_cached(a),
        browse_tracks_paginated(a, "FEmusic_home", auth, 2),
        browse_tracks_paginated(a, "FEmusic_explore", auth, 1)
    );
    let mut recs = home;
    let mut seen: HashSet<Value> = recs.iter().map(|t| t["id"].clone()).collect();
    if let Some(seed_vid) = lib
        .get(nonce % lib.len().max(1))
        .and_then(|t| t["nativeId"].as_str())
    {
        if let Ok(next_res) = ytm_post(
            a,
            "next",
            json!({
                "videoId": seed_vid,
                "playlistId": format!("RDAMVM{seed_vid}"),
                "isAudioOnly": true
            }),
            auth,
            8,
        )
        .await
        {
            let mut radio = Vec::new();
            let mut rseen = HashSet::new();
            collect_tracks_recursive(&next_res, &mut radio, &mut rseen);
            for t in radio {
                if seen.insert(t["id"].clone()) {
                    recs.push(t);
                }
            }
        }
    }
    (recs, lib, explore)
}

pub async fn discover_internal(
    a: &App,
    kind: &str,
    id: &str,
    query: &str,
    nonce: usize,
) -> Vec<Value> {
    let (cookie, sapisid) = get_saved_auth(a).await;
    let auth = if !cookie.is_empty() && !sapisid.is_empty() {
        Some((cookie.as_str(), sapisid.as_str()))
    } else {
        None
    };
    let search_q = if kind == "similar" && !query.trim().is_empty() {
        query.trim().to_owned()
    } else {
        let genre_q = match id {
            "pop" => "top pop hits 2026",
            "hiphop" => "hip hop hits 2026",
            "rap" => "russian rap hits",
            "rock" => "alternative rock hits",
            "electronic" => "electronic dance house",
            "indie" => "indie pop alternative",
            "lofi" => "lofi chill beats",
            "metal" => "metal rock riffs",
            "workout" => "workout gym music",
            "road" => "driving night music",
            "focus" => "ambient focus instrumental",
            "evening" => "evening chill relax",
            "drive" => "phonk drift bass",
            "night" => "synthwave night drive",
            _ => query,
        };
        genre_q.to_owned()
    };
    let seeds = search_internal(a, &search_q, 18).await;
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if let Some(seed_vid) = seeds
        .get(nonce % seeds.len().max(1))
        .and_then(|t| t["nativeId"].as_str())
    {
        if let Ok(next_res) = ytm_post(
            a,
            "next",
            json!({
                "videoId": seed_vid,
                "playlistId": format!("RDAMVM{seed_vid}"),
                "isAudioOnly": true
            }),
            auth,
            8,
        )
        .await
        {
            collect_tracks_recursive(&next_res, &mut out, &mut seen);
        }
    }
    for t in seeds {
        if let Some(tid) = t["id"].as_str() {
            if seen.insert(tid.to_owned()) {
                out.push(t);
            }
        }
    }
    out
}

pub async fn fetch_artist_avatar(a: &App, name: &str) -> Option<String> {
    let (cookie, sapisid) = get_saved_auth(a).await;
    let auth = if !cookie.is_empty() && !sapisid.is_empty() {
        Some((cookie.as_str(), sapisid.as_str()))
    } else {
        None
    };
    let res = ytm_post(
        a,
        "search",
        json!({ "query": name.trim(), "params": "EgWKAQIgAWoKEAkQBRAKEAMQBA%3D%3D" }),
        auth,
        6,
    )
    .await
    .ok()?;
    fn find_artist_thumb(v: &Value, name: &str) -> Option<String> {
        match v {
            Value::Object(map) => {
                if let Some(m) = map.get("musicResponsiveListItemRenderer") {
                    let t = m
                        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
                        .map(runs_text)
                        .unwrap_or_default();
                    if crate::artist::artist_match_score(name, &t) >= 75 {
                        if let Some(u) = best_thumbnail(m).as_str() {
                            return Some(u.to_owned());
                        }
                    }
                }
                for child in map.values() {
                    if let Some(found) = find_artist_thumb(child, name) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(|x| find_artist_thumb(x, name)),
            _ => None,
        }
    }
    find_artist_thumb(&res, name)
}

pub async fn fetch_artist_page(a: &App, name: &str, known_id: &str) -> Option<Value> {
    let (cookie, sapisid) = get_saved_auth(a).await;
    let auth = if !cookie.is_empty() && !sapisid.is_empty() {
        Some((cookie.as_str(), sapisid.as_str()))
    } else {
        None
    };
    let browse_id = if known_id.starts_with("UC") {
        known_id.to_owned()
    } else {
        let res = ytm_post(
            a,
            "search",
            json!({ "query": name.trim(), "params": "EgWKAQIgAWoKEAkQBRAKEAMQBA%3D%3D" }),
            auth,
            7,
        )
        .await
        .ok()?;
        fn find_channel_id(v: &Value, target: &str) -> Option<String> {
            match v {
                Value::Object(map) => {
                    if let Some(m) = map.get("musicResponsiveListItemRenderer") {
                        let t = m
                            .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
                            .map(runs_text)
                            .unwrap_or_default();
                        let bid = m
                            .pointer("/navigationEndpoint/browseEndpoint/browseId")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if bid.starts_with("UC") && crate::artist::artist_match_score(target, &t) >= 75 {
                            return Some(bid.to_owned());
                        }
                    }
                    for child in map.values() {
                        if let Some(found) = find_channel_id(child, target) {
                            return Some(found);
                        }
                    }
                    None
                }
                Value::Array(arr) => arr.iter().find_map(|x| find_channel_id(x, target)),
                _ => None,
            }
        }
        find_channel_id(&res, name)?
    };

    let page = ytm_post(a, "browse", json!({ "browseId": browse_id }), auth, 9)
        .await
        .ok()?;
    let hdr = page
        .pointer("/header/musicImmersiveHeaderRenderer")
        .or_else(|| page.pointer("/header/musicVisualHeaderRenderer"))?;
    let artist_name = hdr
        .get("title")
        .map(runs_text)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| name.to_owned());
    let banner = best_thumbnail(hdr);

    let mut popular_tracks = Vec::new();
    let mut seen_t = HashSet::new();
    collect_tracks_recursive(&page, &mut popular_tracks, &mut seen_t);
    popular_tracks.truncate(25);

    let mut releases = Vec::new();
    let mut seen_rel = HashSet::new();
    fn collect_albums(v: &Value, artist: &str, out: &mut Vec<Value>, seen: &mut HashSet<String>) {
        match v {
            Value::Object(map) => {
                if let Some(mtri) = map.get("musicTwoRowItemRenderer") {
                    let bid = mtri
                        .pointer("/navigationEndpoint/browseEndpoint/browseId")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if bid.starts_with("MPREb_") && seen.insert(bid.to_owned()) {
                        let title = mtri.get("title").map(runs_text).unwrap_or_default();
                        let sub = mtri.get("subtitle").map(runs_text).unwrap_or_default();
                        let year = sub
                            .split(|c: char| !c.is_ascii_digit())
                            .find_map(|s| {
                                if s.len() == 4 {
                                    s.parse::<u64>().ok()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(0);
                        let low = sub.to_lowercase();
                        let kind = if low.contains("single") || low.contains("сингл") {
                            "single"
                        } else if low.contains("ep") {
                            "ep"
                        } else {
                            "album"
                        };
                        if !title.is_empty() {
                            out.push(json!({
                                "id": bid,
                                "source": "youtube",
                                "title": title,
                                "artist": artist,
                                "cover": best_thumbnail(mtri),
                                "year": year,
                                "releaseDate": if year > 0 { year.to_string() } else { String::new() },
                                "trackCount": 0,
                                "kind": kind
                            }));
                        }
                    }
                }
                for child in map.values() {
                    collect_albums(child, artist, out, seen);
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    collect_albums(item, artist, out, seen);
                }
            }
            _ => {}
        }
    }
    collect_albums(&page, &artist_name, &mut releases, &mut seen_rel);
    let latest_release = releases.first().cloned().unwrap_or(Value::Null);

    Some(json!({
        "source": "youtube",
        "artist": {
            "id": browse_id,
            "name": artist_name,
            "avatar": banner.clone(),
            "banner": banner,
            "followers": 0,
            "trackCount": popular_tracks.len() as u64
        },
        "popularTracks": popular_tracks,
        "latestRelease": latest_release,
        "releases": releases,
        "compilations": [],
        "appearsOn": [],
        "similarArtists": []
    }))
}

pub async fn fetch_release_tracks(a: &App, release_id: &str) -> Api<Vec<Value>> {
    let (cookie, sapisid) = get_saved_auth(a).await;
    let auth = if !cookie.is_empty() && !sapisid.is_empty() {
        Some((cookie.as_str(), sapisid.as_str()))
    } else {
        None
    };
    Ok(browse_tracks_paginated(a, release_id.trim(), auth, 2).await)
}

/// Resolve direct audio CDN URL + MIME + matching User-Agent from YouTube InnerTube `/player`.
pub async fn resolve_audio_url(a: &App, video_id: &str) -> Api<(String, String, String)> {
    let clean = video_id.trim();
    if clean.is_empty() {
        return Err(bad("Некорректный ID трека YouTube Music"));
    }
    let now = Instant::now();
    if let Ok(map) = yt_stream_cache().lock() {
        if let Some(hit) = map.get(clean) {
            if now < hit.expires_at {
                return Ok((hit.url.clone(), hit.mime.clone(), hit.ua.clone()));
            }
        }
    }

    let clients = [
        (
            "https://www.youtube.com/youtubei/v1/player?prettyPrint=false",
            YT_VR_UA,
            json!({
                "videoId": clean,
                "context": {
                    "client": {
                        "clientName": "ANDROID_VR",
                        "clientVersion": "1.62.27",
                        "deviceMake": "Oculus",
                        "deviceModel": "Quest 3",
                        "osName": "Android",
                        "osVersion": "12L",
                        "androidSdkVersion": 32,
                        "hl": "ru",
                        "gl": "US"
                    }
                },
                "contentCheckOk": true,
                "racyCheckOk": true
            }),
        ),
        (
            "https://www.youtube.com/youtubei/v1/player?prettyPrint=false",
            YT_IOS_UA,
            json!({
                "videoId": clean,
                "context": {
                    "client": {
                        "clientName": "IOS",
                        "clientVersion": "20.10.4",
                        "deviceMake": "Apple",
                        "deviceModel": "iPhone16,2",
                        "osName": "iPhone",
                        "osVersion": "18.3.2.22D82",
                        "hl": "ru",
                        "gl": "US"
                    }
                },
                "contentCheckOk": true,
                "racyCheckOk": true
            }),
        ),
        (
            "https://www.youtube.com/youtubei/v1/player?prettyPrint=false",
            YT_TV_UA,
            json!({
                "videoId": clean,
                "context": {
                    "client": {
                        "clientName": "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
                        "clientVersion": "2.0",
                        "hl": "ru",
                        "gl": "US"
                    },
                    "thirdParty": {
                        "embedUrl": "https://www.youtube.com/"
                    }
                },
                "contentCheckOk": true,
                "racyCheckOk": true
            }),
        ),
    ];

    let mut chosen: Option<(String, String, String)> = None;
    for (url, ua, payload) in clients {
        let Ok(res) = a
            .client
            .post(url)
            .timeout(Duration::from_secs(6))
            .header(header::USER_AGENT, ua)
            .json(&payload)
            .send()
            .await
        else {
            continue;
        };
        if !res.status().is_success() {
            continue;
        }
        let Ok(val) = res.json::<Value>().await else {
            continue;
        };
        let formats = val
            .pointer("/streamingData/adaptiveFormats")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        // Pick best direct audio/mp4 (AAC, plays everywhere including iOS AVPlayer!), fallback to audio/webm (Opus)
        let mut best_mp4: Option<(u64, String)> = None;
        let mut best_webm: Option<(u64, String)> = None;
        for f in formats {
            let Some(u) = f["url"].as_str().filter(|s| s.starts_with("https://")) else {
                continue;
            };
            let mime = f["mimeType"].as_str().unwrap_or("").to_lowercase();
            let bitrate = f["bitrate"].as_u64().unwrap_or(0);
            if mime.starts_with("audio/mp4") {
                if best_mp4.as_ref().is_none_or(|(b, _)| bitrate > *b) {
                    best_mp4 = Some((bitrate, u.to_owned()));
                }
            } else if mime.starts_with("audio/webm") {
                if best_webm.as_ref().is_none_or(|(b, _)| bitrate > *b) {
                    best_webm = Some((bitrate, u.to_owned()));
                }
            }
        }
        if let Some((_, u)) = best_mp4 {
            chosen = Some((u, "audio/mp4".into(), ua.to_owned()));
            break;
        }
        if let Some((_, u)) = best_webm {
            chosen = Some((u, "audio/webm".into(), ua.to_owned()));
            break;
        }
        if let Some(hls) = val
            .pointer("/streamingData/hlsManifestUrl")
            .and_then(Value::as_str)
            .filter(|s| s.starts_with("https://"))
        {
            chosen = Some((
                hls.to_owned(),
                "application/vnd.apple.mpegurl".into(),
                ua.to_owned(),
            ));
            break;
        }
    }

    let (cdn, mime, ua) = chosen.ok_or_else(|| bad("Не удалось загрузить трек"))?;

    if let Ok(mut map) = yt_stream_cache().lock() {
        if map.len() > 128 {
            map.retain(|_, v| now < v.expires_at);
        }
        map.insert(
            clean.to_owned(),
            YtCachedStream {
                url: cdn.clone(),
                mime: mime.clone(),
                ua: ua.clone(),
                expires_at: Instant::now() + Duration::from_secs(1200),
            },
        );
    }
    Ok((cdn, mime, ua))
}

fn evict_cached_stream(video_id: &str) {
    if let Ok(mut map) = yt_stream_cache().lock() {
        map.remove(video_id.trim());
    }
}

fn lookup_cached_meta(video_id: &str) -> Option<(String, String, u64)> {
    let clean = video_id.trim();
    if clean.is_empty() {
        return None;
    }
    let guard = yt_lib_cache().lock().ok()?;
    let (_, _, list) = guard.as_ref()?;
    let hit = list.iter().find(|t| t["nativeId"].as_str() == Some(clean))?;
    Some((
        hit["artist"].as_str().unwrap_or("").to_owned(),
        hit["title"].as_str().unwrap_or("").to_owned(),
        hit["duration"].as_u64().unwrap_or(0),
    ))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct YtStreamQuery {
    pub id: String,
    pub artist: String,
    pub title: String,
    pub duration: u64,
}

pub async fn stream(
    State(a): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<YtStreamQuery>,
) -> Api<Response> {
    if let Ok((cdn, mime, ua)) = resolve_audio_url(&a, &q.id).await {
        let mut req_hdrs = headers.clone();
        if let Ok(v) = ua.parse() {
            req_hdrs.insert("x-ruztune-ua", v);
        }
        match media::proxy_url_with_mime(&cdn, &req_hdrs, false, Some(&mime)).await {
            Ok(mut resp) => {
                resp.headers_mut()
                    .insert("x-ruztune-playback-via", "youtube".parse().unwrap());
                return Ok(resp);
            }
            Err(_) => {
                evict_cached_stream(&q.id);
            }
        }
    }
    let (mut artist, mut title, mut dur) = (q.artist.trim().to_owned(), q.title.trim().to_owned(), q.duration);
    if title.is_empty() {
        if let Some((ca, ct, cd)) = lookup_cached_meta(&q.id) {
            if artist.is_empty() {
                artist = ca;
            }
            title = ct;
            if dur == 0 {
                dur = cd;
            }
        }
    }
    if !title.is_empty() {
        if let Ok(resp) = super::stream_via_cross_source(
            &a,
            &artist,
            &title,
            dur,
            "youtube",
            &headers,
        )
        .await
        {
            return Ok(resp);
        }
    }
    Err(bad("Не удалось загрузить трек"))
}

pub async fn fetch_download_bytes(
    a: &App,
    video_id: &str,
    artist: &str,
    title: &str,
    duration: u64,
) -> Api<(Vec<u8>, &'static str)> {
    if let Ok((cdn, mime, ua)) = resolve_audio_url(a, video_id).await {
        let mut hdrs = HeaderMap::new();
        if let Ok(v) = ua.parse() {
            hdrs.insert("x-ruztune-ua", v);
        }
        if let Ok(res) = media::fetch_remote_url(&cdn, &hdrs).await {
            if res.status().is_success() {
                if let Ok(bytes) = media::read_bounded(res).await {
                    if !bytes.is_empty() {
                        let ct = if mime.contains("mp4") {
                            "audio/mp4"
                        } else if mime.contains("webm") {
                            "audio/webm"
                        } else {
                            "audio/mpeg"
                        };
                        return Ok((bytes, ct));
                    }
                }
            }
        }
        evict_cached_stream(video_id);
    }
    if !title.trim().is_empty() {
        return super::download_bytes_via_cross_source(a, artist, title, duration, "youtube").await;
    }
    Err(bad("Не удалось скачать трек"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_rfc3174_sha1_and_sapisidhash() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            sha1_hex(b"The quick brown fox jumps over the lazy dog"),
            "2fd4e1c67a2d28fced849ee1bb76e7391b93eb12"
        );
        let h = build_sapisidhash("TEST_SAPISID", 1700000000);
        assert!(h.starts_with("SAPISIDHASH 1700000000_"));
        assert_eq!(h.len(), "SAPISIDHASH 1700000000_".len() + 40);
    }

    #[test]
    fn extracts_sapisid_and_parses_durations() {
        let cookie = "PREF=tz=Europe.Moscow; SAPISID=old_val; __Secure-3PAPISID=new_val/abc";
        assert_eq!(
            extract_sapisid_from_cookie(cookie).as_deref(),
            Some("new_val/abc")
        );
        assert_eq!(parse_duration_text("3:45"), 225);
        assert_eq!(parse_duration_text("1:02:05"), 3725);
    }
}
