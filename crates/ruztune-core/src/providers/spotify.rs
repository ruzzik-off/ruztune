use super::super::*;
use axum::response::Html;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use sha2::{Digest as Sha2Digest, Sha256};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

pub const SP_API: &str = "https://api.spotify.com/v1";
pub const SP_ACCOUNTS: &str = "https://accounts.spotify.com";
/// Official Spotify desktop public PKCE Client ID (supports local loopback redirect).
pub const SP_CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
const SP_SCOPES: &str = "user-read-private user-library-read user-library-modify playlist-read-private playlist-read-collaborative playlist-modify-public playlist-modify-private streaming";

#[derive(Clone, Debug)]
pub struct SpotifyPkceSession {
    pub state: String,
    pub verifier: String,
    pub redirect_uri: String,
    pub status: String,
    pub error: Option<String>,
    pub expires_at: Instant,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn generate_pkce() -> (String, String, String) {
    let verifier = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(hasher.finalize());
    let state = uuid::Uuid::new_v4().simple().to_string();
    (verifier, challenge, state)
}

pub async fn auth_start(State(a): State<Shared>) -> Api {
    let (verifier, challenge, st) = generate_pkce();
    let redirect_uri = format!("http://127.0.0.1:{}/login", a.bound_port);
    let auth_url = format!(
        "{SP_ACCOUNTS}/authorize?client_id={SP_CLIENT_ID}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={challenge}&state={st}&scope={}",
        library::encode(&redirect_uri),
        library::encode(SP_SCOPES)
    );
    *a.sp_auth.lock().await = Some(SpotifyPkceSession {
        state: st,
        verifier,
        redirect_uri,
        status: "waiting".into(),
        error: None,
        expires_at: Instant::now() + Duration::from_secs(600),
    });
    a.bridge.open_provider_login("spotify", &auth_url);
    Ok(Json(json!({ "ok": true, "authUrl": auth_url })))
}

#[derive(Deserialize, Default)]
pub struct CallbackQuery {
    #[serde(default)]
    code: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    error: String,
}

fn callback_html(ok_flag: bool, msg: &str) -> Html<String> {
    let color = if ok_flag { "#a3e635" } else { "#f87171" };
    let script = if ok_flag {
        "<script>setTimeout(function(){try{window.close();}catch(e){}},650);</script>"
    } else {
        ""
    };
    Html(format!(
        "<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\"><title>RuzTune • Spotify</title>\
         <style>body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#0a0b0d;color:#fff;font-family:-apple-system,BlinkMacSystemFont,Inter,sans-serif;text-align:center;padding:24px}}\
         .card{{max-width:380px;padding:28px;border-radius:22px;background:#131619;border:1px solid rgba(255,255,255,.12)}}\
         h2{{margin:0 0 10px;color:{color};font-size:20px}}p{{margin:0;color:#9ba3af;font-size:14px;line-height:1.5}}</style></head>\
         <body><div class=\"card\"><h2>{}</h2><p>{msg}</p></div>{script}</body></html>",
        if ok_flag { "Spotify подключён" } else { "Ошибка входа" }
    ))
}

pub async fn auth_callback(State(a): State<Shared>, Query(q): Query<CallbackQuery>) -> Html<String> {
    let session = { a.sp_auth.lock().await.clone() };
    let Some(s) = session else {
        return callback_html(false, "Сессия входа не найдена. Попробуйте снова в RuzTune.");
    };
    if !q.error.is_empty() {
        if let Some(guard) = a.sp_auth.lock().await.as_mut() {
            guard.status = "error".into();
            guard.error = Some("Вход в Spotify отменён.".into());
        }
        return callback_html(false, "Вход в Spotify отменён. Можете закрыть вкладку.");
    }
    if q.state != s.state || q.code.is_empty() {
        if let Some(guard) = a.sp_auth.lock().await.as_mut() {
            guard.status = "error".into();
            guard.error = Some("Некорректный ответ авторизации Spotify.".into());
        }
        return callback_html(false, "Не удалось проверить сессию. Повторите вход в RuzTune.");
    }

    let token_res = a
        .client
        .post(format!("{SP_ACCOUNTS}/api/token"))
        .form(&[
            ("client_id", SP_CLIENT_ID),
            ("grant_type", "authorization_code"),
            ("code", q.code.as_str()),
            ("redirect_uri", s.redirect_uri.as_str()),
            ("code_verifier", s.verifier.as_str()),
        ])
        .send()
        .await;

    let Ok(res) = token_res else {
        if let Some(guard) = a.sp_auth.lock().await.as_mut() {
            guard.status = "error".into();
            guard.error = Some("Не удалось связаться со Spotify (проверьте сеть/VPN).".into());
        }
        return callback_html(false, "Не удалось связаться со Spotify.");
    };
    let val = res.json::<Value>().await.unwrap_or_else(|_| json!({}));
    let Some(access) = val["access_token"].as_str().filter(|t| !t.is_empty()) else {
        let err_msg = val["error_description"]
            .as_str()
            .unwrap_or("Spotify отклонил авторизацию.");
        if let Some(guard) = a.sp_auth.lock().await.as_mut() {
            guard.status = "error".into();
            guard.error = Some(err_msg.to_owned());
        }
        return callback_html(false, err_msg);
    };
    let refresh = val["refresh_token"].as_str().unwrap_or("").to_owned();
    let expires_in = val["expires_in"].as_u64().unwrap_or(3600);
    let expires_at = unix_now() + expires_in;

    let _ = a
        .update(|st| {
            if !st["providers"].is_object() {
                st["providers"] = json!({});
            }
            if !st["providers"]["spotify"].is_object() {
                st["providers"]["spotify"] = json!({});
            }
            st["providers"]["spotify"]["accessToken"] = json!(access);
            if !refresh.is_empty() {
                st["providers"]["spotify"]["refreshToken"] = json!(refresh);
            }
            st["providers"]["spotify"]["expiresAt"] = json!(expires_at);
        })
        .await;

    if let Some(guard) = a.sp_auth.lock().await.as_mut() {
        guard.status = "authorized".into();
        guard.error = None;
    }
    callback_html(
        true,
        "Вход выполнен успешно! Вернитесь в приложение RuzTune.",
    )
}

pub async fn auth_poll(State(a): State<Shared>) -> Api {
    let guard = a.sp_auth.lock().await;
    let Some(s) = guard.as_ref() else {
        return Ok(Json(json!({ "status": "idle" })));
    };
    if s.status == "waiting" && Instant::now() >= s.expires_at {
        return Ok(Json(json!({
            "status": "expired",
            "message": "Время ожидания входа в Spotify истекло."
        })));
    }
    Ok(Json(json!({
        "status": s.status,
        "message": s.error
    })))
}

pub async fn auth_cancel(State(a): State<Shared>) -> Api {
    *a.sp_auth.lock().await = None;
    Ok(ok())
}

pub async fn get_valid_access_token(a: &App) -> Api<(String, String)> {
    let (access, refresh, expires_at, product) = {
        let s = a.state.lock().await;
        let sp = &s["providers"]["spotify"];
        (
            sp["accessToken"].as_str().unwrap_or("").to_owned(),
            sp["refreshToken"].as_str().unwrap_or("").to_owned(),
            sp["expiresAt"].as_u64().unwrap_or(0),
            sp["product"].as_str().unwrap_or("free").to_owned(),
        )
    };
    if access.is_empty() {
        return Err(bad("Сначала войдите в аккаунт Spotify"));
    }
    if expires_at > 0 && unix_now() + 120 < expires_at {
        return Ok((access, product));
    }
    if refresh.is_empty() {
        return Ok((access, product));
    }
    if let Ok(res) = a
        .client
        .post(format!("{SP_ACCOUNTS}/api/token"))
        .form(&[
            ("client_id", SP_CLIENT_ID),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh.as_str()),
        ])
        .send()
        .await
    {
        if res.status().is_success() {
            if let Ok(val) = res.json::<Value>().await {
                if let Some(new_access) = val["access_token"].as_str().filter(|t| !t.is_empty()) {
                    let new_refresh = val["refresh_token"]
                        .as_str()
                        .filter(|t| !t.is_empty())
                        .unwrap_or(&refresh)
                        .to_owned();
                    let new_exp = unix_now() + val["expires_in"].as_u64().unwrap_or(3600);
                    let _ = a
                        .update(|st| {
                            st["providers"]["spotify"]["accessToken"] = json!(new_access);
                            st["providers"]["spotify"]["refreshToken"] = json!(new_refresh);
                            st["providers"]["spotify"]["expiresAt"] = json!(new_exp);
                        })
                        .await;
                    return Ok((new_access.to_owned(), product));
                }
            }
        }
    }
    Ok((access, product))
}

async fn sp_get(a: &App, token: &str, path: &str, query: &[(&str, String)]) -> Api<Value> {
    let url = if path.starts_with("https://") {
        path.to_owned()
    } else {
        format!("{SP_API}{path}")
    };
    let res = a
        .client
        .get(url)
        .bearer_auth(token)
        .query(query)
        .send()
        .await?;
    let status = res.status();
    let val = res.json::<Value>().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let msg = val["error"]["message"]
            .as_str()
            .unwrap_or("Ошибка Spotify");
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

fn normalize_track(t: &Value) -> Option<Value> {
    let id = t["id"].as_str().filter(|s| !s.is_empty())?;
    let title = t["name"].as_str().unwrap_or("").trim();
    if title.is_empty() {
        return None;
    }
    let artist = t["artists"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Spotify".into());
    let album = t["album"]["name"].as_str().unwrap_or("Spotify");
    let cover = t["album"]["images"]
        .as_array()
        .and_then(|imgs| {
            imgs.iter()
                .find(|i| i["width"].as_u64().unwrap_or(0) <= 400)
                .or_else(|| imgs.first())
                .and_then(|i| i["url"].as_str())
        })
        .map(Value::from)
        .unwrap_or(Value::Null);
    let duration = t["duration_ms"].as_u64().unwrap_or(0) / 1000;
    let preview = t["preview_url"].as_str().unwrap_or("");
    let url = format!(
        "/api/spotify/stream?id={}&artist={}&title={}&duration={}&preview={}",
        library::encode(id),
        library::encode(&artist),
        library::encode(title),
        duration,
        library::encode(preview)
    );
    Some(json!({
        "id": format!("sp_{id}"),
        "source": "spotify",
        "nativeId": id,
        "artist": artist,
        "title": title,
        "album": album,
        "cover": cover,
        "duration": duration,
        "url": url,
        "rawUrl": preview,
        "canDownload": false,
        "isPreviewOnly": false
    }))
}

static SP_LIB_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<(String, Instant, Vec<Value>)>>> =
    std::sync::OnceLock::new();

fn sp_lib_cache() -> &'static std::sync::Mutex<Option<(String, Instant, Vec<Value>)>> {
    SP_LIB_CACHE.get_or_init(|| std::sync::Mutex::new(None))
}

pub async fn is_connected(a: &App) -> bool {
    let s = a.state.lock().await;
    let sp = &s["providers"]["spotify"];
    !sp["refreshToken"].as_str().unwrap_or("").is_empty()
        || !sp["accessToken"].as_str().unwrap_or("").is_empty()
}

pub async fn library_cached(a: &App) -> Vec<Value> {
    let Ok((tok, _)) = get_valid_access_token(a).await else {
        return vec![];
    };
    if let Ok(guard) = sp_lib_cache().lock() {
        if let Some((cached_tok, ts, list)) = guard.as_ref() {
            if cached_tok == &tok && ts.elapsed() < Duration::from_secs(300) {
                return list.clone();
            }
        }
    }
    let mut tracks = Vec::new();
    let mut next_url = format!("{SP_API}/me/tracks?limit=50&offset=0");
    for _ in 0..6 {
        let Ok(page) = sp_get(a, &tok, &next_url, &[]).await else {
            break;
        };
        if let Some(items) = page["items"].as_array() {
            for item in items {
                if let Some(t) = item.get("track").and_then(normalize_track) {
                    tracks.push(t);
                }
            }
        }
        match page["next"].as_str().filter(|s| !s.is_empty()) {
            Some(n) => next_url = n.to_owned(),
            None => break,
        }
    }
    if !tracks.is_empty() {
        if let Ok(mut guard) = sp_lib_cache().lock() {
            *guard = Some((tok, Instant::now(), tracks.clone()));
        }
    }
    tracks
}

pub async fn connect(State(a): State<Shared>) -> Api {
    let (tok, _) = get_valid_access_token(&a).await?;
    let me = sp_get(&a, &tok, "/me", &[]).await?;
    let uid = me["id"]
        .as_str()
        .ok_or_else(|| bad("Не удалось получить профиль Spotify"))?
        .to_owned();
    let display_name = me["display_name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&uid)
        .to_owned();
    let avatar = me["images"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|img| img["url"].as_str())
        .map(String::from);
    let product = me["product"].as_str().unwrap_or("free").to_lowercase();

    let user = json!({
        "id": uid,
        "name": display_name,
        "displayName": display_name,
        "avatar": avatar,
        "product": product,
        "isPremium": product == "premium"
    });

    let _ = a
        .update(|st| {
            if !st["providers"].is_object() {
                st["providers"] = json!({});
            }
            if !st["providers"]["spotify"].is_object() {
                st["providers"]["spotify"] = json!({});
            }
            st["providers"]["spotify"]["userId"] = json!(uid);
            st["providers"]["spotify"]["displayName"] = json!(display_name);
            st["providers"]["spotify"]["avatar"] = json!(avatar);
            st["providers"]["spotify"]["product"] = json!(product);
        })
        .await?;

    let mut tracks = Vec::new();
    let mut total_count = 0u64;
    let mut next_url = format!("{SP_API}/me/tracks?limit=50&offset=0");
    for _ in 0..20 {
        let Ok(page) = sp_get(&a, &tok, &next_url, &[]).await else {
            break;
        };
        if total_count == 0 {
            total_count = page["total"].as_u64().unwrap_or(0);
        }
        if let Some(items) = page["items"].as_array() {
            for item in items {
                if let Some(t) = item.get("track").and_then(normalize_track) {
                    tracks.push(t);
                }
            }
        }
        match page["next"].as_str().filter(|s| !s.is_empty()) {
            Some(n) => next_url = n.to_owned(),
            None => break,
        }
    }
    if !tracks.is_empty() {
        if let Ok(mut guard) = sp_lib_cache().lock() {
            *guard = Some((tok.clone(), Instant::now(), tracks.clone()));
        }
    }

    let mut playlists: Vec<Value> = Vec::new();
    let mut pl_next = format!("{SP_API}/me/playlists?limit=50&offset=0");
    for _ in 0..2 {
        let Ok(page) = sp_get(&a, &tok, &pl_next, &[]).await else {
            break;
        };
        if let Some(items) = page["items"].as_array() {
            for p in items {
                let Some(pid) = p["id"].as_str() else {
                    continue;
                };
                let title = p["name"].as_str().unwrap_or("Плейлист").to_owned();
                let count = p["tracks"]["total"].as_u64().unwrap_or(0);
                let cover = p["images"]
                    .as_array()
                    .and_then(|imgs| imgs.first())
                    .and_then(|i| i["url"].as_str())
                    .map(Value::from)
                    .unwrap_or(Value::Null);
                playlists.push(json!({
                    "id": format!("sppl_{pid}"),
                    "source": "spotify",
                    "nativeId": pid,
                    "spPlaylistId": pid,
                    "title": title,
                    "count": count,
                    "cover": cover
                }));
            }
        }
        match page["next"].as_str().filter(|s| !s.is_empty()) {
            Some(n) => pl_next = n.to_owned(),
            None => break,
        }
    }

    *a.sp_auth.lock().await = None;
    Ok(Json(json!({
        "ok": true,
        "user": user,
        "tracks": tracks,
        "totalCount": total_count.max(tracks.len() as u64),
        "playlists": playlists
    })))
}

pub async fn disconnect(State(a): State<Shared>) -> Api {
    *a.sp_auth.lock().await = None;
    if let Ok(mut guard) = sp_lib_cache().lock() {
        *guard = None;
    }
    if let Some(sess) = a.sp_session.lock().await.take() {
        sess.shutdown();
    }
    a.bridge.clear_provider_session("spotify");
    a.update(|s| {
        if let Some(obj) = s["providers"].as_object_mut() {
            obj.remove("spotify");
        }
    })
    .await
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SpPlReq {
    pub playlist_id: String,
}

pub async fn playlist_tracks(State(a): State<Shared>, Json(req): Json<SpPlReq>) -> Api {
    let (tok, _) = get_valid_access_token(&a).await?;
    let mut tracks: Vec<Value> = Vec::new();
    let mut next_url = format!("{SP_API}/playlists/{}/tracks?limit=100", req.playlist_id.trim());
    for _ in 0..5 {
        let Ok(res) = sp_get(&a, &tok, &next_url, &[]).await else {
            break;
        };
        if let Some(arr) = res["items"].as_array() {
            for item in arr {
                if let Some(t) = item.get("track").and_then(normalize_track) {
                    tracks.push(t);
                }
            }
        }
        match res["next"].as_str().filter(|s| !s.is_empty()) {
            Some(n) => next_url = n.to_owned(),
            None => break,
        }
    }
    Ok(Json(json!({ "ok": true, "tracks": tracks })))
}

async fn search_offset(a: &App, tok: &str, query: &str, limit: usize, offset: usize) -> Vec<Value> {
    let Ok(res) = sp_get(
        a,
        tok,
        "/search",
        &[
            ("q", query.to_owned()),
            ("type", "track".into()),
            ("limit", limit.min(50).to_string()),
            ("offset", offset.to_string()),
        ],
    )
    .await
    else {
        return vec![];
    };
    res["tracks"]["items"]
        .as_array()
        .map(|arr| arr.iter().filter_map(normalize_track).collect())
        .unwrap_or_default()
}

pub fn sp_genre_query(id: &str) -> &'static str {
    match id {
        "pop" => "genre:pop",
        "hiphop" => "genre:hip-hop",
        "rap" => "genre:russian-hip-hop OR genre:rap",
        "rock" => "genre:rock",
        "electronic" => "genre:electronic OR genre:edm",
        "indie" => "genre:indie",
        "lofi" => "genre:lo-fi OR genre:chillhop",
        "metal" => "genre:metal",
        "workout" => "genre:workout OR genre:edm",
        "road" => "genre:synth-pop OR genre:indie-rock",
        "focus" => "genre:ambient OR genre:piano",
        "evening" => "genre:chill OR genre:soul",
        "drive" => "genre:phonk OR genre:trap",
        "night" => "genre:synthwave OR genre:darkwave",
        _ => "genre:pop",
    }
}

pub async fn mix_pools_internal(a: &App, nonce: usize) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let Ok((tok, _)) = get_valid_access_token(a).await else {
        return (vec![], vec![], vec![]);
    };
    let lib = library_cached(a).await;
    let off = (nonce * 20) % 80;
    let seed_artist_1 = lib
        .get((nonce * 3) % lib.len().max(1))
        .and_then(|t| t["artist"].as_str())
        .and_then(|s| s.split([',', '&']).next())
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let seed_artist_2 = lib
        .get((nonce * 3 + 5) % lib.len().max(1))
        .and_then(|t| t["artist"].as_str())
        .and_then(|s| s.split([',', '&']).next())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.eq_ignore_ascii_case(&seed_artist_1))
        .unwrap_or_default();

    let (new_res, fresh_a, fresh_b, fresh_c) = tokio::join!(
        search_offset(a, &tok, "tag:new", 50, off),
        async {
            if !seed_artist_1.is_empty() {
                search_offset(a, &tok, &seed_artist_1, 50, (nonce * 10) % 40).await
            } else {
                search_offset(a, &tok, "genre:pop", 50, off).await
            }
        },
        async {
            if !seed_artist_2.is_empty() {
                search_offset(a, &tok, &seed_artist_2, 50, (nonce * 15) % 40).await
            } else {
                search_offset(a, &tok, "genre:hip-hop", 50, (off + 20) % 80).await
            }
        },
        search_offset(a, &tok, "year:2025-2026", 50, off)
    );

    let mut recs = Vec::new();
    let mut seen = HashSet::new();
    for t in fresh_a
        .into_iter()
        .chain(fresh_b.into_iter())
        .chain(fresh_c.iter().cloned())
    {
        if seen.insert(t["id"].clone()) {
            recs.push(t);
        }
    }
    let mut popular = Vec::new();
    let mut pseen = HashSet::new();
    for t in new_res.into_iter().chain(fresh_c.into_iter()) {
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
    let Ok((tok, _)) = get_valid_access_token(a).await else {
        return vec![];
    };
    let off1 = (nonce * 20) % 80;
    let off2 = (off1 + 40) % 100;
    let q = if kind == "similar" && !query.trim().is_empty() {
        query.trim().to_owned()
    } else {
        sp_genre_query(id).to_owned()
    };
    let (p1, p2) = tokio::join!(
        search_offset(a, &tok, &q, 50, off1),
        search_offset(a, &tok, &q, 50, off2)
    );
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for t in p1.into_iter().chain(p2.into_iter()) {
        if seen.insert(t["id"].clone()) {
            out.push(t);
        }
    }
    out
}

pub async fn search_checked(a: &App, query: &str, limit: usize) -> Result<Vec<Value>, String> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    let (tok, _) = get_valid_access_token(a).await.map_err(|e| e.1)?;
    let res = sp_get(
        a,
        &tok,
        "/search",
        &[
            ("q", query.trim().to_owned()),
            ("type", "track".into()),
            ("limit", limit.min(50).to_string()),
        ],
    )
    .await
    .map_err(|e| e.1)?;
    Ok(res["tracks"]["items"]
        .as_array()
        .map(|arr| arr.iter().filter_map(normalize_track).take(limit).collect())
        .unwrap_or_default())
}

pub async fn search_internal(a: &App, query: &str, limit: usize) -> Vec<Value> {
    search_checked(a, query, limit).await.unwrap_or_default()
}

async fn find_artist_match(a: &App, tok: &str, name: &str) -> Option<Value> {
    let q = [
        ("q", name.trim().to_owned()),
        ("type", "artist".into()),
        ("limit", "6".into()),
    ];
    let res = sp_get(a, tok, "/search", &q).await.ok()?;
    let items = res["artists"]["items"].as_array()?;
    let mut best: Option<(i32, Value)> = None;
    for item in items {
        let cname = item["name"].as_str().unwrap_or("");
        let sc = crate::artist::artist_match_score(name, cname);
        if sc >= 75 && best.as_ref().is_none_or(|(b, _)| sc > *b) {
            best = Some((sc, item.clone()));
        }
    }
    best.map(|(_, v)| v)
}

pub async fn fetch_artist_avatar(a: &App, name: &str) -> Option<String> {
    let (tok, _) = get_valid_access_token(a).await.ok()?;
    let art = find_artist_match(a, &tok, name).await?;
    art["images"]
        .as_array()
        .and_then(|imgs| {
            imgs.iter()
                .find(|i| i["width"].as_u64().unwrap_or(0) <= 350)
                .or_else(|| imgs.first())
                .and_then(|i| i["url"].as_str())
        })
        .map(str::to_owned)
}

pub async fn fetch_artist_page(a: &App, name: &str, known_id: &str) -> Option<Value> {
    let (tok, _) = get_valid_access_token(a).await.ok()?;
    let art = if !known_id.trim().is_empty() {
        let path = format!("/artists/{}", known_id.trim());
        sp_get(a, &tok, &path, &[]).await.ok()?
    } else {
        find_artist_match(a, &tok, name).await?
    };
    let aid = art["id"].as_str()?.to_owned();
    let artist_name = art["name"].as_str().unwrap_or(name).trim().to_owned();
    let imgs = art["images"].as_array();
    let banner = imgs
        .and_then(|arr| arr.first())
        .and_then(|i| i["url"].as_str())
        .map(Value::from)
        .unwrap_or(Value::Null);
    let avatar = imgs
        .and_then(|arr| {
            arr.iter()
                .find(|i| i["width"].as_u64().unwrap_or(0) <= 450)
                .or_else(|| arr.first())
                .and_then(|i| i["url"].as_str())
        })
        .map(Value::from)
        .unwrap_or_else(|| banner.clone());
    let primary_genre = art["genres"]
        .as_array()
        .and_then(|g| g.first())
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();

    let top_path = format!("/artists/{aid}/top-tracks");
    let alb_path = format!("/artists/{aid}/albums");
    let rel_path = format!("/artists/{aid}/related-artists");
    let alb_q = [
        (
            "include_groups",
            "album,single,appears_on,compilation".to_owned(),
        ),
        ("limit", "50".to_owned()),
    ];
    let (top_res, alb_res, rel_res) = tokio::join!(
        sp_get(a, &tok, &top_path, &[]),
        sp_get(a, &tok, &alb_path, &alb_q),
        sp_get(a, &tok, &rel_path, &[])
    );

    let popular_tracks: Vec<Value> = top_res
        .ok()
        .and_then(|v| v["tracks"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(normalize_track)
        .take(25)
        .collect();

    let mut releases: Vec<Value> = Vec::new();
    let mut compilations: Vec<Value> = Vec::new();
    let mut appears_on: Vec<Value> = Vec::new();
    let mut seen_rel = HashSet::new();

    if let Ok(albs) = alb_res {
        if let Some(items) = albs["items"].as_array() {
            for alb in items {
                let Some(rid) = alb["id"].as_str() else {
                    continue;
                };
                let rtitle = alb["name"].as_str().unwrap_or("").trim();
                if rtitle.is_empty() {
                    continue;
                }
                let dedup_key = format!(
                    "{}|{}",
                    alb["album_group"].as_str().unwrap_or(""),
                    rtitle.to_lowercase()
                );
                if !seen_rel.insert(dedup_key) {
                    continue;
                }
                let rartists = alb["artists"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x["name"].as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_else(|| artist_name.clone());
                let rcover = alb["images"]
                    .as_array()
                    .and_then(|arr| {
                        arr.iter()
                            .find(|i| i["width"].as_u64().unwrap_or(0) <= 400)
                            .or_else(|| arr.first())
                            .and_then(|i| i["url"].as_str())
                    })
                    .map(Value::from)
                    .unwrap_or(Value::Null);
                let rdate = alb["release_date"].as_str().unwrap_or("").to_owned();
                let year = rdate
                    .get(0..4)
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let tc = alb["total_tracks"].as_u64().unwrap_or(0);
                let grp = alb["album_group"].as_str().unwrap_or("");
                let atype = alb["album_type"].as_str().unwrap_or("");
                let kind = if grp == "compilation" || atype == "compilation" {
                    "compilation"
                } else if atype == "single" && tc > 2 {
                    "ep"
                } else if atype == "single" {
                    "single"
                } else {
                    "album"
                };
                let entry = json!({
                    "id": rid,
                    "source": "spotify",
                    "title": rtitle,
                    "artist": rartists,
                    "cover": rcover,
                    "year": year,
                    "releaseDate": rdate,
                    "trackCount": tc,
                    "kind": kind
                });
                match grp {
                    "compilation" => compilations.push(entry),
                    "appears_on" => appears_on.push(entry),
                    _ => releases.push(entry),
                }
            }
        }
    }
    releases.sort_by(|a, b| {
        b["releaseDate"]
            .as_str()
            .unwrap_or("")
            .cmp(a["releaseDate"].as_str().unwrap_or(""))
    });
    let latest_release = releases.first().cloned().unwrap_or(Value::Null);

    let mut similar_artists: Vec<Value> = rel_res
        .ok()
        .and_then(|v| v["artists"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|sa| {
            let sid = sa["id"].as_str()?.to_owned();
            let sname = sa["name"].as_str()?.trim().to_owned();
            if sname.is_empty() || sid == aid {
                return None;
            }
            let sav = sa["images"]
                .as_array()
                .and_then(|arr| {
                    arr.iter()
                        .find(|i| i["width"].as_u64().unwrap_or(0) <= 350)
                        .or_else(|| arr.first())
                        .and_then(|i| i["url"].as_str())
                })
                .map(Value::from)
                .unwrap_or(Value::Null);
            Some(json!({
                "id": sid,
                "name": sname,
                "avatar": sav,
                "source": "spotify"
            }))
        })
        .take(18)
        .collect();

    if similar_artists.is_empty() && !primary_genre.is_empty() {
        let gq = [
            ("q", format!("genre:\"{primary_genre}\"")),
            ("type", "artist".into()),
            ("limit", "14".into()),
        ];
        if let Ok(gv) = sp_get(a, &tok, "/search", &gq).await {
            if let Some(items) = gv["artists"]["items"].as_array() {
                for sa in items {
                    if let (Some(sid), Some(sname)) = (sa["id"].as_str(), sa["name"].as_str()) {
                        if sid == aid || sname.eq_ignore_ascii_case(&artist_name) {
                            continue;
                        }
                        let sav = sa["images"]
                            .as_array()
                            .and_then(|arr| arr.first())
                            .and_then(|i| i["url"].as_str())
                            .map(Value::from)
                            .unwrap_or(Value::Null);
                        similar_artists.push(json!({
                            "id": sid,
                            "name": sname,
                            "avatar": sav,
                            "source": "spotify"
                        }));
                    }
                }
            }
        }
    }

    Some(json!({
        "source": "spotify",
        "artist": {
            "id": aid,
            "name": artist_name,
            "avatar": avatar,
            "banner": banner,
            "followers": art["followers"]["total"].as_u64().unwrap_or(0),
            "trackCount": popular_tracks.len() as u64
        },
        "popularTracks": popular_tracks,
        "latestRelease": latest_release,
        "releases": releases,
        "compilations": compilations,
        "appearsOn": appears_on,
        "similarArtists": similar_artists
    }))
}

pub async fn fetch_release_tracks(a: &App, release_id: &str) -> Api<Vec<Value>> {
    let (tok, _) = get_valid_access_token(a).await?;
    let alb = sp_get(a, &tok, &format!("/albums/{}", release_id.trim()), &[]).await?;
    let alb_name = alb["name"].as_str().unwrap_or("Spotify").to_owned();
    let alb_images = alb["images"].clone();
    let mut tracks = Vec::new();
    if let Some(items) = alb["tracks"]["items"].as_array() {
        for item in items {
            let mut full = item.clone();
            full["album"] = json!({
                "name": alb_name.as_str(),
                "images": alb_images.clone()
            });
            if let Some(t) = normalize_track(&full) {
                tracks.push(t);
            }
        }
    }
    Ok(tracks)
}

pub async fn like_internal(a: &App, track_id: &str, liked: bool) -> bool {
    let Ok((tok, _)) = get_valid_access_token(a).await else {
        return false;
    };
    let clean = track_id.trim();
    if clean.is_empty() {
        return false;
    }
    let url = format!("{SP_API}/me/tracks");
    let req = if liked {
        a.client.put(&url)
    } else {
        a.client.delete(&url)
    };
    req.bearer_auth(&tok)
        .query(&[("ids", clean)])
        .send()
        .await
        .is_ok_and(|r| r.status().is_success())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SpTrackReq {
    pub track_id: String,
}

pub async fn modify_like(
    State(a): State<Shared>,
    Path(action): Path<String>,
    Json(req): Json<SpTrackReq>,
) -> Api {
    let liked = match action.as_str() {
        "add" => true,
        "delete" | "remove" => false,
        _ => return Err(bad("Unknown action")),
    };
    if !like_internal(&a, &req.track_id, liked).await {
        return Err(bad("Не удалось обновить библиотеку Spotify"));
    }
    Ok(ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_s256_pkce() {
        let (v, c, st) = generate_pkce();
        assert_eq!(v.len(), 64);
        assert_eq!(c.len(), 43);
        assert!(!c.contains('='));
        assert!(!st.is_empty());
    }
}
