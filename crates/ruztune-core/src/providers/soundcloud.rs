use super::super::*;
use std::collections::{HashMap, HashSet};

pub const SC_API: &str = "https://api-v2.soundcloud.com";
pub const SC_WEB: &str = "https://soundcloud.com";
pub const SC_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";

static SC_CLIENT_ID: std::sync::OnceLock<std::sync::Mutex<Option<(String, String, Instant)>>> =
    std::sync::OnceLock::new();

#[derive(Clone)]
struct ScCachedStream {
    url: String,
    expires_at: Instant,
}

static SC_STREAM_CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, ScCachedStream>>> =
    std::sync::OnceLock::new();

fn sc_stream_cache() -> &'static std::sync::Mutex<HashMap<String, ScCachedStream>> {
    SC_STREAM_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// Extract SoundCloud public web `client_id` from a JS asset bundle.
pub fn extract_client_id_from_js(js: &str) -> Option<String> {
    for needle in ["client_id:\"", "client_id=\"", "client_id:'", "client_id="] {
        let mut rest = js;
        while let Some((_, tail)) = rest.split_once(needle) {
            let candidate: String = tail
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if (20..=48).contains(&candidate.len()) {
                return Some(candidate);
            }
            rest = tail;
        }
    }
    None
}

fn extract_asset_script_urls(html: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = html;
    while let Some((_, tail)) = rest.split_once("https://a-v2.sndcdn.com/assets/") {
        let end = tail
            .find(['"', '\'', ' ', '>', '<'])
            .unwrap_or(tail.len());
        let file = &tail[..end];
        if file.ends_with(".js") {
            urls.push(format!("https://a-v2.sndcdn.com/assets/{file}"));
        }
        rest = &tail[end..];
    }
    urls
}

fn extract_app_version(html: &str) -> String {
    if let Some((_, tail)) = html.split_once("__sc_version") {
        if let Some((_, after_q)) = tail.split_once('"') {
            if let Some((ver, _)) = after_q.split_once('"') {
                let clean = ver.trim();
                if !clean.is_empty() && clean.len() <= 24 {
                    return clean.to_owned();
                }
            }
        }
    }
    "1798453537".to_owned()
}

pub async fn get_client_info(a: &App, force_refresh: bool) -> Api<(String, String)> {
    let cache = SC_CLIENT_ID.get_or_init(|| std::sync::Mutex::new(None));
    let now = Instant::now();
    if !force_refresh {
        if let Ok(guard) = cache.lock() {
            if let Some((cid, app_ver, ts)) = guard.as_ref() {
                if now.duration_since(*ts) < Duration::from_secs(12 * 3600) {
                    return Ok((cid.clone(), app_ver.clone()));
                }
            }
        }
    }
    let html = a
        .client
        .get(SC_WEB)
        .header(header::USER_AGENT, SC_UA)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let app_ver = extract_app_version(&html);
    let mut scripts = extract_asset_script_urls(&html);
    scripts.reverse();
    for script_url in scripts.into_iter().take(6) {
        if let Ok(res) = a
            .client
            .get(&script_url)
            .header(header::USER_AGENT, SC_UA)
            .send()
            .await
        {
            if let Ok(js) = res.text().await {
                if let Some(cid) = extract_client_id_from_js(&js) {
                    if let Ok(mut guard) = cache.lock() {
                        *guard = Some((cid.clone(), app_ver.clone(), Instant::now()));
                    }
                    return Ok((cid, app_ver));
                }
            }
        }
    }
    Err(bad("Не удалось инициализировать SoundCloud"))
}

pub async fn get_client_id(a: &App, force_refresh: bool) -> Api<String> {
    get_client_info(a, force_refresh).await.map(|(cid, _)| cid)
}

async fn get_saved_oauth(a: &App) -> (String, i64) {
    let s = a.state.lock().await;
    let sc = &s["providers"]["soundcloud"];
    (
        sc["oauthToken"].as_str().unwrap_or("").to_owned(),
        sc["userId"].as_i64().unwrap_or(0),
    )
}

async fn sc_get(
    a: &App,
    path: &str,
    query: &[(&str, String)],
    oauth_token: Option<&str>,
) -> Api<Value> {
    for attempt in 0..2 {
        let cid = get_client_id(a, attempt == 1).await?;
        let mut req = a
            .client
            .get(format!("{SC_API}{path}"))
            .header(header::USER_AGENT, SC_UA)
            .header(header::ACCEPT, "application/json")
            .query(&[("client_id", cid.as_str())])
            .query(query);
        if let Some(tok) = oauth_token.filter(|t| !t.is_empty()) {
            req = req.header(header::AUTHORIZATION, format!("OAuth {tok}"));
        }
        let res = req.send().await?;
        if res.status() == StatusCode::UNAUTHORIZED && attempt == 0 {
            continue;
        }
        let status = res.status();
        let val = res.json::<Value>().await.unwrap_or_else(|_| json!({}));
        if !status.is_success() {
            return Err(Error(
                if status.is_client_error() {
                    status
                } else {
                    StatusCode::BAD_GATEWAY
                },
                "Ошибка SoundCloud".into(),
            ));
        }
        return Ok(val);
    }
    Err(bad("Ошибка авторизации SoundCloud"))
}

fn cover_from_track(t: &Value) -> Value {
    let raw = t["artwork_url"]
        .as_str()
        .or_else(|| t["user"]["avatar_url"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match raw {
        Some(u) => json!(u.replace("-large.", "-t500x500.")),
        None => Value::Null,
    }
}

fn normalize_track(t: &Value) -> Option<Value> {
    let id = t["id"].as_i64()?;
    let title = t["title"].as_str().unwrap_or("").trim();
    if title.is_empty() {
        return None;
    }
    let artist = t["publisher_metadata"]["artist"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| t["user"]["username"].as_str())
        .unwrap_or("SoundCloud")
        .trim();
    let duration_ms = t["duration"].as_u64().unwrap_or(0);
    let policy = t["policy"].as_str().unwrap_or("");
    let streamable = t["streamable"].as_bool().unwrap_or(true) && policy != "BLOCK";
    let is_preview = policy == "SNIP";
    let transcodings = t["media"]["transcodings"].as_array();
    let has_transcodings = transcodings.is_some_and(|arr| !arr.is_empty());
    let has_progressive = transcodings.is_some_and(|arr| {
        arr.iter().any(|tr| {
            tr["format"]["protocol"].as_str() == Some("progressive")
                && tr["format"]["mime_type"]
                    .as_str()
                    .is_some_and(|m| m == "audio/mpeg" || m.starts_with("audio/mpeg;"))
        })
    });
    let playable = streamable && has_transcodings;
    let id_str = id.to_string();
    let dur_sec = duration_ms / 1000;
    // Always provide a stream route with metadata so Smart Audio Fallback plays full tracks
    // even if SoundCloud geo-blocks or restricts a track to a 30s Go+ snippet (SNIP)!
    let mut url = format!(
        "/api/soundcloud/stream?id={}&artist={}&title={}&duration={}",
        library::encode(&id_str),
        library::encode(artist),
        library::encode(title),
        dur_sec
    );
    if playable && !has_progressive {
        url.push_str("&hls=1");
    }
    if is_preview {
        url.push_str("&snip=1");
    }
    if !playable {
        url.push_str("&blocked=1");
    }
    Some(json!({
        "id": format!("sc_{id}"),
        "source": "soundcloud",
        "nativeId": id_str,
        "artist": artist,
        "title": title,
        "album": t["genre"].as_str().filter(|s| !s.is_empty()).unwrap_or("SoundCloud"),
        "cover": cover_from_track(t),
        "duration": dur_sec,
        "url": url,
        "rawUrl": "",
        "canDownload": true,
        "isPreviewOnly": false
    }))
}

pub async fn auth_login(State(a): State<Shared>) -> Api {
    let url = "https://soundcloud.com/signin";
    a.bridge.open_provider_login("soundcloud", url);
    Ok(Json(json!({ "ok": true, "url": url })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ScConnectReq {
    pub oauth_token: String,
}

static SC_LIB_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<(String, Instant, Vec<Value>)>>> =
    std::sync::OnceLock::new();

fn sc_lib_cache() -> &'static std::sync::Mutex<Option<(String, Instant, Vec<Value>)>> {
    SC_LIB_CACHE.get_or_init(|| std::sync::Mutex::new(None))
}

pub async fn is_connected(a: &App) -> bool {
    !get_saved_oauth(a).await.0.is_empty()
}

pub async fn library_cached(a: &App) -> Vec<Value> {
    let (tok, uid) = get_saved_oauth(a).await;
    if tok.is_empty() || uid <= 0 {
        return vec![];
    }
    if let Ok(guard) = sc_lib_cache().lock() {
        if let Some((cached_tok, ts, list)) = guard.as_ref() {
            if cached_tok == &tok && ts.elapsed() < Duration::from_secs(300) {
                return list.clone();
            }
        }
    }
    let path = format!("/users/{uid}/track_likes");
    let q = [("limit", "200".to_owned())];
    let mut list: Vec<Value> = sc_get(a, &path, &q, Some(&tok))
        .await
        .ok()
        .and_then(|v| v["collection"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| item.get("track").and_then(normalize_track))
        .collect();
    let (local_likes, local_unlikes) = {
        let s = a.state.lock().await;
        let sc = &s["providers"]["soundcloud"];
        let likes = sc["localLikes"].as_array().cloned().unwrap_or_default();
        let unlikes: HashSet<String> = sc["localUnlikes"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        (likes, unlikes)
    };
    if !local_unlikes.is_empty() {
        list.retain(|t| {
            let nid = t["nativeId"].as_str().unwrap_or("");
            !local_unlikes.contains(nid)
        });
    }
    let mut seen_ids: HashSet<Value> = list.iter().map(|t| t["id"].clone()).collect();
    for lt in local_likes.into_iter().rev() {
        let nid = lt["nativeId"].as_str().unwrap_or("");
        if !nid.is_empty() && !local_unlikes.contains(nid) && seen_ids.insert(lt["id"].clone()) {
            list.insert(0, lt);
        }
    }
    if !list.is_empty() {
        if let Ok(mut guard) = sc_lib_cache().lock() {
            *guard = Some((tok, Instant::now(), list.clone()));
        }
    }
    list
}

pub async fn connect(State(a): State<Shared>, Json(req): Json<ScConnectReq>) -> Api {
    let saved = get_saved_oauth(&a).await.0;
    let tok = if !req.oauth_token.trim().is_empty() {
        req.oauth_token.trim().to_owned()
    } else {
        saved
    };
    if tok.is_empty() {
        return Err(bad("Сначала войдите в аккаунт SoundCloud"));
    }
    let me = sc_get(&a, "/me", &[], Some(&tok)).await?;
    let uid = me["id"]
        .as_i64()
        .ok_or_else(|| bad("Не удалось загрузить профиль SoundCloud"))?;
    let username = me["full_name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| me["username"].as_str())
        .unwrap_or("SoundCloud")
        .trim()
        .to_owned();
    let avatar = me["avatar_url"].as_str().map(|s| s.replace("-large.", "-t200x200."));

    let user = json!({
        "id": uid,
        "name": username,
        "username": username,
        "avatar": avatar
    });

    let _ = a
        .update(|s| {
            if !s["providers"].is_object() {
                s["providers"] = json!({});
            }
            let prev_local_likes = s["providers"]["soundcloud"]["localLikes"].clone();
            let prev_local_unlikes = s["providers"]["soundcloud"]["localUnlikes"].clone();
            s["providers"]["soundcloud"] = json!({
                "oauthToken": tok,
                "userId": uid,
                "username": username,
                "avatar": avatar,
                "localLikes": if prev_local_likes.is_array() { prev_local_likes } else { json!([]) },
                "localUnlikes": if prev_local_unlikes.is_array() { prev_local_unlikes } else { json!([]) }
            });
        })
        .await?;

    let likes_path = format!("/users/{uid}/track_likes");
    let likes_q = [("limit", "200".to_owned())];
    let pls_path = format!("/users/{uid}/playlists_without_albums");
    let pls_q = [("limit", "100".to_owned())];
    let (likes_res, pls_res) = tokio::join!(
        sc_get(&a, &likes_path, &likes_q, Some(&tok)),
        sc_get(&a, &pls_path, &pls_q, Some(&tok))
    );

    let mut tracks: Vec<Value> = Vec::new();
    let mut seen_t = HashSet::new();
    let mut next_href: Option<String> = None;
    if let Ok(first_page) = likes_res {
        if let Some(arr) = first_page["collection"].as_array() {
            for item in arr {
                if let Some(t) = item.get("track").and_then(normalize_track) {
                    if seen_t.insert(t["id"].clone()) {
                        tracks.push(t);
                    }
                }
            }
        }
        next_href = first_page["next_href"]
            .as_str()
            .filter(|s| s.starts_with(SC_API))
            .map(str::to_owned);
    }
    // Follow SoundCloud cursor pagination up to 5 pages (up to ~1,000 liked tracks)
    if let Ok(cid) = get_client_id(&a, false).await {
        for _ in 0..4 {
            let Some(href) = next_href.take() else {
                break;
            };
            let url_with_cid = if href.contains("client_id=") {
                href
            } else if href.contains('?') {
                format!("{href}&client_id={cid}")
            } else {
                format!("{href}?client_id={cid}")
            };
            let Ok(res) = a
                .client
                .get(&url_with_cid)
                .header(header::USER_AGENT, SC_UA)
                .header(header::AUTHORIZATION, format!("OAuth {tok}"))
                .send()
                .await
            else {
                break;
            };
            let Ok(page) = res.json::<Value>().await else {
                break;
            };
            let mut added = 0usize;
            if let Some(arr) = page["collection"].as_array() {
                for item in arr {
                    if let Some(t) = item.get("track").and_then(normalize_track) {
                        if seen_t.insert(t["id"].clone()) {
                            tracks.push(t);
                            added += 1;
                        }
                    }
                }
            }
            if added == 0 {
                break;
            }
            next_href = page["next_href"]
                .as_str()
                .filter(|s| s.starts_with(SC_API))
                .map(str::to_owned);
        }
    }
    // Merge locally persisted SoundCloud likes/unlikes so tracks added in RuzTune stay in the library reliably
    let (local_likes, local_unlikes) = {
        let s = a.state.lock().await;
        let sc = &s["providers"]["soundcloud"];
        let likes = sc["localLikes"].as_array().cloned().unwrap_or_default();
        let unlikes: HashSet<String> = sc["localUnlikes"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        (likes, unlikes)
    };
    if !local_unlikes.is_empty() {
        tracks.retain(|t| {
            let nid = t["nativeId"].as_str().unwrap_or("");
            !local_unlikes.contains(nid)
        });
    }
    for lt in local_likes.into_iter().rev() {
        let nid = lt["nativeId"].as_str().unwrap_or("");
        if !nid.is_empty() && !local_unlikes.contains(nid) && seen_t.insert(lt["id"].clone()) {
            tracks.insert(0, lt);
        }
    }
    if !tracks.is_empty() {
        if let Ok(mut guard) = sc_lib_cache().lock() {
            *guard = Some((tok.clone(), Instant::now(), tracks.clone()));
        }
    }

    let playlists: Vec<Value> = pls_res
        .ok()
        .and_then(|v| v["collection"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| {
            let pid = p["id"].as_i64()?;
            let title = p["title"].as_str().unwrap_or("Плейлист").to_owned();
            let count = p["track_count"].as_u64().unwrap_or(0);
            let cover = cover_from_track(&p);
            Some(json!({
                "id": format!("scpl_{pid}"),
                "source": "soundcloud",
                "nativeId": pid.to_string(),
                "scPlaylistId": pid,
                "title": title,
                "count": count,
                "cover": cover
            }))
        })
        .collect();

    Ok(Json(json!({
        "ok": true,
        "user": user,
        "tracks": tracks,
        "totalCount": tracks.len(),
        "playlists": playlists
    })))
}

pub async fn disconnect(State(a): State<Shared>) -> Api {
    if let Ok(mut guard) = sc_lib_cache().lock() {
        *guard = None;
    }
    a.bridge.clear_provider_session("soundcloud");
    a.update(|s| {
        if let Some(obj) = s["providers"].as_object_mut() {
            obj.remove("soundcloud");
        }
    })
    .await
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ScPlReq {
    pub playlist_id: Value,
}

pub async fn playlist_tracks(State(a): State<Shared>, Json(req): Json<ScPlReq>) -> Api {
    let pid = req
        .playlist_id
        .as_i64()
        .or_else(|| req.playlist_id.as_str()?.trim().parse().ok())
        .ok_or_else(|| bad("Некорректный ID плейлиста SoundCloud"))?;
    let (tok, _) = get_saved_oauth(&a).await;
    let pl = sc_get(
        &a,
        &format!("/playlists/{pid}"),
        &[],
        if tok.is_empty() { None } else { Some(&tok) },
    )
    .await?;
    let mut tracks = Vec::new();
    let mut stub_ids = Vec::new();
    if let Some(arr) = pl["tracks"].as_array() {
        for item in arr {
            if let Some(t) = normalize_track(item) {
                tracks.push(t);
            } else if let Some(id) = item["id"].as_i64() {
                stub_ids.push(id.to_string());
            }
        }
    }
    for chunk in stub_ids.chunks(50) {
        if let Ok(hydrated) = sc_get(
            &a,
            "/tracks",
            &[("ids", chunk.join(","))],
            if tok.is_empty() { None } else { Some(&tok) },
        )
        .await
        {
            if let Some(arr) = hydrated.as_array() {
                for item in arr {
                    if let Some(t) = normalize_track(item) {
                        tracks.push(t);
                    }
                }
            }
        }
    }
    Ok(Json(json!({ "ok": true, "tracks": tracks })))
}

pub async fn search_checked(a: &App, query: &str, limit: usize) -> Result<Vec<Value>, String> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    let (tok, _) = get_saved_oauth(a).await;
    let res = sc_get(
        a,
        "/search/tracks",
        &[
            ("q", query.trim().to_owned()),
            ("limit", limit.min(50).to_string()),
        ],
        if tok.is_empty() { None } else { Some(&tok) },
    )
    .await
    .map_err(|e| e.1)?;
    Ok(res["collection"]
        .as_array()
        .map(|arr| arr.iter().filter_map(normalize_track).take(limit).collect())
        .unwrap_or_default())
}

pub async fn search_internal(a: &App, query: &str, limit: usize) -> Vec<Value> {
    search_checked(a, query, limit).await.unwrap_or_default()
}

async fn find_user_match(a: &App, name: &str, auth: Option<&str>) -> Option<Value> {
    let q = [("q", name.trim().to_owned()), ("limit", "6".to_owned())];
    let res = sc_get(a, "/search/users", &q, auth).await.ok()?;
    let users = res["collection"].as_array()?;
    let mut best: Option<(i32, Value)> = None;
    for u in users {
        let uname = u["username"].as_str().unwrap_or("");
        let fname = u["full_name"].as_str().unwrap_or("");
        let sc = crate::artist::artist_match_score(name, uname)
            .max(crate::artist::artist_match_score(name, fname));
        if sc >= 75 && best.as_ref().is_none_or(|(b, _)| sc > *b) {
            best = Some((sc, u.clone()));
        }
    }
    best.map(|(_, u)| u)
}

pub async fn fetch_artist_avatar(a: &App, name: &str) -> Option<String> {
    let (tok, _) = get_saved_oauth(a).await;
    let auth = if tok.is_empty() { None } else { Some(tok.as_str()) };
    let u = find_user_match(a, name, auth).await?;
    u["avatar_url"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| s.replace("-large.", "-t200x200."))
}

pub async fn fetch_artist_page(a: &App, name: &str, known_id: &str) -> Option<Value> {
    let (tok, _) = get_saved_oauth(a).await;
    let auth = if tok.is_empty() { None } else { Some(tok.as_str()) };
    let user = if !known_id.trim().is_empty() {
        let path = format!("/users/{}", known_id.trim());
        sc_get(a, &path, &[], auth).await.ok()?
    } else {
        find_user_match(a, name, auth).await?
    };
    let uid = user["id"].as_i64()?;
    let artist_name = user["username"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| user["full_name"].as_str())
        .unwrap_or(name)
        .trim()
        .to_owned();
    let avatar = user["avatar_url"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| json!(s.replace("-large.", "-t500x500.")))
        .unwrap_or(Value::Null);
    let banner = user["visuals"]["visuals"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v["visual_url"].as_str())
        .filter(|s| !s.is_empty())
        .map(Value::from)
        .unwrap_or_else(|| avatar.clone());

    let top_path = format!("/users/{uid}/toptracks");
    let trk_path = format!("/users/{uid}/tracks");
    let alb_path = format!("/users/{uid}/albums");
    let pls_path = format!("/users/{uid}/playlists_without_albums");
    let q25 = [("limit", "25".to_owned())];
    let q20 = [("limit", "20".to_owned())];
    let (top_res, trk_res, alb_res, pls_res) = tokio::join!(
        sc_get(a, &top_path, &q25, auth),
        sc_get(a, &trk_path, &q25, auth),
        sc_get(a, &alb_path, &q20, auth),
        sc_get(a, &pls_path, &q20, auth)
    );

    let mut popular_tracks: Vec<Value> = Vec::new();
    let mut seen_t = HashSet::new();
    for res in [top_res, trk_res] {
        if let Ok(v) = res {
            if let Some(arr) = v["collection"].as_array() {
                for item in arr {
                    if let Some(t) = normalize_track(item) {
                        if seen_t.insert(t["id"].clone()) {
                            popular_tracks.push(t);
                        }
                    }
                }
            }
        }
    }
    popular_tracks.truncate(30);

    let map_sc_release = |p: &Value, default_kind: &str| -> Option<Value> {
        let pid = p["id"].as_i64()?;
        let title = p["title"].as_str().unwrap_or("").trim();
        if title.is_empty() {
            return None;
        }
        let year = p["created_at"]
            .as_str()
            .and_then(|s| s.get(0..4))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let tc = p["track_count"].as_u64().unwrap_or(0);
        let stype = p["set_type"].as_str().unwrap_or("").to_lowercase();
        let kind = if default_kind == "compilation" {
            "compilation"
        } else if stype == "ep" || (tc > 1 && tc <= 6) {
            "ep"
        } else if stype == "single" || tc <= 1 {
            "single"
        } else {
            "album"
        };
        Some(json!({
            "id": pid.to_string(),
            "source": "soundcloud",
            "title": title,
            "artist": p["user"]["username"].as_str().unwrap_or(&artist_name),
            "cover": cover_from_track(p),
            "year": year,
            "releaseDate": p["created_at"].as_str().unwrap_or(""),
            "trackCount": tc,
            "kind": kind
        }))
    };

    let mut releases: Vec<Value> = Vec::new();
    let mut compilations: Vec<Value> = Vec::new();
    if let Ok(v) = alb_res {
        if let Some(arr) = v["collection"].as_array() {
            for p in arr {
                if let Some(r) = map_sc_release(p, "album") {
                    releases.push(r);
                }
            }
        }
    }
    if let Ok(v) = pls_res {
        if let Some(arr) = v["collection"].as_array() {
            for p in arr {
                if let Some(r) = map_sc_release(p, "compilation") {
                    compilations.push(r);
                }
            }
        }
    }
    // Synthesize single releases from newest standalone tracks if SoundCloud user only uploads singles
    if releases.is_empty() {
        for t in popular_tracks.iter().take(12) {
            if let Some(nid) = t["nativeId"].as_str() {
                releases.push(json!({
                    "id": format!("track_{nid}"),
                    "source": "soundcloud",
                    "title": t["title"],
                    "artist": t["artist"],
                    "cover": t["cover"],
                    "year": 0,
                    "releaseDate": "",
                    "trackCount": 1,
                    "kind": "single"
                }));
            }
        }
    }
    let latest_release = releases.first().cloned().unwrap_or(Value::Null);

    let mut similar_artists: Vec<Value> = Vec::new();
    let mut seen_sa = HashSet::new();
    seen_sa.insert(artist_name.to_lowercase());
    if let Some(top_nid) = popular_tracks.first().and_then(|t| t["nativeId"].as_str()) {
        let rel_path = format!("/tracks/{top_nid}/related");
        let rq = [("limit", "25".to_owned())];
        if let Ok(rel_v) = sc_get(a, &rel_path, &rq, auth).await {
            if let Some(arr) = rel_v["collection"].as_array() {
                for tr in arr {
                    let u = &tr["user"];
                    if let (Some(suid), Some(sname)) = (u["id"].as_i64(), u["username"].as_str()) {
                        let sname = sname.trim();
                        if !sname.is_empty() && seen_sa.insert(sname.to_lowercase()) {
                            let sav = u["avatar_url"]
                                .as_str()
                                .map(|s| json!(s.replace("-large.", "-t200x200.")))
                                .unwrap_or(Value::Null);
                            similar_artists.push(json!({
                                "id": suid.to_string(),
                                "name": sname,
                                "avatar": sav,
                                "source": "soundcloud"
                            }));
                            if similar_artists.len() >= 15 {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    Some(json!({
        "source": "soundcloud",
        "artist": {
            "id": uid.to_string(),
            "name": artist_name,
            "avatar": avatar,
            "banner": banner,
            "followers": user["followers_count"].as_u64().unwrap_or(0),
            "trackCount": user["track_count"].as_u64().unwrap_or(popular_tracks.len() as u64)
        },
        "popularTracks": popular_tracks,
        "latestRelease": latest_release,
        "releases": releases,
        "compilations": compilations,
        "appearsOn": [],
        "similarArtists": similar_artists
    }))
}

pub async fn fetch_release_tracks(a: &App, release_id: &str) -> Api<Vec<Value>> {
    let clean = release_id.trim();
    let (tok, _) = get_saved_oauth(a).await;
    let auth = if tok.is_empty() { None } else { Some(tok.as_str()) };
    if let Some(tid) = clean.strip_prefix("track_") {
        let tr = sc_get(a, &format!("/tracks/{tid}"), &[], auth).await?;
        return Ok(normalize_track(&tr).into_iter().collect());
    }
    let pl = sc_get(a, &format!("/playlists/{clean}"), &[], auth).await?;
    let mut tracks = Vec::new();
    let mut stub_ids = Vec::new();
    if let Some(arr) = pl["tracks"].as_array() {
        for item in arr {
            if let Some(t) = normalize_track(item) {
                tracks.push(t);
            } else if let Some(id) = item["id"].as_i64() {
                stub_ids.push(id.to_string());
            }
        }
    }
    for chunk in stub_ids.chunks(50) {
        if let Ok(hydrated) = sc_get(a, "/tracks", &[("ids", chunk.join(","))], auth).await {
            if let Some(arr) = hydrated.as_array() {
                for item in arr {
                    if let Some(t) = normalize_track(item) {
                        tracks.push(t);
                    }
                }
            }
        }
    }
    Ok(tracks)
}

pub fn sc_genre_urn(id: &str) -> &'static str {
    match id {
        "pop" => "soundcloud:genres:pop",
        "hiphop" | "rap" => "soundcloud:genres:hiphoprap",
        "rock" => "soundcloud:genres:rock",
        "electronic" | "workout" => "soundcloud:genres:electronic",
        "indie" => "soundcloud:genres:indie",
        "lofi" | "focus" | "evening" => "soundcloud:genres:ambient",
        "metal" => "soundcloud:genres:metal",
        "drive" => "soundcloud:genres:trap",
        "night" => "soundcloud:genres:danceedm",
        "road" => "soundcloud:genres:alternativerock",
        _ => "soundcloud:genres:all-music",
    }
}

pub async fn charts_internal(a: &App, kind: &str, genre: &str, limit: usize) -> Vec<Value> {
    let (tok, _) = get_saved_oauth(a).await;
    let auth = if tok.is_empty() { None } else { Some(tok.as_str()) };
    let Ok(res) = sc_get(
        a,
        "/charts",
        &[
            ("kind", kind.to_owned()),
            ("genre", genre.to_owned()),
            ("limit", limit.min(80).to_string()),
        ],
        auth,
    )
    .await
    else {
        return vec![];
    };
    res["collection"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("track").and_then(normalize_track))
                .collect()
        })
        .unwrap_or_default()
}

pub async fn related_internal(a: &App, track_id: &str, limit: usize) -> Vec<Value> {
    let clean = track_id.trim();
    if clean.is_empty() {
        return vec![];
    }
    let (tok, _) = get_saved_oauth(a).await;
    let auth = if tok.is_empty() { None } else { Some(tok.as_str()) };
    let Ok(res) = sc_get(
        a,
        &format!("/tracks/{clean}/related"),
        &[("limit", limit.min(50).to_string())],
        auth,
    )
    .await
    else {
        return vec![];
    };
    res["collection"]
        .as_array()
        .map(|arr| arr.iter().filter_map(normalize_track).take(limit).collect())
        .unwrap_or_default()
}

pub async fn mix_pools_internal(a: &App, nonce: usize) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let lib = library_cached(a).await;
    let (trend, top) = tokio::join!(
        charts_internal(a, "trending", "soundcloud:genres:all-music", 60),
        charts_internal(a, "top", "soundcloud:genres:all-music", 60)
    );
    let mut recs = Vec::new();
    let mut seen = HashSet::new();
    if !lib.is_empty() {
        let len = lib.len();
        let seeds: Vec<String> = [0usize, 3, 7]
            .into_iter()
            .filter_map(|off| {
                lib[(nonce * 2 + off) % len]["nativeId"]
                    .as_str()
                    .map(str::to_owned)
            })
            .collect();
        let futs = seeds.iter().map(|sid| related_internal(a, sid, 40));
        for rel in futures_util::future::join_all(futs).await {
            for t in rel {
                if seen.insert(t["id"].clone()) {
                    recs.push(t);
                }
            }
        }
    }
    let mut popular = Vec::new();
    let mut pseen = HashSet::new();
    for t in trend.into_iter().chain(top.into_iter()) {
        if pseen.insert(t["id"].clone()) {
            popular.push(t);
        }
    }
    (recs, lib, popular)
}

pub async fn discover_internal(
    a: &App,
    kind: &str,
    id: &str,
    query: &str,
    nonce: usize,
) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if kind == "similar" {
        if let Some(first) = search_internal(a, query, 3).await.into_iter().next() {
            if let Some(nid) = first["nativeId"].as_str() {
                for t in related_internal(a, nid, 50).await {
                    if seen.insert(t["id"].clone()) {
                        out.push(t);
                    }
                }
            }
        }
        return out;
    }
    let urn = sc_genre_urn(id);
    let (tr, tp) = tokio::join!(
        charts_internal(a, "trending", urn, 50),
        charts_internal(a, "top", urn, 50)
    );
    for t in tr.into_iter().chain(tp.into_iter()) {
        if seen.insert(t["id"].clone()) {
            out.push(t);
        }
    }
    // Expand 1 rotated track from the genre chart through SoundCloud's related graph for even deeper freshness
    if let Some(seed_id) = out
        .get(nonce % out.len().max(1))
        .and_then(|t| t["nativeId"].as_str())
        .map(str::to_owned)
    {
        for t in related_internal(a, &seed_id, 40).await {
            if seen.insert(t["id"].clone()) {
                out.push(t);
            }
        }
    }
    if out.len() < 20 && !query.trim().is_empty() {
        for t in search_internal(a, query, 35).await {
            if seen.insert(t["id"].clone()) {
                out.push(t);
            }
        }
    }
    out
}

pub async fn charts(State(a): State<Shared>) -> Api {
    let dislikes = a.state.lock().await["dislikes"].clone();
    let tracks: Vec<Value> = charts_internal(&a, "trending", "soundcloud:genres:all-music", 40)
        .await
        .into_iter()
        .filter(|t| !crate::library::is_track_disliked(&dislikes, t))
        .collect();
    if !tracks.is_empty() {
        return Ok(Json(json!({ "ok": true, "tracks": tracks })));
    }
    let fallback: Vec<Value> = search_internal(&a, "phonk electronic remix 2026", 30)
        .await
        .into_iter()
        .filter(|t| !crate::library::is_track_disliked(&dislikes, t))
        .collect();
    Ok(Json(json!({ "ok": true, "tracks": fallback })))
}

pub async fn like_internal(a: &App, track_id: &str, liked: bool) -> bool {
    let clean_id = track_id.trim();
    if clean_id.is_empty() {
        return false;
    }
    let (tok, mut uid) = get_saved_oauth(a).await;
    if tok.is_empty() {
        return false;
    }
    if uid <= 0 {
        if let Ok(me) = sc_get(a, "/me", &[], Some(&tok)).await {
            if let Some(id) = me["id"].as_i64().filter(|&n| n > 0) {
                uid = id;
                let _ = a
                    .update(|s| {
                        if s["providers"]["soundcloud"].is_object() {
                            s["providers"]["soundcloud"]["userId"] = json!(id);
                        }
                    })
                    .await;
            }
        }
    }
    if uid <= 0 {
        return false;
    }

    for attempt in 0..2 {
        let Ok((cid, app_ver)) = get_client_info(a, attempt == 1).await else {
            break;
        };
        let v2_url = format!("{SC_API}/users/{uid}/track_likes/{clean_id}");
        for auth_scheme in ["OAuth", "Bearer"] {
            let auth_hdr = format!("{auth_scheme} {tok}");
            let req = if liked {
                a.client.put(&v2_url).body("")
            } else {
                a.client.delete(&v2_url)
            };
            if let Ok(res) = req
                .header(header::USER_AGENT, SC_UA)
                .header(header::ORIGIN, SC_WEB)
                .header(header::REFERER, format!("{SC_WEB}/"))
                .header(header::ACCEPT, "application/json, text/javascript, */*; q=0.01")
                .header(header::AUTHORIZATION, &auth_hdr)
                .query(&[
                    ("client_id", cid.as_str()),
                    ("app_version", app_ver.as_str()),
                    ("app_locale", "en"),
                ])
                .send()
                .await
            {
                if res.status().is_success() {
                    if let Ok(mut guard) = sc_lib_cache().lock() {
                        *guard = None;
                    }
                    return true;
                }
            }
        }
        // Secondary official SoundCloud endpoint (`POST/DELETE api.soundcloud.com/likes/tracks/{id}`)
        let v1_url = format!("https://api.soundcloud.com/likes/tracks/{clean_id}");
        let req1 = if liked {
            a.client.post(&v1_url).body("")
        } else {
            a.client.delete(&v1_url)
        };
        if let Ok(res) = req1
            .header(header::USER_AGENT, SC_UA)
            .header(header::ACCEPT, "application/json; charset=utf-8")
            .header(header::AUTHORIZATION, format!("OAuth {tok}"))
            .query(&[("client_id", cid.as_str())])
            .send()
            .await
        {
            if res.status().is_success() {
                if let Ok(mut guard) = sc_lib_cache().lock() {
                    *guard = None;
                }
                return true;
            }
        }
    }
    false
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ScTrackReq {
    pub track_id: String,
    pub track_meta: Option<Value>,
}

pub async fn modify_like(
    State(a): State<Shared>,
    Path(action): Path<String>,
    Json(req): Json<ScTrackReq>,
) -> Api {
    let liked = match action.as_str() {
        "add" => true,
        "delete" | "remove" => false,
        _ => return Err(bad("Unknown action")),
    };
    let clean_id = req.track_id.trim().to_owned();
    if clean_id.is_empty() {
        return Err(bad("Некорректный трек SoundCloud"));
    }
    let remote_ok = like_internal(&a, &clean_id, liked).await;
    // Persist into local SoundCloud library overlay so adding/removing tracks works reliably
    // even if SoundCloud's upstream WAF blocks a direct write from the user's region/IP.
    let mut track_val = req.track_meta;
    if liked && track_val.is_none() {
        let (tok, _) = get_saved_oauth(&a).await;
        let auth = if tok.is_empty() { None } else { Some(tok.as_str()) };
        if let Ok(raw) = sc_get(&a, &format!("/tracks/{clean_id}"), &[], auth).await {
            track_val = normalize_track(&raw);
        }
    }
    let _ = a
        .update(|s| {
            if !s["providers"].is_object() {
                s["providers"] = json!({});
            }
            if !s["providers"]["soundcloud"].is_object() {
                s["providers"]["soundcloud"] = json!({});
            }
            if !s["providers"]["soundcloud"]["localLikes"].is_array() {
                s["providers"]["soundcloud"]["localLikes"] = json!([]);
            }
            if !s["providers"]["soundcloud"]["localUnlikes"].is_array() {
                s["providers"]["soundcloud"]["localUnlikes"] = json!([]);
            }
            if liked {
                if let Some(unlikes) = s["providers"]["soundcloud"]["localUnlikes"].as_array_mut() {
                    unlikes.retain(|v| v.as_str() != Some(clean_id.as_str()));
                }
                if !remote_ok {
                    if let Some(t) = track_val.clone() {
                        if let Some(likes) = s["providers"]["soundcloud"]["localLikes"].as_array_mut() {
                            likes.retain(|v| v["nativeId"].as_str() != Some(clean_id.as_str()));
                            likes.insert(0, t);
                        }
                    }
                }
            } else {
                if let Some(likes) = s["providers"]["soundcloud"]["localLikes"].as_array_mut() {
                    likes.retain(|v| v["nativeId"].as_str() != Some(clean_id.as_str()));
                }
                if !remote_ok {
                    if let Some(unlikes) = s["providers"]["soundcloud"]["localUnlikes"].as_array_mut() {
                        if !unlikes.iter().any(|v| v.as_str() == Some(clean_id.as_str())) {
                            unlikes.push(json!(clean_id));
                        }
                    }
                }
            }
        })
        .await;
    if let Ok(mut guard) = sc_lib_cache().lock() {
        *guard = None;
    }
    Ok(Json(json!({ "ok": true, "syncedRemote": remote_ok })))
}

fn transcoding_priority(t: &Value) -> u8 {
    let proto = t["format"]["protocol"].as_str().unwrap_or("");
    let mime = t["format"]["mime_type"]
        .as_str()
        .unwrap_or("")
        .to_lowercase();
    let is_mp3 = mime == "audio/mpeg" || mime.starts_with("audio/mpeg;");
    let is_mp4 = mime.contains("audio/mp4") || mime.contains("mp4a");
    let is_dead_mpegurl = mime == "audio/mpegurl";
    let preset = t["preset"].as_str().unwrap_or("").to_lowercase();
    let is_hq = preset.contains("160") || preset.contains("256") || preset.contains("mp3");

    if proto == "progressive" && is_mp3 {
        0
    } else if proto == "hls" && is_mp3 {
        1
    } else if proto == "hls" && is_mp4 && is_hq {
        2
    } else if proto == "hls" && is_mp4 {
        3
    } else if proto == "progressive" && !is_dead_mpegurl {
        4
    } else if proto == "hls" && !is_dead_mpegurl && !mime.contains("ogg") {
        5
    } else if proto == "hls" && !is_dead_mpegurl {
        6
    } else {
        9
    }
}

fn pick_transcodings_ordered(transcodings: &[Value]) -> Vec<&Value> {
    let mut ranked: Vec<(u8, &Value)> = transcodings
        .iter()
        .filter(|t| t["url"].as_str().is_some_and(|u| u.starts_with("https://")))
        .map(|t| (transcoding_priority(t), t))
        .collect();
    ranked.sort_by_key(|(p, _)| *p);
    ranked.into_iter().map(|(_, t)| t).collect()
}

async fn resolve_cdn_url(a: &App, track_id: &str) -> Api<String> {
    let clean = track_id.trim();
    if clean.is_empty() {
        return Err(bad("Invalid SoundCloud track id"));
    }
    let now = Instant::now();
    if let Ok(map) = sc_stream_cache().lock() {
        if let Some(hit) = map.get(clean) {
            if now < hit.expires_at {
                return Ok(hit.url.clone());
            }
        }
    }
    let (tok, _) = get_saved_oauth(a).await;
    let auth = if tok.is_empty() { None } else { Some(tok.as_str()) };
    let track = sc_get(a, &format!("/tracks/{clean}"), &[], auth).await?;
    let transcodings = track["media"]["transcodings"]
        .as_array()
        .ok_or_else(|| bad("У трека SoundCloud нет аудиопотока"))?;

    let candidates = pick_transcodings_ordered(transcodings);
    if candidates.is_empty() {
        return Err(bad("Нет поддерживаемого аудиоформата SoundCloud"));
    }

    let track_auth = track["track_authorization"]
        .as_str()
        .filter(|s| !s.is_empty());
    let mut cid = get_client_id(a, false).await?;
    let mut refreshed_cid = false;
    let mut resolved_cdn: Option<String> = None;

    'outer: for cand in candidates {
        let Some(transcode_url) = cand["url"].as_str() else {
            continue;
        };
        for attempt in 0..2 {
            let mut req = a
                .client
                .get(transcode_url)
                .header(header::USER_AGENT, SC_UA)
                .query(&[("client_id", cid.as_str())]);
            if let Some(ta) = track_auth {
                req = req.query(&[("track_authorization", ta)]);
            }
            if let Some(t) = auth {
                req = req.header(header::AUTHORIZATION, format!("OAuth {t}"));
            }
            let Ok(res) = req.send().await else {
                break;
            };
            let st = res.status();
            if (st == StatusCode::UNAUTHORIZED || st == StatusCode::FORBIDDEN)
                && attempt == 0
                && !refreshed_cid
            {
                if let Ok(new_cid) = get_client_id(a, true).await {
                    cid = new_cid;
                    refreshed_cid = true;
                    continue;
                }
            }
            if !st.is_success() {
                break;
            }
            if let Ok(data) = res.json::<Value>().await {
                if let Some(cdn) = data["url"].as_str().filter(|u| u.starts_with("https://")) {
                    resolved_cdn = Some(cdn.to_owned());
                    break 'outer;
                }
            }
            break;
        }
    }

    let cdn = resolved_cdn.ok_or_else(|| bad("SoundCloud не вернул рабочий аудиопоток"))?;

    if let Ok(mut map) = sc_stream_cache().lock() {
        if map.len() > 128 {
            map.retain(|_, v| now < v.expires_at);
        }
        map.insert(
            clean.to_owned(),
            ScCachedStream {
                url: cdn.clone(),
                expires_at: Instant::now() + Duration::from_secs(180),
            },
        );
    }
    Ok(cdn)
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ScStreamQuery {
    pub id: String,
    pub artist: String,
    pub title: String,
    pub duration: u64,
    pub snip: u8,
    pub blocked: u8,
}

pub async fn stream_direct(a: &App, track_id: &str, headers: &HeaderMap) -> Api<Response> {
    let cdn = resolve_cdn_url(a, track_id).await?;
    let hint = if cdn.contains(".m3u8") || cdn.contains("/hls/") || cdn.contains("/playlist") {
        Some("application/vnd.apple.mpegurl")
    } else {
        None
    };
    let mut resp = media::proxy_url_with_mime(&cdn, headers, false, hint).await?;
    resp.headers_mut()
        .insert("x-ruztune-playback-via", "soundcloud".parse().unwrap());
    Ok(resp)
}

pub async fn fetch_direct_bytes(a: &App, track_id: &str) -> Api<Vec<u8>> {
    let cdn = resolve_cdn_url(a, track_id).await?;
    media::fetch_download_url(&cdn).await
}

pub async fn stream(
    State(a): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<ScStreamQuery>,
) -> Api<Response> {
    // For geo-blocked or 30s SoundCloud Go+ preview tracks, try full-track cross-source fallback first!
    if (q.blocked != 0 || q.snip != 0) && !q.title.trim().is_empty() {
        if let Ok(resp) = super::stream_via_cross_source(
            &a,
            &q.artist,
            &q.title,
            q.duration,
            "soundcloud",
            &headers,
        )
        .await
        {
            return Ok(resp);
        }
    }

    if let Ok(resp) = stream_direct(&a, &q.id, &headers).await {
        return Ok(resp);
    }

    // Universal Smart Fallback: if SoundCloud direct playback fails/blocked, stream full track from VK / Yandex / YouTube!
    if !q.title.trim().is_empty() {
        if let Ok(resp) = super::stream_via_cross_source(
            &a,
            &q.artist,
            &q.title,
            q.duration,
            "soundcloud",
            &headers,
        )
        .await
        {
            return Ok(resp);
        }
    }
    Err(bad("Не удалось воспроизвести трек SoundCloud"))
}

pub async fn fetch_download_bytes(
    a: &App,
    track_id: &str,
    artist: &str,
    title: &str,
    duration: u64,
) -> Api<Vec<u8>> {
    if let Ok(bytes) = fetch_direct_bytes(a, track_id).await {
        return Ok(bytes);
    }
    if !title.trim().is_empty() {
        if let Ok((bytes, _)) =
            super::download_bytes_via_cross_source(a, artist, title, duration, "soundcloud").await
        {
            return Ok(bytes);
        }
    }
    Err(bad("Не удалось скачать трек SoundCloud"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_client_id_from_bundle() {
        let js = r#"var a={foo:1,client_id:"AbCdEfGhIjKlMnOpQrStUvWxYz123456",bar:2};"#;
        assert_eq!(
            extract_client_id_from_js(js).as_deref(),
            Some("AbCdEfGhIjKlMnOpQrStUvWxYz123456")
        );
        let html = r#"<script src="https://a-v2.sndcdn.com/assets/50-abc123.js"></script>"#;
        assert_eq!(
            extract_asset_script_urls(html),
            vec!["https://a-v2.sndcdn.com/assets/50-abc123.js"]
        );
    }

    #[test]
    fn ranks_working_aac_hls_above_dead_audio_mpegurl() {
        let list = vec![
            json!({
                "url": "https://api-v2.soundcloud.com/media/dead/stream/hls",
                "preset": "mp3_0_1",
                "format": { "protocol": "hls", "mime_type": "audio/mpegurl" }
            }),
            json!({
                "url": "https://api-v2.soundcloud.com/media/aac96/stream/hls",
                "preset": "aac_96k",
                "format": { "protocol": "hls", "mime_type": "audio/mp4; codecs=\"mp4a.40.2\"" }
            }),
            json!({
                "url": "https://api-v2.soundcloud.com/media/aac160/stream/hls",
                "preset": "aac_160k",
                "format": { "protocol": "hls", "mime_type": "audio/mp4; codecs=\"mp4a.40.2\"" }
            }),
        ];
        let ordered = pick_transcodings_ordered(&list);
        assert_eq!(ordered[0]["preset"].as_str(), Some("aac_160k"));
        assert_eq!(ordered[1]["preset"].as_str(), Some("aac_96k"));
        assert_eq!(ordered[2]["format"]["mime_type"].as_str(), Some("audio/mpegurl"));
    }
}
