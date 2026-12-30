pub mod soundcloud;
pub mod spotify;
pub mod spotify_stream;
pub mod web_audio;
pub mod yandex;
pub mod youtube;

use super::*;
use std::collections::HashSet;

/// Normalize artist or track title for accurate cross-service matching.
pub fn normalize_text(raw: &str) -> String {
    let lower = raw.to_lowercase();
    let mut cleaned = String::with_capacity(lower.len());
    let mut depth_paren = 0usize;
    let mut depth_brack = 0usize;
    let mut buf = String::new();
    for ch in lower.chars() {
        match ch {
            '(' => {
                if depth_paren == 0 && depth_brack == 0 {
                    buf.clear();
                }
                depth_paren += 1;
            }
            ')' if depth_paren > 0 => {
                depth_paren -= 1;
                if depth_paren == 0 && depth_brack == 0 {
                    let b = buf.trim();
                    let drop_tag = [
                        "original", "official", "explicit", "clean", "radio edit",
                        "remaster", "remastered", "audio", "video", "lyric", "prod",
                        "feat", "ft.", "bonus", "single", "version",
                        "полная версия", "полная", "full", "mp3", ".kz", ".ru", ".net",
                        ".com", ".org", ".fm", ".me", "lmusic", "rmuz", "hitmo", "muz", "zaycev",
                    ]
                    .iter()
                    .any(|kw| b.contains(kw));
                    if !drop_tag && !b.is_empty() {
                        cleaned.push(' ');
                        cleaned.push_str(b);
                    }
                    buf.clear();
                }
            }
            '[' => {
                if depth_paren == 0 && depth_brack == 0 {
                    buf.clear();
                }
                depth_brack += 1;
            }
            ']' if depth_brack > 0 => {
                depth_brack -= 1;
                if depth_paren == 0 && depth_brack == 0 {
                    let b = buf.trim();
                    let drop_tag = [
                        "explicit", "clean", "official", "remaster", "audio",
                        "video", "prod", "feat", "ft.",
                        "полная версия", "mp3", ".kz", ".ru", ".net", ".com",
                        "lmusic", "rmuz", "hitmo", "muz", "zaycev",
                    ]
                    .iter()
                    .any(|kw| b.contains(kw));
                    if !drop_tag && !b.is_empty() {
                        cleaned.push(' ');
                        cleaned.push_str(b);
                    }
                    buf.clear();
                }
            }
            _ => {
                if depth_paren > 0 || depth_brack > 0 {
                    buf.push(ch);
                } else {
                    cleaned.push(ch);
                }
            }
        }
    }
    let cleaned = cleaned
        .replace(" feat. ", " ")
        .replace(" ft. ", " ")
        .replace(" feat ", " ")
        .replace(" & ", " ")
        .replace(" x ", " ")
        .replace('ё', "е")
        .replace('ъ', "ь");
    let mut out = String::with_capacity(cleaned.len());
    let mut prev_space = true;
    for ch in cleaned.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_owned()
}

fn token_overlap(a: &str, b: &str) -> f64 {
    let sa: HashSet<&str> = a.split_whitespace().collect();
    let sb: HashSet<&str> = b.split_whitespace().collect();
    if sa.is_empty() || sb.is_empty() {
        return 0.0;
    }
    let inter = sa.intersection(&sb).count() as f64;
    let denom = sa.len().max(sb.len()) as f64;
    inter / denom
}

/// Score how closely two tracks match across music services (0..=100; >= 64 is a strong match).
pub fn score_track_match(
    artist_a: &str,
    title_a: &str,
    dur_a: u64,
    artist_b: &str,
    title_b: &str,
    dur_b: u64,
) -> i32 {
    let score_pair = |a1: &str, t1: &str, a2: &str, t2: &str| -> i32 {
        let na = normalize_text(a1);
        let nb = normalize_text(a2);
        let ta = normalize_text(t1);
        let tb = normalize_text(t2);
        if ta.is_empty() || tb.is_empty() {
            return 0;
        }
        let title_score = if ta == tb {
            60
        } else if ta.contains(&tb) || tb.contains(&ta) {
            48
        } else {
            (token_overlap(&ta, &tb) * 52.0) as i32
        };
        if title_score < 32 {
            return 0;
        }
        let primary_a = normalize_text(a1.split([',', '&', '×', ';']).next().unwrap_or(a1));
        let primary_b = normalize_text(a2.split([',', '&', '×', ';']).next().unwrap_or(a2));
        let artist_score = if na.is_empty() || nb.is_empty() {
            12
        } else if na == nb || (!primary_a.is_empty() && primary_a == primary_b) {
            32
        } else if na.contains(&nb)
            || nb.contains(&na)
            || (!primary_a.is_empty() && nb.contains(&primary_a))
            || (!primary_b.is_empty() && na.contains(&primary_b))
        {
            26
        } else {
            (token_overlap(&na, &nb) * 30.0) as i32
        };
        if artist_score < 10 {
            return 0;
        }
        let dur_bonus = if dur_a == 0 || dur_b == 0 {
            6
        } else {
            let diff = dur_a.abs_diff(dur_b);
            if diff <= 3 {
                10
            } else if diff <= 8 {
                6
            } else if diff <= 18 {
                0
            } else {
                -25
            }
        };
        (title_score + artist_score + dur_bonus).clamp(0, 100)
    };

    let mut best = score_pair(artist_a, title_a, artist_b, title_b);
    // SoundCloud & web uploaders frequently embed "Artist - Title" inside title_b
    for sep in [" - ", " — ", " – "] {
        if let Some((emb_a, emb_t)) = title_b.split_once(sep) {
            let s1 = score_pair(artist_a, title_a, emb_a, emb_t);
            let s2 = score_pair(artist_a, title_a, emb_t, emb_a);
            best = best.max(s1).max(s2);
        }
    }
    best
}

pub fn pick_best_match(
    artist: &str,
    title: &str,
    duration: u64,
    candidates: &[Value],
) -> Option<Value> {
    let mut best: Option<(i32, Value)> = None;
    for c in candidates {
        if c["url"].as_str().unwrap_or("").is_empty() && c["source"].as_str() != Some("spotify") {
            continue;
        }
        if c["isPreviewOnly"].as_bool() == Some(true) {
            continue;
        }
        let ca = c["artist"].as_str().unwrap_or("");
        let ct = c["title"].as_str().unwrap_or("");
        let cd = c["duration"].as_u64().unwrap_or(0);
        let sc = score_track_match(artist, title, duration, ca, ct, cd);
        if sc >= 68 {
            if best.as_ref().is_none_or(|(b, _)| sc > *b) {
                best = Some((sc, c.clone()));
            }
        }
    }
    best.map(|(_, v)| v)
}

pub async fn resolve_cross_source(
    a: &App,
    artist: &str,
    title: &str,
    duration: u64,
    exclude_source: &str,
) -> Option<(String, Value)> {
    let query = format!("{artist} {title}").trim().to_owned();
    if query.is_empty() {
        return None;
    }
    let (vk_token, ym_usable) = {
        let s = a.state.lock().await;
        let ym = &s["providers"]["yandex"];
        (
            s["vkToken"].as_str().unwrap_or("").to_owned(),
            !ym["token"].as_str().unwrap_or("").is_empty()
                && ym["hasPlus"].as_bool().unwrap_or(false),
        )
    };
    // Priority: VK -> Yandex Plus -> SoundCloud (anonymous OK) -> Public Web Audio -> YouTube Music
    if exclude_source != "vk" && !vk_token.is_empty() {
        if let Ok(Ok(items)) = tokio::time::timeout(
            Duration::from_secs(5),
            vk::search_raw(a, &vk_token, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                return Some(("vk".into(), m));
            }
        }
    }
    if exclude_source != "yandex" && ym_usable {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(5),
            yandex::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                return Some(("yandex".into(), m));
            }
        }
    }
    if exclude_source != "soundcloud" {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(4),
            soundcloud::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                return Some(("soundcloud".into(), m));
            }
        }
    }
    if let Some((url, referer)) = web_audio::resolve_audio(a, artist, title, duration).await {
        return Some((
            "web".into(),
            json!({
                "source": "web",
                "url": url,
                "referer": referer,
                "artist": artist,
                "title": title,
                "duration": duration
            }),
        ));
    }
    if exclude_source != "youtube" {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(5),
            youtube::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                return Some(("youtube".into(), m));
            }
        }
    }
    None
}

/// Transparently stream a full track by trying each available source in order until audio streams cleanly.
pub async fn stream_via_cross_source(
    a: &Shared,
    artist: &str,
    title: &str,
    duration: u64,
    exclude_source: &str,
    headers: &HeaderMap,
) -> Api<Response> {
    let query = format!("{artist} {title}").trim().to_owned();
    if query.is_empty() {
        return Err(bad("Не удалось загрузить трек"));
    }
    let (vk_token, ym_usable) = {
        let s = a.state.lock().await;
        let ym = &s["providers"]["yandex"];
        (
            s["vkToken"].as_str().unwrap_or("").to_owned(),
            !ym["token"].as_str().unwrap_or("").is_empty()
                && ym["hasPlus"].as_bool().unwrap_or(false),
        )
    };

    // 1. VK (fastest in RU, no VPN, huge Russian + global catalog)
    if exclude_source != "vk" && !vk_token.is_empty() {
        if let Ok(Ok(items)) = tokio::time::timeout(
            Duration::from_secs(5),
            vk::search_raw(a, &vk_token, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                let raw = m["rawUrl"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| m["url"].as_str())
                    .unwrap_or("");
                if !raw.is_empty() {
                    if let Ok(resp) = media::proxy_url(raw, headers, false).await {
                        return Ok(resp);
                    }
                }
            }
        }
    }

    // 2. Yandex Music (ONLY when user has active Yandex Plus)
    if exclude_source != "yandex" && ym_usable {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(5),
            yandex::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                let tid = m["nativeId"].as_str().unwrap_or("");
                if !tid.is_empty() {
                    if let Ok(resp) = yandex::stream_direct(a, tid, headers).await {
                        return Ok(resp);
                    }
                }
            }
        }
    }

    // 3. SoundCloud (works even without any account!)
    if exclude_source != "soundcloud" {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(4),
            soundcloud::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                let tid = m["nativeId"].as_str().unwrap_or("");
                if !tid.is_empty() {
                    if let Ok(resp) = soundcloud::stream_direct(a, tid, headers).await {
                        return Ok(resp);
                    }
                }
            }
        }
    }

    // 4. Public Internet Audio (zero accounts, zero VPN required!)
    if let Ok(resp) = web_audio::stream_match(a, artist, title, duration, headers).await {
        return Ok(resp);
    }

    // 5. YouTube Music (public InnerTube, works when VPN active or outside restricted regions)
    if exclude_source != "youtube" {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(5),
            youtube::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                let vid = m["nativeId"].as_str().unwrap_or("");
                if !vid.is_empty() {
                    if let Ok((cdn, mime, ua)) = youtube::resolve_audio_url(a, vid).await {
                        let mut hdrs = headers.clone();
                        if let Ok(v) = ua.parse() {
                            hdrs.insert("x-ruztune-ua", v);
                        }
                        if let Ok(resp) =
                            media::proxy_url_with_mime(&cdn, &hdrs, false, Some(&mime)).await
                        {
                            return Ok(resp);
                        }
                    }
                }
            }
        }
    }

    Err(bad("Не удалось загрузить трек"))
}

/// Download raw audio bytes transparently across available sources (including zero-account public internet).
pub async fn download_bytes_via_cross_source(
    a: &App,
    artist: &str,
    title: &str,
    duration: u64,
    exclude_source: &str,
) -> Api<(Vec<u8>, &'static str)> {
    let query = format!("{artist} {title}").trim().to_owned();
    if query.is_empty() {
        return Err(bad("Не удалось скачать трек"));
    }
    let (vk_token, ym_usable) = {
        let s = a.state.lock().await;
        let ym = &s["providers"]["yandex"];
        (
            s["vkToken"].as_str().unwrap_or("").to_owned(),
            !ym["token"].as_str().unwrap_or("").is_empty()
                && ym["hasPlus"].as_bool().unwrap_or(false),
        )
    };

    if exclude_source != "vk" && !vk_token.is_empty() {
        if let Ok(Ok(items)) = tokio::time::timeout(
            Duration::from_secs(5),
            vk::search_raw(a, &vk_token, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                let raw = m["rawUrl"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| m["url"].as_str())
                    .unwrap_or("");
                if !raw.is_empty() {
                    if let Ok(bytes) = media::fetch_download_url(raw).await {
                        return Ok((bytes, "audio/mpeg"));
                    }
                }
            }
        }
    }

    if exclude_source != "yandex" && ym_usable {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(5),
            yandex::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                let tid = m["nativeId"].as_str().unwrap_or("");
                if !tid.is_empty() {
                    if let Ok(bytes) = yandex::fetch_direct_bytes(a, tid).await {
                        return Ok((bytes, "audio/mpeg"));
                    }
                }
            }
        }
    }

    if exclude_source != "soundcloud" {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(4),
            soundcloud::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                let tid = m["nativeId"].as_str().unwrap_or("");
                if !tid.is_empty() {
                    if let Ok(bytes) = soundcloud::fetch_direct_bytes(a, tid).await {
                        let ct = if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
                            "audio/mp4"
                        } else {
                            "audio/mpeg"
                        };
                        return Ok((bytes, ct));
                    }
                }
            }
        }
    }

    if let Ok(bytes) = web_audio::fetch_bytes_match(a, artist, title, duration).await {
        let ct = if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
            "audio/mp4"
        } else {
            "audio/mpeg"
        };
        return Ok((bytes, ct));
    }

    if exclude_source != "youtube" {
        if let Ok(items) = tokio::time::timeout(
            Duration::from_secs(5),
            youtube::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                let vid = m["nativeId"].as_str().unwrap_or("");
                if !vid.is_empty() {
                    if let Ok((cdn, mime, ua)) = youtube::resolve_audio_url(a, vid).await {
                        let mut hdrs = HeaderMap::new();
                        if let Ok(v) = ua.parse() {
                            hdrs.insert("x-ruztune-ua", v);
                        }
                        if let Ok(res) = media::fetch_remote_url(&cdn, &hdrs).await {
                            if res.status().is_success() {
                                if let Ok(bytes) = media::read_bounded(res).await {
                                    let ct = if mime.contains("mp4") {
                                        "audio/mp4"
                                    } else {
                                        "audio/mpeg"
                                    };
                                    return Ok((bytes, ct));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Err(bad("Не удалось скачать трек"))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct UnifiedSearchReq {
    pub query: String,
    pub q: String,
    pub sources: Vec<String>,
    pub token: String,
}

fn humanize_provider_error(provider: &str, raw: &str) -> String {
    let low = raw.to_lowercase();
    if low.contains("authorization failed")
        || low.contains("invalid_token")
        || low.contains("401")
        || low.contains("expired")
    {
        return match provider {
            "vk" => "Сессия VK Музыки истекла — перезайдите в аккаунт в настройках".into(),
            "yandex" => "Сессия Яндекс Музыки истекла — перезайдите в аккаунт в настройках".into(),
            "spotify" => "Сессия Spotify истекла — перезайдите в аккаунт в настройках".into(),
            "youtube" => "Сессия YouTube Music истекла — перезайдите в аккаунт в настройках".into(),
            _ => "Сессия SoundCloud истекла — повторите вход в настройках".into(),
        };
    }
    if low.contains("too many requests") || low.contains("429") || low.contains("rate") {
        return "Слишком много запросов — попробуйте повторить через пару секунд".into();
    }
    if low.contains("dns")
        || low.contains("connect")
        || low.contains("timed out")
        || low.contains("timeout")
        || low.contains("tls")
        || low.contains("network")
    {
        return if matches!(provider, "spotify" | "soundcloud" | "youtube") {
            "Нет ответа от сервера (проверьте интернет или VPN)".into()
        } else {
            "Нет ответа от сервера (проверьте подключение к интернету)".into()
        };
    }
    if low.contains("access denied") || low.contains("permission") || low.contains("403") {
        return "Нет доступа к поиску на этом сервисе — попробуйте перезайти в аккаунт".into();
    }
    raw.trim().to_owned()
}

pub async fn unified_search(State(a): State<Shared>, Json(req): Json<UnifiedSearchReq>) -> Api {
    let q = if !req.query.trim().is_empty() {
        req.query.trim().to_owned()
    } else {
        req.q.trim().to_owned()
    };
    if q.is_empty() {
        return Ok(Json(json!({ "tracks": [], "bySource": {}, "errors": {} })));
    }
    let has_all = req.sources.is_empty()
        || req
            .sources
            .iter()
            .any(|s| s.eq_ignore_ascii_case("all"));
    let wanted: HashSet<String> = if has_all {
        ["vk", "yandex", "youtube", "soundcloud", "spotify"]
            .into_iter()
            .map(String::from)
            .collect()
    } else {
        req.sources.into_iter().map(|s| s.to_lowercase()).collect()
    };

    let (saved_vk_token, has_ym, has_sp, has_sc, has_yt) = {
        let s = a.state.lock().await;
        (
            s["vkToken"].as_str().unwrap_or("").to_owned(),
            !s["providers"]["yandex"]["token"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
            !s["providers"]["spotify"]["refreshToken"]
                .as_str()
                .unwrap_or("")
                .is_empty()
                || !s["providers"]["spotify"]["accessToken"]
                    .as_str()
                    .unwrap_or("")
                    .is_empty(),
            !s["providers"]["soundcloud"]["oauthToken"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
            !s["providers"]["youtube"]["sapisid"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
        )
    };
    let vk_token = if !saved_vk_token.is_empty() {
        saved_vk_token
    } else {
        req.token.trim().to_owned()
    };

    let q_ref = q.as_str();
    let vk_tok_ref = vk_token.as_str();

    let vk_fut = async {
        if !wanted.contains("vk") {
            return (vec![], None::<String>);
        }
        if vk_tok_ref.is_empty() {
            return (
                vec![],
                Some("Вы не вошли в аккаунт VK Музыки — войдите в настройках, чтобы искать треки ВКонтакте".into()),
            );
        }
        match tokio::time::timeout(Duration::from_secs(12), vk::search_raw(&a, vk_tok_ref, q_ref, 60)).await {
            Ok(Ok(list)) => (list, None),
            Ok(Err(e)) => (vec![], Some(humanize_provider_error("vk", &e.1))),
            Err(_) => (vec![], Some("VK Музыка не ответила вовремя (превышено время ожидания)".into())),
        }
    };
    let ym_fut = async {
        if !wanted.contains("yandex") {
            return (vec![], None::<String>);
        }
        if !has_ym {
            return (
                vec![],
                Some("Вы не вошли в аккаунт Яндекс Музыки — войдите в настройках".into()),
            );
        }
        match tokio::time::timeout(Duration::from_secs(12), yandex::search_checked(&a, q_ref, 35)).await {
            Ok(Ok(list)) => (list, None),
            Ok(Err(msg)) => (vec![], Some(humanize_provider_error("yandex", &msg))),
            Err(_) => (vec![], Some("Яндекс Музыка не ответила вовремя (превышено время ожидания)".into())),
        }
    };
    let sc_fut = async {
        if !wanted.contains("soundcloud") {
            return (vec![], None::<String>);
        }
        match tokio::time::timeout(Duration::from_secs(12), soundcloud::search_checked(&a, q_ref, 35)).await {
            Ok(Ok(list)) => (list, None),
            Ok(Err(msg)) => (vec![], Some(humanize_provider_error("soundcloud", &msg))),
            Err(_) => (vec![], Some("SoundCloud не ответил вовремя (проверьте интернет или VPN)".into())),
        }
    };
    let sp_fut = async {
        if !wanted.contains("spotify") {
            return (vec![], None::<String>);
        }
        if !has_sp {
            return (
                vec![],
                Some("Вы не вошли в аккаунт Spotify — войдите в настройках".into()),
            );
        }
        match tokio::time::timeout(Duration::from_secs(12), spotify::search_checked(&a, q_ref, 35)).await {
            Ok(Ok(list)) => (list, None),
            Ok(Err(msg)) => (vec![], Some(humanize_provider_error("spotify", &msg))),
            Err(_) => (vec![], Some("Spotify не ответил вовремя (проверьте интернет или VPN)".into())),
        }
    };

    let yt_fut = async {
        if !wanted.contains("youtube") {
            return (vec![], None::<String>);
        }
        match tokio::time::timeout(Duration::from_secs(10), youtube::search_checked(&a, q_ref, 35)).await {
            Ok(Ok(list)) => (list, None),
            Ok(Err(msg)) => (vec![], Some(humanize_provider_error("youtube", &msg))),
            Err(_) => (vec![], Some("YouTube Music не ответил вовремя (проверьте интернет или VPN)".into())),
        }
    };

    let ((vk_res, vk_err), (ym_res, ym_err), (sc_res, sc_err), (sp_res, sp_err), (yt_res, yt_err)) =
        tokio::join!(vk_fut, ym_fut, sc_fut, sp_fut, yt_fut);

    let mut errors = serde_json::Map::new();
    if let Some(e) = vk_err {
        errors.insert("vk".into(), json!(e));
    }
    if let Some(e) = ym_err {
        errors.insert("yandex".into(), json!(e));
    }
    if let Some(e) = sc_err {
        errors.insert("soundcloud".into(), json!(e));
    }
    if let Some(e) = sp_err {
        errors.insert("spotify".into(), json!(e));
    }
    if let Some(e) = yt_err {
        errors.insert("youtube".into(), json!(e));
    }

    // Interleave top results smoothly across active sources so all providers appear near the top
    let lists = [&vk_res, &ym_res, &yt_res, &sp_res, &sc_res];
    let max_len = lists.iter().map(|l| l.len()).max().unwrap_or(0);
    let mut combined =
        Vec::with_capacity(vk_res.len() + ym_res.len() + yt_res.len() + sp_res.len() + sc_res.len());
    let mut seen_ids = HashSet::new();
    for i in 0..max_len {
        for list in &lists {
            if let Some(item) = list.get(i) {
                if seen_ids.insert(item["id"].clone()) {
                    combined.push(item.clone());
                }
            }
        }
    }

    Ok(Json(json!({
        "tracks": combined,
        "bySource": {
            "vk": vk_res.len(),
            "yandex": ym_res.len(),
            "youtube": yt_res.len(),
            "soundcloud": sc_res.len(),
            "spotify": sp_res.len(),
        },
        "errors": errors,
        "connected": {
            "vk": !vk_token.is_empty(),
            "yandex": has_ym,
            "youtube": has_yt,
            "soundcloud": has_sc,
            "spotify": has_sp,
        }
    })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SyncLikeReq {
    pub track: Value,
    pub liked: bool,
}

pub async fn sync_like(State(a): State<Shared>, Json(req): Json<SyncLikeReq>) -> Api {
    let artist = req.track["artist"].as_str().unwrap_or("").trim();
    let title = req.track["title"].as_str().unwrap_or("").trim();
    let duration = req.track["duration"].as_u64().unwrap_or(0);
    let origin = req.track["source"].as_str().unwrap_or("");
    if artist.is_empty() && title.is_empty() {
        return Ok(Json(json!({ "ok": true, "synced": [] })));
    }
    let query = format!("{artist} {title}").trim().to_owned();

    let (vk_token, has_ym, has_sc, has_sp, has_yt) = {
        let s = a.state.lock().await;
        (
            s["vkToken"].as_str().unwrap_or("").to_owned(),
            !s["providers"]["yandex"]["token"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
            !s["providers"]["soundcloud"]["oauthToken"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
            !s["providers"]["spotify"]["accessToken"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
            !s["providers"]["youtube"]["sapisid"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
        )
    };

    let vk_sync = async {
        if origin != "vk" && !vk_token.is_empty() {
            if let Ok(Ok(cands)) = tokio::time::timeout(
                Duration::from_secs(5),
                vk::search_raw(&a, &vk_token, &query, 8),
            )
            .await
            {
                if let Some(m) = pick_best_match(artist, title, duration, &cands) {
                    if let (Some(o), Some(id)) = (m["vkOwnerId"].as_i64(), m["vkAudioId"].as_i64()) {
                        if vk::modify_internal(&a, &vk_token, o, id, req.liked).await {
                            return Some("vk");
                        }
                    }
                }
            }
        }
        None
    };

    let ym_sync = async {
        if origin != "yandex" && has_ym {
            if let Ok(cands) = tokio::time::timeout(
                Duration::from_secs(5),
                yandex::search_internal(&a, &query, 8),
            )
            .await
            {
                if let Some(m) = pick_best_match(artist, title, duration, &cands) {
                    if let Some(tid) = m["nativeId"].as_str() {
                        if yandex::like_internal(&a, tid, req.liked).await {
                            return Some("yandex");
                        }
                    }
                }
            }
        }
        None
    };

    let sc_sync = async {
        if origin != "soundcloud" && has_sc {
            if let Ok(cands) = tokio::time::timeout(
                Duration::from_secs(5),
                soundcloud::search_internal(&a, &query, 8),
            )
            .await
            {
                if let Some(m) = pick_best_match(artist, title, duration, &cands) {
                    if let Some(tid) = m["nativeId"].as_str() {
                        if soundcloud::like_internal(&a, tid, req.liked).await {
                            return Some("soundcloud");
                        }
                    }
                }
            }
        }
        None
    };

    let sp_sync = async {
        if origin != "spotify" && has_sp {
            if let Ok(cands) = tokio::time::timeout(
                Duration::from_secs(5),
                spotify::search_internal(&a, &query, 8),
            )
            .await
            {
                if let Some(m) = pick_best_match(artist, title, duration, &cands) {
                    if let Some(tid) = m["nativeId"].as_str() {
                        if spotify::like_internal(&a, tid, req.liked).await {
                            return Some("spotify");
                        }
                    }
                }
            }
        }
        None
    };

    let yt_sync = async {
        if origin != "youtube" && has_yt {
            if let Ok(cands) = tokio::time::timeout(
                Duration::from_secs(5),
                youtube::search_internal(&a, &query, 8),
            )
            .await
            {
                if let Some(m) = pick_best_match(artist, title, duration, &cands) {
                    if let Some(vid) = m["nativeId"].as_str() {
                        if youtube::like_internal(&a, vid, req.liked).await {
                            return Some("youtube");
                        }
                    }
                }
            }
        }
        None
    };

    let (r_vk, r_ym, r_sc, r_sp, r_yt) = tokio::join!(vk_sync, ym_sync, sc_sync, sp_sync, yt_sync);
    let synced: Vec<&str> = [r_vk, r_ym, r_sc, r_sp, r_yt].into_iter().flatten().collect();
    Ok(Json(json!({ "ok": true, "synced": synced })))
}

/// Multi-source track resolution for Shared Folders v2.
pub async fn resolve_shared_tracks(a: &App, vk_token: &str, metas: &[Value]) -> Vec<Value> {
    if metas.is_empty() {
        return vec![];
    }
    let (has_ym, has_sp) = {
        let s = a.state.lock().await;
        (
            !s["providers"]["yandex"]["token"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
            !s["providers"]["spotify"]["accessToken"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
        )
    };

    // First batch-resolve VK tracks via VK if user has VK connected
    let vk_resolved = vk::resolve_tracks(a, vk_token, metas).await;
    let mut out = Vec::with_capacity(metas.len());

    for (idx, m) in metas.iter().enumerate() {
        let key = m["key"].as_str().unwrap_or("");
        let src = m["source"].as_str().unwrap_or("vk");
        let native_id = m["nativeId"].as_str().unwrap_or("");
        let artist = m["artist"].as_str().unwrap_or("");
        let title = m["title"].as_str().unwrap_or("");
        let album = m["album"].as_str().unwrap_or("Общая папка");
        let cover = m["cover"].clone();
        let duration = m["duration"].as_u64().unwrap_or(0);
        let added_by = m["addedBy"].clone();

        // 1. Direct native stream if viewer has the track's own source connected
        if src == "yandex" && has_ym && !native_id.is_empty() {
            out.push(json!({
                "id": format!("ym_{native_id}"),
                "sharedKey": key,
                "source": "yandex",
                "nativeId": native_id,
                "artist": artist,
                "title": title,
                "album": album,
                "cover": cover,
                "duration": duration,
                "url": format!(
                    "/api/yandex/stream?id={}&artist={}&title={}&duration={}",
                    library::encode(native_id),
                    library::encode(artist),
                    library::encode(title),
                    duration
                ),
                "canDownload": true,
                "addedBy": added_by,
            }));
            continue;
        }
        if src == "soundcloud" && !native_id.is_empty() {
            out.push(json!({
                "id": format!("sc_{native_id}"),
                "sharedKey": key,
                "source": "soundcloud",
                "nativeId": native_id,
                "artist": artist,
                "title": title,
                "album": album,
                "cover": cover,
                "duration": duration,
                "url": format!(
                    "/api/soundcloud/stream?id={}&artist={}&title={}&duration={}",
                    library::encode(native_id),
                    library::encode(artist),
                    library::encode(title),
                    duration
                ),
                "canDownload": true,
                "addedBy": added_by,
            }));
            continue;
        }
        if src == "youtube" && !native_id.is_empty() {
            out.push(json!({
                "id": format!("yt_{native_id}"),
                "sharedKey": key,
                "source": "youtube",
                "nativeId": native_id,
                "artist": artist,
                "title": title,
                "album": album,
                "cover": cover,
                "duration": duration,
                "url": format!(
                    "/api/youtube/stream?id={}&artist={}&title={}&duration={}",
                    library::encode(native_id),
                    library::encode(artist),
                    library::encode(title),
                    duration
                ),
                "canDownload": true,
                "addedBy": added_by,
            }));
            continue;
        }
        if src == "spotify" && has_sp && !native_id.is_empty() {
            out.push(json!({
                "id": format!("sp_{native_id}"),
                "sharedKey": key,
                "source": "spotify",
                "nativeId": native_id,
                "artist": artist,
                "title": title,
                "album": album,
                "cover": cover,
                "duration": duration,
                "url": format!(
                    "/api/spotify/stream?id={}&artist={}&title={}&duration={}",
                    library::encode(native_id),
                    library::encode(artist),
                    library::encode(title),
                    duration
                ),
                "canDownload": false,
                "addedBy": added_by,
            }));
            continue;
        }

        // 2. If VK batch resolved a playable URL, use it!
        if let Some(vr) = vk_resolved.get(idx) {
            if !vr["url"].as_str().unwrap_or("").is_empty() {
                out.push(vr.clone());
                continue;
            }
        }

        // 3. Cross-source fallback if viewer has another provider connected (limit to first 25 unresolved)
        if idx < 25 {
            if let Some((_, mut matched)) = resolve_cross_source(a, artist, title, duration, "").await
            {
                matched["sharedKey"] = json!(key);
                matched["addedBy"] = added_by;
                out.push(matched);
                continue;
            }
        }

        if let Some(vr) = vk_resolved.get(idx) {
            out.push(vr.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_matches_tracks_across_sources() {
        assert_eq!(
            normalize_text("DVRST (feat. Игорь Скляр) - [Explicit]"),
            "dvrst"
        );
        let strong = score_track_match(
            "DVRST, Игорь Скляр",
            "Komarovo (DVRST Phonk Remix)",
            145,
            "DVRST",
            "Komarovo (DVRST Phonk Remix) [Explicit]",
            147,
        );
        assert!(strong >= 75, "expected strong match, got {strong}");

        let mismatch = score_track_match(
            "DVRST",
            "Komarovo",
            145,
            "Kino",
            "Группа крови",
            280,
        );
        assert!(mismatch < 40, "expected mismatch, got {mismatch}");
    }
}
