pub mod soundcloud;
pub mod spotify;
pub mod spotify_stream;
pub mod yandex;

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
        .replace('ё', "е");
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

/// Score how closely two tracks match across music services (0..=100; >= 68 is a strong match).
pub fn score_track_match(
    artist_a: &str,
    title_a: &str,
    dur_a: u64,
    artist_b: &str,
    title_b: &str,
    dur_b: u64,
) -> i32 {
    let na = normalize_text(artist_a);
    let nb = normalize_text(artist_b);
    let ta = normalize_text(title_a);
    let tb = normalize_text(title_b);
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
    let artist_score = if na.is_empty() || nb.is_empty() {
        12
    } else if na == nb {
        32
    } else if na.contains(&nb) || nb.contains(&na) {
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
    let (vk_token, ym_connected) = {
        let s = a.state.lock().await;
        (
            s["vkToken"].as_str().unwrap_or("").to_owned(),
            !s["providers"]["yandex"]["token"]
                .as_str()
                .unwrap_or("")
                .is_empty(),
        )
    };
    // Priority: VK -> Yandex Music -> SoundCloud (public or authenticated)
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
    if exclude_source != "yandex" && ym_connected {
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
            Duration::from_secs(5),
            soundcloud::search_internal(a, &query, 10),
        )
        .await
        {
            if let Some(m) = pick_best_match(artist, title, duration, &items) {
                return Some(("soundcloud".into(), m));
            }
        }
    }
    None
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct UnifiedSearchReq {
    #[serde(alias = "q")]
    pub query: String,
    pub sources: Vec<String>,
    pub token: String,
}

pub async fn unified_search(State(a): State<Shared>, Json(req): Json<UnifiedSearchReq>) -> Api {
    let q = req.query.trim();
    if q.is_empty() {
        return Ok(Json(json!({ "tracks": [], "bySource": {} })));
    }
    let wanted: HashSet<String> = if req.sources.is_empty() {
        ["vk", "yandex", "soundcloud", "spotify"]
            .into_iter()
            .map(String::from)
            .collect()
    } else {
        req.sources.into_iter().map(|s| s.to_lowercase()).collect()
    };

    let (saved_vk_token, has_ym, has_sp) = {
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
        )
    };
    let vk_token = if !saved_vk_token.is_empty() {
        saved_vk_token
    } else {
        req.token.trim().to_owned()
    };

    let vk_fut = async {
        if wanted.contains("vk") && !vk_token.is_empty() {
            tokio::time::timeout(Duration::from_secs(10), vk::search_raw(&a, &vk_token, q, 60))
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default()
        } else {
            vec![]
        }
    };
    let ym_fut = async {
        if wanted.contains("yandex") && has_ym {
            tokio::time::timeout(Duration::from_secs(10), yandex::search_internal(&a, q, 35))
                .await
                .unwrap_or_default()
        } else {
            vec![]
        }
    };
    let sc_fut = async {
        if wanted.contains("soundcloud") {
            tokio::time::timeout(
                Duration::from_secs(10),
                soundcloud::search_internal(&a, q, 35),
            )
            .await
            .unwrap_or_default()
        } else {
            vec![]
        }
    };
    let sp_fut = async {
        if wanted.contains("spotify") && has_sp {
            tokio::time::timeout(Duration::from_secs(10), spotify::search_internal(&a, q, 35))
                .await
                .unwrap_or_default()
        } else {
            vec![]
        }
    };

    let (vk_res, ym_res, sc_res, sp_res) = tokio::join!(vk_fut, ym_fut, sc_fut, sp_fut);

    // Interleave top results smoothly across active sources so all providers appear near the top
    let lists = [&vk_res, &ym_res, &sp_res, &sc_res];
    let max_len = lists.iter().map(|l| l.len()).max().unwrap_or(0);
    let mut combined = Vec::with_capacity(vk_res.len() + ym_res.len() + sp_res.len() + sc_res.len());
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
            "soundcloud": sc_res.len(),
            "spotify": sp_res.len(),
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

    let (vk_token, has_ym, has_sc, has_sp) = {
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

    let (r_vk, r_ym, r_sc, r_sp) = tokio::join!(vk_sync, ym_sync, sc_sync, sp_sync);
    let synced: Vec<&str> = [r_vk, r_ym, r_sc, r_sp].into_iter().flatten().collect();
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
                "url": format!("/api/yandex/stream?id={}", library::encode(native_id)),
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
                "url": format!("/api/soundcloud/stream?id={}", library::encode(native_id)),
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
