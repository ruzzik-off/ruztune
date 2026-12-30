use super::super::*;
use base64::{engine::general_purpose::{STANDARD, STANDARD_NO_PAD}, Engine as _};
use ctr::cipher::{KeyIvInit, StreamCipher, StreamCipherSeek};
use futures_util::StreamExt;
use hmac::{Hmac, Mac};
use md5::{Digest as Md5Digest, Md5};
use sha2::Sha256;
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;
type Aes128Ctr = ctr::Ctr128BE<aes::Aes128>;

pub const YM_API: &str = "https://api.music.yandex.net";
pub const YM_OAUTH_BASE: &str = "https://oauth.yandex.ru";
pub const YM_CLIENT_ID: &str = "23cabbbdc6cd418abb4b39c32c41195d";
pub const YM_CLIENT_SECRET: &str = "53bc75238f0c4d08a118e51fe9203300";
pub const YM_FILE_SECRET: &str = "p93jhgh689SBReK6ghtw62";
pub const YM_MD5_SALT: &str = "XGRlBW9FXlekgbPrRHuSiA";
pub const YM_UA: &str = "Yandex-Music-API";
pub const YM_CLIENT_HDR: &str = "YandexMusicAndroid/24023621";

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct YandexDeviceSession {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub expires_at: Instant,
}

#[derive(Clone, Debug)]
struct CachedStreamInfo {
    url: String,
    content_type: String,
    encraw_key: Option<[u8; 16]>,
    expires_at: Instant,
}

static YM_STREAM_CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, CachedStreamInfo>>> =
    std::sync::OnceLock::new();

fn ym_stream_cache() -> &'static std::sync::Mutex<HashMap<String, CachedStreamInfo>> {
    YM_STREAM_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn sign_file_info(
    ts: u64,
    track_id: &str,
    quality: &str,
    codecs: &str,
    transports: &str,
) -> String {
    let payload = format!(
        "{ts}{track_id}{quality}{}{transports}",
        codecs.replace(',', "")
    );
    let mut mac =
        HmacSha256::new_from_slice(YM_FILE_SECRET.as_bytes()).expect("valid HMAC key");
    mac.update(payload.as_bytes());
    let digest = mac.finalize().into_bytes();
    STANDARD_NO_PAD.encode(digest)
}

pub fn sign_download_md5(path: &str, s: &str) -> String {
    let trimmed = path.strip_prefix('/').unwrap_or(path);
    let mut hasher = Md5::new();
    hasher.update(YM_MD5_SALT.as_bytes());
    hasher.update(trimmed.as_bytes());
    hasher.update(s.as_bytes());
    let out = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for b in out {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub fn parse_hex_key16(hex_str: &str) -> Option<[u8; 16]> {
    let clean = hex_str.trim();
    if clean.len() != 32 {
        return None;
    }
    let mut key = [0u8; 16];
    for (i, slot) in key.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(key)
}

pub fn decrypt_encraw_slice(data: &[u8], key: &[u8; 16], byte_offset: u64) -> Vec<u8> {
    let iv = [0u8; 16];
    let mut cipher = Aes128Ctr::new(key.into(), &iv.into());
    cipher.seek(byte_offset);
    let mut out = data.to_vec();
    cipher.apply_keystream(&mut out);
    out
}

fn cover_url_sized(uri: Option<&str>, size: &str) -> Value {
    let Some(u) = uri.map(str::trim).filter(|s| !s.is_empty()) else {
        return Value::Null;
    };
    let clean = u.trim_start_matches("https://").trim_start_matches("http://");
    let sized = clean.replace("%%", size);
    json!(format!("https://{sized}"))
}

fn cover_url_from_uri(uri: Option<&str>) -> Value {
    cover_url_sized(uri, "400x400")
}

fn normalize_track(t: &Value) -> Option<Value> {
    let id_val = t.get("id")?;
    let id = if let Some(s) = id_val.as_str() {
        s.to_owned()
    } else if let Some(n) = id_val.as_i64() {
        n.to_string()
    } else {
        return None;
    };
    let title = t["title"].as_str().unwrap_or("").trim();
    if title.is_empty() {
        return None;
    }
    let version = t["version"].as_str().unwrap_or("").trim();
    let full_title = if !version.is_empty() && !title.to_lowercase().contains(&version.to_lowercase())
    {
        format!("{title} ({version})")
    } else {
        title.to_owned()
    };
    let artist = t["artists"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Неизвестный исполнитель".into());
    let album_obj = t["albums"].as_array().and_then(|a| a.first());
    let album = album_obj
        .and_then(|a| a["title"].as_str())
        .unwrap_or("Яндекс Музыка");
    let album_id = album_obj.and_then(|a| a["id"].as_i64()).unwrap_or(0);
    let cover = cover_url_from_uri(
        t["coverUri"]
            .as_str()
            .or_else(|| album_obj.and_then(|a| a["coverUri"].as_str())),
    );
    let duration_ms = t["durationMs"].as_u64().unwrap_or(0);
    let available = t["available"].as_bool().unwrap_or(true);
    let dur_sec = duration_ms / 1000;
    let url = if available {
        format!(
            "/api/yandex/stream?id={}&artist={}&title={}&duration={}",
            library::encode(&id),
            library::encode(&artist),
            library::encode(&full_title),
            dur_sec
        )
    } else {
        String::new()
    };
    Some(json!({
        "id": format!("ym_{id}"),
        "source": "yandex",
        "nativeId": id,
        "artist": artist,
        "title": full_title,
        "album": album,
        "cover": cover,
        "duration": dur_sec,
        "url": url,
        "rawUrl": "",
        "canDownload": available,
        "isPreviewOnly": false,
        "providerMeta": { "albumId": album_id }
    }))
}

async fn get_saved_token(a: &App) -> (String, i64, bool) {
    let s = a.state.lock().await;
    let ym = &s["providers"]["yandex"];
    (
        ym["token"].as_str().unwrap_or("").to_owned(),
        ym["uid"].as_i64().unwrap_or(0),
        ym["hasPlus"].as_bool().unwrap_or(false),
    )
}

async fn ym_get(a: &App, token: &str, path: &str, query: &[(&str, String)]) -> Api<Value> {
    if token.is_empty() {
        return Err(bad("Сначала войдите в аккаунт Яндекс Музыки"));
    }
    let res = a
        .client
        .get(format!("{YM_API}{path}"))
        .header(header::AUTHORIZATION, format!("OAuth {token}"))
        .header(header::USER_AGENT, YM_UA)
        .header("X-Yandex-Music-Client", YM_CLIENT_HDR)
        .query(query)
        .send()
        .await?;
    let status = res.status();
    let val = res.json::<Value>().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let msg = val["error"]["message"]
            .as_str()
            .or_else(|| val["error"]["name"].as_str())
            .unwrap_or("Ошибка Яндекс Музыки");
        return Err(Error(
            if status.is_client_error() {
                status
            } else {
                StatusCode::BAD_GATEWAY
            },
            msg.to_owned(),
        ));
    }
    Ok(val["result"].clone())
}

async fn ym_post_form(a: &App, token: &str, path: &str, form: &[(&str, String)]) -> Api<Value> {
    if token.is_empty() {
        return Err(bad("Сначала войдите в аккаунт Яндекс Музыки"));
    }
    let res = a
        .client
        .post(format!("{YM_API}{path}"))
        .header(header::AUTHORIZATION, format!("OAuth {token}"))
        .header(header::USER_AGENT, YM_UA)
        .header("X-Yandex-Music-Client", YM_CLIENT_HDR)
        .form(form)
        .send()
        .await?;
    let status = res.status();
    let val = res.json::<Value>().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let msg = val["error"]["message"]
            .as_str()
            .unwrap_or("Ошибка Яндекс Музыки");
        return Err(Error(
            if status.is_client_error() {
                status
            } else {
                StatusCode::BAD_GATEWAY
            },
            msg.to_owned(),
        ));
    }
    Ok(val["result"].clone())
}

pub async fn auth_start(State(a): State<Shared>) -> Api {
    let oauth_url = format!(
        "{YM_OAUTH_BASE}/authorize?response_type=token&client_id={YM_CLIENT_ID}"
    );
    // Try Yandex OAuth Device Flow first (QR + 8-char code, zero password entry!)
    if let Ok(res) = a
        .client
        .post(format!("{YM_OAUTH_BASE}/device/code"))
        .form(&[
            ("client_id", YM_CLIENT_ID),
            ("device_id", "ruztune-player"),
            ("device_name", "RuzTune"),
        ])
        .send()
        .await
    {
        if res.status().is_success() {
            if let Ok(v) = res.json::<Value>().await {
                if let (Some(dc), Some(uc), Some(vu)) = (
                    v["device_code"].as_str(),
                    v["user_code"].as_str(),
                    v["verification_url"].as_str(),
                ) {
                    let ttl = v["expires_in"].as_u64().unwrap_or(300).min(600);
                    let interval = v["interval"].as_u64().unwrap_or(5).clamp(2, 10);
                    let qr_url = format!("{vu}?user_code={}", library::encode(uc));
                    *a.ym_auth.lock().await = Some(YandexDeviceSession {
                        device_code: dc.to_owned(),
                        user_code: uc.to_owned(),
                        verification_url: vu.to_owned(),
                        expires_at: Instant::now() + Duration::from_secs(ttl),
                    });
                    return Ok(Json(json!({
                        "ok": true,
                        "mode": "device",
                        "userCode": uc,
                        "verificationUrl": vu,
                        "qrUrl": qr_url,
                        "oauthUrl": oauth_url,
                        "interval": interval
                    })));
                }
            }
        }
    }
    // Seamless fallback: native Яндекс ID OAuth login window
    *a.ym_auth.lock().await = None;
    Ok(Json(json!({
        "ok": true,
        "mode": "oauth_window",
        "oauthUrl": oauth_url
    })))
}

pub async fn auth_open_window(State(a): State<Shared>) -> Api {
    let oauth_url = format!(
        "{YM_OAUTH_BASE}/authorize?response_type=token&client_id={YM_CLIENT_ID}"
    );
    a.bridge.open_provider_login("yandex", &oauth_url);
    Ok(Json(json!({ "ok": true, "url": oauth_url })))
}

pub async fn auth_poll(State(a): State<Shared>) -> Api {
    let session = { a.ym_auth.lock().await.clone() };
    let Some(s) = session else {
        return Ok(Json(json!({ "status": "idle" })));
    };
    if Instant::now() >= s.expires_at {
        *a.ym_auth.lock().await = None;
        return Ok(Json(json!({
            "status": "expired",
            "message": "Код Яндекс ID истёк. Нажмите «Обновить»."
        })));
    }
    let res = a
        .client
        .post(format!("{YM_OAUTH_BASE}/token"))
        .form(&[
            ("grant_type", "device_code"),
            ("code", s.device_code.as_str()),
            ("client_id", YM_CLIENT_ID),
            ("client_secret", YM_CLIENT_SECRET),
        ])
        .send()
        .await?;
    let v = res.json::<Value>().await.unwrap_or_else(|_| json!({}));
    if let Some(tok) = v["access_token"].as_str().filter(|t| !t.is_empty()) {
        *a.ym_auth.lock().await = None;
        let refresh = v["refresh_token"].as_str().unwrap_or("").to_owned();
        let _ = a
            .update(|st| {
                if !st["providers"].is_object() {
                    st["providers"] = json!({});
                }
                if !st["providers"]["yandex"].is_object() {
                    st["providers"]["yandex"] = json!({});
                }
                st["providers"]["yandex"]["token"] = json!(tok);
                if !refresh.is_empty() {
                    st["providers"]["yandex"]["refreshToken"] = json!(refresh);
                }
            })
            .await;
        return Ok(Json(json!({
            "status": "authorized",
            "token": tok
        })));
    }
    match v["error"].as_str().unwrap_or("") {
        "authorization_pending" | "slow_down" => Ok(Json(json!({ "status": "waiting" }))),
        "expired_token" => {
            *a.ym_auth.lock().await = None;
            Ok(Json(json!({
                "status": "expired",
                "message": "Код Яндекс ID истёк. Создайте новый."
            })))
        }
        "access_denied" => {
            *a.ym_auth.lock().await = None;
            Ok(Json(json!({
                "status": "declined",
                "message": "Вход отменён в Яндекс ID."
            })))
        }
        _ => Ok(Json(json!({ "status": "waiting" }))),
    }
}

pub async fn auth_cancel(State(a): State<Shared>) -> Api {
    *a.ym_auth.lock().await = None;
    Ok(ok())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct YandexConnectReq {
    pub token: String,
}

static YM_LIB_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<(String, Instant, Vec<Value>)>>> =
    std::sync::OnceLock::new();

fn ym_lib_cache() -> &'static std::sync::Mutex<Option<(String, Instant, Vec<Value>)>> {
    YM_LIB_CACHE.get_or_init(|| std::sync::Mutex::new(None))
}

pub async fn is_connected(a: &App) -> bool {
    !get_saved_token(a).await.0.is_empty()
}

#[allow(dead_code)]
pub async fn has_plus_account(a: &App) -> bool {
    let (tok, _, has_plus) = get_saved_token(a).await;
    !tok.is_empty() && has_plus
}

pub async fn library_cached(a: &App) -> Vec<Value> {
    let (tok, uid, _) = get_saved_token(a).await;
    if tok.is_empty() || uid <= 0 {
        return vec![];
    }
    if let Ok(guard) = ym_lib_cache().lock() {
        if let Some((cached_tok, ts, list)) = guard.as_ref() {
            if cached_tok == &tok && ts.elapsed() < Duration::from_secs(300) {
                return list.clone();
            }
        }
    }
    let Ok(likes_res) = ym_get(a, &tok, &format!("/users/{uid}/likes/tracks"), &[]).await else {
        return vec![];
    };
    let track_ids: Vec<String> = likes_res["library"]["tracks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .take(400)
        .filter_map(|t| {
            let id = t["id"]
                .as_str()
                .map(String::from)
                .or_else(|| t["id"].as_i64().map(|n| n.to_string()))?;
            let alb = t["albumId"]
                .as_str()
                .map(String::from)
                .or_else(|| t["albumId"].as_i64().map(|n| n.to_string()));
            Some(match alb {
                Some(a_id) if !a_id.is_empty() => format!("{id}:{a_id}"),
                _ => id,
            })
        })
        .collect();
    let list = fetch_tracks_by_ids(a, &tok, &track_ids).await;
    if !list.is_empty() {
        if let Ok(mut guard) = ym_lib_cache().lock() {
            *guard = Some((tok, Instant::now(), list.clone()));
        }
    }
    list
}

async fn fetch_tracks_by_ids(a: &App, token: &str, ids: &[String]) -> Vec<Value> {
    let chunks: Vec<String> = ids.chunks(180).take(12).map(|c| c.join(",")).collect();
    let mut out = Vec::with_capacity(ids.len().min(2160));
    for group in chunks.chunks(4) {
        let futs = group.iter().map(|joined| {
            let j = joined.clone();
            async move {
                ym_post_form(
                    a,
                    token,
                    "/tracks",
                    &[("track-ids", j), ("with-positions", "false".into())],
                )
                .await
            }
        });
        for res in futures_util::future::join_all(futs).await {
            if let Ok(val) = res {
                if let Some(arr) = val.as_array() {
                    for item in arr {
                        if let Some(norm) = normalize_track(item) {
                            out.push(norm);
                        }
                    }
                }
            }
        }
    }
    out
}

pub async fn connect(State(a): State<Shared>, Json(req): Json<YandexConnectReq>) -> Api {
    let saved = get_saved_token(&a).await.0;
    let tok = if !req.token.trim().is_empty() {
        req.token.trim().to_owned()
    } else {
        saved
    };
    if tok.is_empty() {
        return Err(bad("Сначала войдите в аккаунт Яндекс Музыки"));
    }

    let status = ym_get(&a, &tok, "/account/status", &[]).await?;
    let acc = &status["account"];
    let uid = acc["uid"]
        .as_i64()
        .ok_or_else(|| bad("Не удалось получить профиль Яндекс Музыки"))?;
    let login = acc["login"].as_str().unwrap_or("").to_owned();
    let display_name = acc["displayName"]
        .as_str()
        .or_else(|| acc["fullName"].as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(if login.is_empty() { "Яндекс" } else { &login })
        .to_owned();
    let has_plus = status["plus"]["hasPlus"].as_bool().unwrap_or(false)
        || status["subscription"]["autoRenewable"]
            .as_array()
            .is_some_and(|arr| !arr.is_empty());

    let user = json!({
        "uid": uid,
        "login": login,
        "name": display_name,
        "displayName": display_name,
        "hasPlus": has_plus,
        "avatar": Value::Null
    });

    let _ = a
        .update(|s| {
            if !s["providers"].is_object() {
                s["providers"] = json!({});
            }
            let refresh = s["providers"]["yandex"]["refreshToken"]
                .as_str()
                .unwrap_or("")
                .to_owned();
            s["providers"]["yandex"] = json!({
                "token": tok,
                "refreshToken": refresh,
                "uid": uid,
                "login": login,
                "displayName": display_name,
                "hasPlus": has_plus
            });
        })
        .await?;

    let likes_path = format!("/users/{uid}/likes/tracks");
    let pls_path = format!("/users/{uid}/playlists/list");
    let (likes_res, pls_res) = tokio::join!(
        ym_get(&a, &tok, &likes_path, &[]),
        ym_get(&a, &tok, &pls_path, &[])
    );

    let track_ids: Vec<String> = likes_res
        .ok()
        .and_then(|v| v["library"]["tracks"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|t| {
            let id = t["id"]
                .as_str()
                .map(String::from)
                .or_else(|| t["id"].as_i64().map(|n| n.to_string()))?;
            let alb = t["albumId"]
                .as_str()
                .map(String::from)
                .or_else(|| t["albumId"].as_i64().map(|n| n.to_string()));
            Some(match alb {
                Some(a_id) if !a_id.is_empty() => format!("{id}:{a_id}"),
                _ => id,
            })
        })
        .collect();
    let total_count = track_ids.len();
    let tracks = fetch_tracks_by_ids(&a, &tok, &track_ids).await;
    if !tracks.is_empty() {
        if let Ok(mut guard) = ym_lib_cache().lock() {
            *guard = Some((tok.clone(), Instant::now(), tracks.clone()));
        }
    }

    let playlists: Vec<Value> = pls_res
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| {
            let kind = p["kind"].as_i64()?;
            let owner_uid = p["owner"]["uid"].as_i64().unwrap_or(uid);
            let title = p["title"].as_str().unwrap_or("Плейлист").to_owned();
            let count = p["trackCount"].as_u64().unwrap_or(0);
            let cover = cover_url_from_uri(
                p["ogImage"]
                    .as_str()
                    .or_else(|| p["cover"]["uri"].as_str())
                    .or_else(|| p["cover"]["itemsUri"][0].as_str()),
            );
            Some(json!({
                "id": format!("ympl_{owner_uid}_{kind}"),
                "source": "yandex",
                "ownerUid": owner_uid,
                "kind": kind,
                "ymOwnerUid": owner_uid,
                "ymKind": kind,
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
        "totalCount": total_count,
        "playlists": playlists
    })))
}

pub async fn disconnect(State(a): State<Shared>) -> Api {
    *a.ym_auth.lock().await = None;
    if let Ok(mut guard) = ym_lib_cache().lock() {
        *guard = None;
    }
    a.bridge.clear_provider_session("yandex");
    a.update(|s| {
        if let Some(obj) = s["providers"].as_object_mut() {
            obj.remove("yandex");
        }
    })
    .await
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct YandexPlReq {
    pub owner_uid: i64,
    pub kind: i64,
}

pub async fn playlist_tracks(State(a): State<Shared>, Json(req): Json<YandexPlReq>) -> Api {
    let (tok, my_uid, _) = get_saved_token(&a).await;
    let uid = if req.owner_uid > 0 {
        req.owner_uid
    } else {
        my_uid
    };
    let res = ym_get(
        &a,
        &tok,
        &format!("/users/{uid}/playlists/{}", req.kind),
        &[],
    )
    .await?;
    let mut tracks = Vec::new();
    let mut missing_ids = Vec::new();
    if let Some(arr) = res["tracks"].as_array() {
        for entry in arr {
            if let Some(t) = entry.get("track").and_then(normalize_track) {
                tracks.push(t);
            } else if let Some(id) = entry["id"]
                .as_str()
                .map(String::from)
                .or_else(|| entry["id"].as_i64().map(|n| n.to_string()))
            {
                missing_ids.push(id);
            }
        }
    }
    if !missing_ids.is_empty() {
        tracks.extend(fetch_tracks_by_ids(&a, &tok, &missing_ids).await);
    }
    Ok(Json(json!({ "ok": true, "tracks": tracks })))
}

pub async fn search_checked(a: &App, query: &str, limit: usize) -> Result<Vec<Value>, String> {
    let (tok, _, _) = get_saved_token(a).await;
    if tok.is_empty() {
        return Err("Не выполнен вход в аккаунт Яндекс Музыки".into());
    }
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    let res = ym_get(
        a,
        &tok,
        "/search",
        &[
            ("text", query.trim().to_owned()),
            ("type", "track".into()),
            ("page", "0".into()),
            ("nocorrect", "false".into()),
        ],
    )
    .await
    .map_err(|e| e.1)?;
    Ok(res["tracks"]["results"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(normalize_track)
                .take(limit)
                .collect()
        })
        .unwrap_or_default())
}

pub async fn search_internal(a: &App, query: &str, limit: usize) -> Vec<Value> {
    search_checked(a, query, limit).await.unwrap_or_default()
}

pub fn sign_lyrics(track_id: &str, ts: u64) -> String {
    let payload = format!("{track_id}{ts}");
    let mut mac =
        HmacSha256::new_from_slice(YM_FILE_SECRET.as_bytes()).expect("valid HMAC key");
    mac.update(payload.as_bytes());
    let digest = mac.finalize().into_bytes();
    STANDARD.encode(digest)
}

async fn fetch_text_with_redirects(client: &reqwest::Client, start_url: &str) -> Option<String> {
    let mut cur = start_url.to_owned();
    for _ in 0..4 {
        let res = client
            .get(&cur)
            .header(header::USER_AGENT, YM_UA)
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
        return res.text().await.ok();
    }
    None
}

/// Fetch official Yandex Music lyrics (prefers synced LRC; skips immediately if account has no Yandex Plus so LRCLIB/NetEase/Spotify take over with zero errors).
pub async fn fetch_lyrics_internal(
    a: &App,
    native_track_id: &str,
    artist: &str,
    title: &str,
    duration: u64,
) -> Option<(bool, String)> {
    let (tok, _, has_plus) = get_saved_token(a).await;
    if tok.is_empty() || !has_plus {
        return None;
    }
    let mut track_id = native_track_id.trim().to_owned();
    if track_id.is_empty() {
        let q = format!("{artist} {title}").trim().to_owned();
        if q.is_empty() {
            return None;
        }
        let cands = search_internal(a, &q, 6).await;
        let matched = super::pick_best_match(artist, title, duration, &cands)?;
        track_id = matched["nativeId"].as_str()?.to_owned();
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let sign = sign_lyrics(&track_id, ts);
    for (fmt, is_synced) in [("LRC", true), ("TEXT", false)] {
        let path = format!("/tracks/{track_id}/lyrics");
        let params = [
            ("format", fmt.to_owned()),
            ("timeStamp", ts.to_string()),
            ("sign", sign.clone()),
        ];
        if let Ok(res) = ym_get(a, &tok, &path, &params).await {
            if let Some(dl_url) = res["downloadUrl"].as_str().filter(|u| u.starts_with("http")) {
                if let Some(body) = fetch_text_with_redirects(&a.client, dl_url).await {
                    let trimmed = body.trim();
                    if !trimmed.is_empty()
                        && !trimmed.starts_with('{')
                        && !trimmed.starts_with('<')
                    {
                        return Some((is_synced, trimmed.to_owned()));
                    }
                }
            }
        }
    }
    None
}

fn ym_album_to_release(alb: &Value) -> Option<Value> {
    let id = alb["id"]
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| alb["id"].as_str().map(str::to_owned))?;
    let title = alb["title"].as_str().unwrap_or("").trim();
    if title.is_empty() {
        return None;
    }
    let artists = alb["artists"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let cover = cover_url_sized(alb["coverUri"].as_str(), "400x400");
    let year = alb["year"].as_u64().unwrap_or(0);
    let track_count = alb["trackCount"].as_u64().unwrap_or(0);
    let release_date = alb["releaseDate"].as_str().unwrap_or("").to_owned();
    let raw_type = alb["type"].as_str().unwrap_or("").to_lowercase();
    let kind = if raw_type == "compilation" || raw_type == "various" {
        "compilation"
    } else if raw_type == "single" || (raw_type.is_empty() && track_count <= 2 && track_count > 0) {
        "single"
    } else if raw_type == "ep" || (track_count > 2 && track_count <= 6 && raw_type != "album") {
        "ep"
    } else {
        "album"
    };
    Some(json!({
        "id": id,
        "source": "yandex",
        "title": title,
        "artist": artists,
        "cover": cover,
        "year": year,
        "releaseDate": release_date,
        "trackCount": track_count,
        "kind": kind
    }))
}

pub async fn find_artist_id(a: &App, tok: &str, name: &str) -> Option<(String, Value)> {
    let res = ym_get(
        a,
        tok,
        "/search",
        &[
            ("text", name.trim().to_owned()),
            ("type", "artist".into()),
            ("page", "0".into()),
            ("nocorrect", "false".into()),
        ],
    )
    .await
    .ok()?;
    let results = res["artists"]["results"].as_array()?;
    let mut best: Option<(i32, String, Value)> = None;
    for item in results.iter().take(8) {
        let cname = item["name"].as_str().unwrap_or("");
        let score = crate::artist::artist_match_score(name, cname);
        if score >= 75 {
            let aid = item["id"]
                .as_i64()
                .map(|n| n.to_string())
                .or_else(|| item["id"].as_str().map(str::to_owned))
                .unwrap_or_default();
            if !aid.is_empty() && best.as_ref().is_none_or(|(b, _, _)| score > *b) {
                best = Some((score, aid, item.clone()));
            }
        }
    }
    best.map(|(_, id, v)| (id, v))
}

pub async fn fetch_artist_avatar(a: &App, name: &str) -> Option<String> {
    let (tok, _, _) = get_saved_token(a).await;
    if tok.is_empty() {
        return None;
    }
    let (_, item) = find_artist_id(a, &tok, name).await?;
    let uri = item["cover"]["uri"]
        .as_str()
        .or_else(|| item["ogImage"].as_str());
    cover_url_sized(uri, "200x200").as_str().map(str::to_owned)
}

pub async fn fetch_artist_page(a: &App, name: &str, known_id: &str) -> Option<Value> {
    let (tok, _, _) = get_saved_token(a).await;
    if tok.is_empty() {
        return None;
    }
    let aid = if !known_id.trim().is_empty() {
        known_id.trim().to_owned()
    } else {
        find_artist_id(a, &tok, name).await?.0
    };
    let brief = ym_get(a, &tok, &format!("/artists/{aid}/brief-info"), &[])
        .await
        .ok()?;
    let art = &brief["artist"];
    let artist_name = art["name"].as_str().unwrap_or(name).trim().to_owned();
    if artist_name.is_empty() {
        return None;
    }
    let cover_uri = art["cover"]["uri"]
        .as_str()
        .or_else(|| art["ogImage"].as_str())
        .or_else(|| {
            brief["allCovers"]
                .as_array()
                .and_then(|arr| arr.first())
                .and_then(|c| c["uri"].as_str())
        });
    let avatar = cover_url_sized(cover_uri, "400x400");
    let banner = cover_url_sized(cover_uri, "1000x1000");

    let popular_tracks: Vec<Value> = brief["popularTracks"]
        .as_array()
        .map(|arr| arr.iter().filter_map(normalize_track).take(30).collect())
        .unwrap_or_default();

    let mut releases: Vec<Value> = Vec::new();
    let mut compilations: Vec<Value> = Vec::new();
    let mut appears_on: Vec<Value> = Vec::new();
    let mut seen_rel = HashSet::new();

    if let Some(arr) = brief["albums"].as_array() {
        for alb in arr {
            if let Some(r) = ym_album_to_release(alb) {
                if seen_rel.insert(r["id"].clone()) {
                    if r["kind"].as_str() == Some("compilation") {
                        compilations.push(r);
                    } else {
                        releases.push(r);
                    }
                }
            }
        }
    }
    if let Some(arr) = brief["alsoAlbums"].as_array() {
        for alb in arr {
            if let Some(r) = ym_album_to_release(alb) {
                if seen_rel.insert(r["id"].clone()) {
                    if r["kind"].as_str() == Some("compilation") {
                        compilations.push(r);
                    } else {
                        appears_on.push(r);
                    }
                }
            }
        }
    }
    releases.sort_by(|a, b| {
        b["releaseDate"]
            .as_str()
            .unwrap_or("")
            .cmp(a["releaseDate"].as_str().unwrap_or(""))
            .then_with(|| b["year"].as_u64().unwrap_or(0).cmp(&a["year"].as_u64().unwrap_or(0)))
    });
    compilations.sort_by(|a, b| b["year"].as_u64().unwrap_or(0).cmp(&a["year"].as_u64().unwrap_or(0)));
    appears_on.sort_by(|a, b| b["year"].as_u64().unwrap_or(0).cmp(&a["year"].as_u64().unwrap_or(0)));

    let latest_release = releases.first().cloned().unwrap_or(Value::Null);

    let similar_artists: Vec<Value> = brief["similarArtists"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|sa| {
                    let sname = sa["name"].as_str()?.trim();
                    if sname.is_empty() {
                        return None;
                    }
                    let sid = sa["id"]
                        .as_i64()
                        .map(|n| n.to_string())
                        .or_else(|| sa["id"].as_str().map(str::to_owned))
                        .unwrap_or_default();
                    let sav = cover_url_sized(
                        sa["cover"]["uri"].as_str().or_else(|| sa["ogImage"].as_str()),
                        "300x300",
                    );
                    Some(json!({
                        "id": sid,
                        "name": sname,
                        "avatar": sav,
                        "source": "yandex"
                    }))
                })
                .take(18)
                .collect()
        })
        .unwrap_or_default();

    Some(json!({
        "source": "yandex",
        "artist": {
            "id": aid,
            "name": artist_name,
            "avatar": avatar,
            "banner": banner,
            "followers": art["likesCount"].as_u64().unwrap_or(0),
            "trackCount": art["counts"]["tracks"].as_u64().unwrap_or(popular_tracks.len() as u64)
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
    let (tok, _, _) = get_saved_token(a).await;
    let alb = ym_get(a, &tok, &format!("/albums/{}/with-tracks", release_id.trim()), &[]).await?;
    let mut tracks = Vec::new();
    if let Some(vols) = alb["volumes"].as_array() {
        for vol in vols {
            if let Some(items) = vol.as_array() {
                for item in items {
                    if let Some(t) = normalize_track(item) {
                        tracks.push(t);
                    }
                }
            }
        }
    }
    Ok(tracks)
}

pub async fn like_internal(a: &App, track_id: &str, liked: bool) -> bool {
    let (tok, uid, _) = get_saved_token(a).await;
    if tok.is_empty() || uid <= 0 || track_id.trim().is_empty() {
        return false;
    }
    let action = if liked { "add-multiple" } else { "remove" };
    ym_post_form(
        a,
        &tok,
        &format!("/users/{uid}/likes/tracks/{action}"),
        &[("track-ids", track_id.trim().to_owned())],
    )
    .await
    .is_ok()
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct YandexTrackReq {
    pub track_id: String,
}

pub async fn modify_like(
    State(a): State<Shared>,
    Path(action): Path<String>,
    Json(req): Json<YandexTrackReq>,
) -> Api {
    let liked = match action.as_str() {
        "add" => true,
        "delete" | "remove" => false,
        _ => return Err(bad("Unknown action")),
    };
    if !like_internal(&a, &req.track_id, liked).await {
        return Err(bad("Не удалось обновить медиатеку Яндекс Музыки"));
    }
    Ok(ok())
}

pub async fn rotor_tracks_internal(
    a: &App,
    station: &str,
    rounds: usize,
    seed_offset: usize,
) -> Vec<Value> {
    let (tok, _, _) = get_saved_token(a).await;
    if tok.is_empty() {
        return vec![];
    }
    let path = format!("/rotor/station/{station}/tracks");
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut queue_arg = String::new();
    for round in 0..rounds.clamp(1, 6) {
        let mut params = vec![("settings2", "true".to_owned())];
        if !queue_arg.is_empty() {
            params.push(("queue", queue_arg.clone()));
        } else if seed_offset > 0 && round == 0 {
            params.push(("queue", format!("{}", 50_000_000 + (seed_offset % 997))));
        }
        let Ok(res) = ym_get(a, &tok, &path, &params).await else {
            break;
        };
        let mut last_tid = String::new();
        let mut added_round = 0usize;
        if let Some(arr) = res["sequence"].as_array() {
            for item in arr {
                if let Some(t) = item.get("track").and_then(normalize_track) {
                    if let Some(nid) = t["nativeId"].as_str() {
                        last_tid = nid.to_owned();
                    }
                    if seen.insert(t["id"].clone()) {
                        out.push(t);
                        added_round += 1;
                    }
                }
            }
        }
        if added_round == 0 || last_tid.is_empty() {
            break;
        }
        queue_arg = last_tid;
    }
    out
}

pub async fn new_releases_and_chart_internal(a: &App) -> Vec<Value> {
    let (tok, _, _) = get_saved_token(a).await;
    if tok.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let land_params = [("blocks", "chart,new-releases,personal-playlists".to_owned())];
    let (chart_res, land_res) = tokio::join!(
        ym_get(a, &tok, "/landing3/chart", &[]),
        ym_get(a, &tok, "/landing3", &land_params)
    );
    if let Ok(ch) = chart_res {
        if let Some(arr) = ch["chart"]["tracks"].as_array() {
            for item in arr {
                if let Some(t) = item.get("track").and_then(normalize_track) {
                    if seen.insert(t["id"].clone()) {
                        out.push(t);
                    }
                }
            }
        }
    }
    if let Ok(land) = land_res {
        if let Some(blocks) = land["blocks"].as_array() {
            let mut album_ids = Vec::new();
            for blk in blocks {
                if let Some(entities) = blk["entities"].as_array() {
                    for ent in entities {
                        if let Some(t) = ent.pointer("/data/track").and_then(normalize_track) {
                            if seen.insert(t["id"].clone()) {
                                out.push(t);
                            }
                        }
                        if blk["type"].as_str() == Some("new-releases") {
                            if let Some(aid) = ent.pointer("/data/id").and_then(Value::as_i64) {
                                album_ids.push(aid);
                            }
                        }
                    }
                }
            }
            let tok_ref = tok.as_str();
            let futs = album_ids.into_iter().take(6).map(|aid| async move {
                ym_get(a, tok_ref, &format!("/albums/{aid}/with-tracks"), &[]).await
            });
            for alb_res in futures_util::future::join_all(futs).await {
                if let Ok(alb) = alb_res {
                    if let Some(vols) = alb["volumes"].as_array() {
                        for vol in vols {
                            if let Some(items) = vol.as_array() {
                                for item in items.iter().take(4) {
                                    if let Some(t) = normalize_track(item) {
                                        if seen.insert(t["id"].clone()) {
                                            out.push(t);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn discover_station_for(id: &str) -> &'static str {
    match id {
        "pop" => "genre:pop",
        "hiphop" => "genre:foreignrap",
        "rap" => "genre:rusrap",
        "rock" => "genre:rock",
        "electronic" => "genre:electronics",
        "indie" => "genre:indie",
        "lofi" => "genre:lofi",
        "metal" => "genre:metal",
        "workout" => "activity:workout",
        "road" => "activity:driving",
        "focus" => "activity:work",
        "evening" => "mood:relax",
        "drive" => "genre:phonk",
        "night" => "mood:night",
        _ => "user:onyourwave",
    }
}

pub fn mood_station_for(mood: &str) -> Option<&'static str> {
    match mood {
        "happy" => Some("mood:happy"),
        "sad" => Some("mood:sad"),
        "active" => Some("mood:energetic"),
        "calm" => Some("mood:calm"),
        _ => None,
    }
}

pub async fn discover_internal(
    a: &App,
    kind: &str,
    id: &str,
    query: &str,
    seed_offset: usize,
) -> Vec<Value> {
    let (tok, _, _) = get_saved_token(a).await;
    if tok.is_empty() {
        return vec![];
    }
    if kind == "similar" {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        if let Some(first) = search_internal(a, query, 3).await.into_iter().next() {
            if let Some(nid) = first["nativeId"].as_str() {
                let sim_path = format!("/tracks/{nid}/similar");
                let track_station = format!("track:{nid}");
                let (sim_res, rot_res) = tokio::join!(
                    ym_get(a, &tok, &sim_path, &[]),
                    rotor_tracks_internal(a, &track_station, 3, seed_offset)
                );
                if let Ok(sim) = sim_res {
                    if let Some(arr) = sim["similarTracks"].as_array() {
                        for item in arr {
                            if let Some(t) = normalize_track(item) {
                                if seen.insert(t["id"].clone()) {
                                    out.push(t);
                                }
                            }
                        }
                    }
                }
                for t in rot_res {
                    if seen.insert(t["id"].clone()) {
                        out.push(t);
                    }
                }
            }
        }
        return out;
    }
    let station = discover_station_for(id);
    let mut tracks = rotor_tracks_internal(a, station, 4, seed_offset).await;
    if tracks.len() < 30 {
        let fallback = rotor_tracks_internal(a, "user:onyourwave", 2, seed_offset + 1).await;
        let mut seen: HashSet<Value> = tracks.iter().map(|t| t["id"].clone()).collect();
        for t in fallback {
            if seen.insert(t["id"].clone()) {
                tracks.push(t);
            }
        }
    }
    tracks
}

pub async fn wave(State(a): State<Shared>) -> Api {
    let (tok, _, _) = get_saved_token(&a).await;
    if tok.is_empty() {
        return Ok(Json(json!({ "ok": true, "tracks": [] })));
    }
    let dislikes = a.state.lock().await["dislikes"].clone();
    let tracks: Vec<Value> = rotor_tracks_internal(&a, "user:onyourwave", 3, 0)
        .await
        .into_iter()
        .filter(|t| !crate::library::is_track_disliked(&dislikes, t))
        .collect();
    Ok(Json(json!({
        "ok": true,
        "tracks": tracks
    })))
}

fn xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let (_, after) = xml.split_once(&open)?;
    let (val, _) = after.split_once(&close)?;
    Some(val.trim().to_owned())
}

async fn resolve_stream_info(a: &App, track_id: &str) -> Api<CachedStreamInfo> {
    let clean_id = track_id.trim();
    if clean_id.is_empty() {
        return Err(bad("Invalid Yandex track id"));
    }
    let now = Instant::now();
    if let Ok(map) = ym_stream_cache().lock() {
        if let Some(hit) = map.get(clean_id) {
            if now < hit.expires_at {
                return Ok(hit.clone());
            }
        }
    }

    let (tok, _, has_plus) = get_saved_token(a).await;
    if tok.is_empty() {
        return Err(bad("Сначала войдите в аккаунт Яндекс Музыки"));
    }

    // 1. Try modern /get-file-info with universal Apple+Android+Desktop codecs (aac-mp4, mp3).
    // Avoid flac-mp4 because Apple WebKit / AVFoundation <audio> on iOS & macOS cannot decode FLAC-in-MP4!
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let quality = if has_plus { "high" } else { "normal" };
    let codecs = "mp3,aac-mp4";
    let transports = "raw,encraw";
    let sign = sign_file_info(ts, clean_id, quality, codecs, transports);
    if let Ok(fi) = ym_get(
        a,
        &tok,
        "/get-file-info",
        &[
            ("ts", ts.to_string()),
            ("trackId", clean_id.to_owned()),
            ("quality", quality.into()),
            ("codecs", codecs.into()),
            ("transports", transports.into()),
            ("sign", sign),
        ],
    )
    .await
    {
        let dl = &fi["downloadInfo"];
        if let Some(url) = dl["url"].as_str().filter(|u| u.starts_with("https://")) {
            let codec = dl["codec"].as_str().unwrap_or("mp3").to_lowercase();
            let ct = if codec.contains("mp4") || codec.contains("m4a") {
                "audio/mp4"
            } else if codec.contains("aac") {
                "audio/aac"
            } else if codec.contains("flac") {
                "audio/flac"
            } else {
                "audio/mpeg"
            };
            let transport = dl["transport"].as_str().unwrap_or("raw");
            let encraw_key = if transport == "encraw" {
                dl["key"].as_str().and_then(parse_hex_key16)
            } else {
                None
            };
            // Skip flac-mp4 if Yandex forced it despite codecs filter; classic MP3 fallback is 100% compatible everywhere!
            if !codec.contains("flac") && (transport != "encraw" || encraw_key.is_some()) {
                let info = CachedStreamInfo {
                    url: url.to_owned(),
                    content_type: ct.to_owned(),
                    encraw_key,
                    expires_at: Instant::now() + Duration::from_secs(180),
                };
                if let Ok(mut map) = ym_stream_cache().lock() {
                    if map.len() > 128 {
                        map.retain(|_, v| now < v.expires_at);
                    }
                    map.insert(clean_id.to_owned(), info.clone());
                }
                return Ok(info);
            }
        }
    }

    // 2. Classic reliable fallback: /tracks/{id}/download-info -> XML -> MD5 signed MP3
    // Reject preview=true entries so we never return a 30s snippet or promo ad.
    let infos = ym_get(a, &tok, &format!("/tracks/{clean_id}/download-info"), &[]).await?;
    let best = infos
        .as_array()
        .and_then(|arr| {
            arr.iter()
                .filter(|v| v["preview"].as_bool() != Some(true))
                .filter(|v| v["codec"].as_str() == Some("mp3"))
                .max_by_key(|v| v["bitrateInKbps"].as_u64().unwrap_or(0))
                .or_else(|| {
                    arr.iter()
                        .filter(|v| v["preview"].as_bool() != Some(true))
                        .max_by_key(|v| v["bitrateInKbps"].as_u64().unwrap_or(0))
                })
        })
        .ok_or_else(|| bad("Аудиопоток недоступен"))?;
    let info_url = best["downloadInfoUrl"]
        .as_str()
        .ok_or_else(|| bad("Нет ссылки на поток Яндекс Музыки"))?;
    let xml = a
        .client
        .get(info_url)
        .header(header::USER_AGENT, YM_UA)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let host = xml_tag(&xml, "host").ok_or_else(|| bad("Некорректный XML Яндекс Музыки"))?;
    let path = xml_tag(&xml, "path").ok_or_else(|| bad("Некорректный XML Яндекс Музыки"))?;
    let xts = xml_tag(&xml, "ts").ok_or_else(|| bad("Некорректный XML Яндекс Музыки"))?;
    let s = xml_tag(&xml, "s").ok_or_else(|| bad("Некорректный XML Яндекс Музыки"))?;
    let md5_sign = sign_download_md5(&path, &s);
    let direct_url = format!("https://{host}/get-mp3/{md5_sign}/{xts}{path}");
    let codec = best["codec"].as_str().unwrap_or("mp3");
    let ct = if codec == "aac" {
        "audio/aac"
    } else {
        "audio/mpeg"
    };
    let info = CachedStreamInfo {
        url: direct_url,
        content_type: ct.to_owned(),
        encraw_key: None,
        expires_at: Instant::now() + Duration::from_secs(180),
    };
    if let Ok(mut map) = ym_stream_cache().lock() {
        if map.len() > 128 {
            map.retain(|_, v| now < v.expires_at);
        }
        map.insert(clean_id.to_owned(), info.clone());
    }
    Ok(info)
}

fn parse_range_start(headers: &HeaderMap) -> u64 {
    headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("bytes="))
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn parse_range_bounds(headers: &HeaderMap) -> Option<(u64, Option<u64>)> {
    let raw = headers.get(header::RANGE)?.to_str().ok()?.trim();
    let spec = raw.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (s, e) = spec.split_once('-')?;
    let start = s.trim().parse::<u64>().ok()?;
    let end = if e.trim().is_empty() {
        None
    } else {
        Some(e.trim().parse::<u64>().ok()?)
    };
    Some((start, end))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct YandexStreamQuery {
    pub id: String,
    pub artist: String,
    pub title: String,
    pub duration: u64,
}

fn parse_content_range_start(headers: &HeaderMap) -> Option<u64> {
    let raw = headers.get(header::CONTENT_RANGE)?.to_str().ok()?.trim();
    let rest = raw.strip_prefix("bytes ")?.trim();
    let (start_s, _) = rest.split_once('-')?;
    start_s.trim().parse::<u64>().ok()
}

fn response_total_bytes(headers: &HeaderMap) -> Option<u64> {
    if let Some(cr) = headers.get(header::CONTENT_RANGE).and_then(|v| v.to_str().ok()) {
        if let Some((_, total_s)) = cr.rsplit_once('/') {
            if let Ok(total) = total_s.trim().parse::<u64>() {
                return Some(total);
            }
        }
    }
    headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

async fn resolve_track_meta(
    a: &App,
    tok: &str,
    track_id: &str,
    artist: &str,
    title: &str,
    duration: u64,
) -> (String, String, u64) {
    if !artist.trim().is_empty() && !title.trim().is_empty() {
        return (artist.trim().to_owned(), title.trim().to_owned(), duration);
    }
    if !tok.is_empty() && !track_id.trim().is_empty() {
        if let Ok(arr) = ym_get(a, tok, &format!("/tracks/{}", track_id.trim()), &[]).await {
            if let Some(first) = arr.as_array().and_then(|v| v.first()).and_then(normalize_track) {
                let a_name = first["artist"].as_str().unwrap_or(artist).to_owned();
                let t_name = first["title"].as_str().unwrap_or(title).to_owned();
                let dur = first["duration"].as_u64().unwrap_or(duration);
                return (a_name, t_name, dur);
            }
        }
    }
    (artist.trim().to_owned(), title.trim().to_owned(), duration)
}

/// Direct Yandex Music audio stream (used only when account has Yandex Plus; non-recursive).
pub async fn stream_direct(a: &App, track_id: &str, headers: &HeaderMap) -> Api<Response> {
    let info = resolve_stream_info(a, track_id).await?;
    let Some(key) = info.encraw_key else {
        return media::proxy_url_with_mime(&info.url, headers, false, Some(&info.content_type))
            .await;
    };
    let res = media::fetch_remote_url(&info.url, headers).await?;
    let status = res.status();
    let start_offset = if status == StatusCode::PARTIAL_CONTENT {
        parse_content_range_start(res.headers()).unwrap_or_else(|| parse_range_start(headers))
    } else {
        0
    };
    let content_len = res
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());
    let content_range = res.headers().get(header::CONTENT_RANGE).cloned();

    // Synthesize exact 206 Partial Content if Apple AVFoundation sent `Range: bytes=0-1` and upstream sent 200 OK
    if status == StatusCode::OK {
        if let Some((0, Some(req_end))) = parse_range_bounds(headers) {
            if req_end <= 65535 {
                let need = (req_end as usize) + 1;
                let mut probe = Vec::with_capacity(need);
                let mut s = res.bytes_stream();
                while probe.len() < need {
                    match s.next().await {
                        Some(Ok(c)) => probe.extend_from_slice(&c),
                        _ => break,
                    }
                }
                probe.truncate(probe.len().min(need));
                let dec = decrypt_encraw_slice(&probe, &key, 0);
                let end_idx = dec.len().saturating_sub(1) as u64;
                let total_str = content_len
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "*".to_owned());
                return Ok(Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_TYPE, info.content_type)
                    .header(header::CONTENT_LENGTH, dec.len())
                    .header(
                        header::CONTENT_RANGE,
                        format!("bytes 0-{end_idx}/{total_str}"),
                    )
                    .header(header::ACCEPT_RANGES, "bytes")
                    .body(Body::from(dec))
                    .unwrap());
            }
        }
    }

    let mut out = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, info.content_type)
        .header(header::ACCEPT_RANGES, "bytes");
    if let Some(cl) = content_len {
        out = out.header(header::CONTENT_LENGTH, cl);
    }
    if let Some(cr) = content_range {
        out = out.header(header::CONTENT_RANGE, cr);
    }
    let iv = [0u8; 16];
    let mut cipher = Aes128Ctr::new(&key.into(), &iv.into());
    cipher.seek(start_offset);
    let decrypted_stream = res.bytes_stream().map(move |chunk_res| {
        chunk_res.map(|chunk| {
            let mut buf = chunk.to_vec();
            cipher.apply_keystream(&mut buf);
            axum::body::Bytes::from(buf)
        })
    });
    Ok(out.body(Body::from_stream(decrypted_stream)).unwrap())
}

pub async fn stream(
    State(a): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<YandexStreamQuery>,
) -> Api<Response> {
    let (tok, _, has_plus) = get_saved_token(&a).await;

    // Accounts without Yandex Plus receive a 21-second promo ad instead of the song from Yandex's API.
    // Bypass Yandex's ad endpoint immediately and stream the real full song transparently.
    if !has_plus {
        let (artist, title, dur) =
            resolve_track_meta(&a, &tok, &q.id, &q.artist, &q.title, q.duration).await;
        if !title.is_empty() {
            if let Ok(resp) =
                super::stream_via_cross_source(&a, &artist, &title, dur, "yandex", &headers).await
            {
                return Ok(resp);
            }
        }
        return Err(bad("Не удалось загрузить трек"));
    }

    // Even when Plus is active, guard against expired-subscription 21s promo files (< 520 KB for >= 60s track)
    match stream_direct(&a, &q.id, &headers).await {
        Ok(resp) => {
            let is_promo_stub = q.duration >= 60
                && response_total_bytes(resp.headers()).is_some_and(|total| total < 520_000);
            if !is_promo_stub {
                return Ok(resp);
            }
            let (artist, title, dur) =
                resolve_track_meta(&a, &tok, &q.id, &q.artist, &q.title, q.duration).await;
            if !title.is_empty() {
                if let Ok(alt) =
                    super::stream_via_cross_source(&a, &artist, &title, dur, "yandex", &headers)
                        .await
                {
                    return Ok(alt);
                }
            }
            Ok(resp)
        }
        Err(err) => {
            let (artist, title, dur) =
                resolve_track_meta(&a, &tok, &q.id, &q.artist, &q.title, q.duration).await;
            if !title.is_empty() {
                if let Ok(alt) =
                    super::stream_via_cross_source(&a, &artist, &title, dur, "yandex", &headers)
                        .await
                {
                    return Ok(alt);
                }
            }
            Err(err)
        }
    }
}

pub async fn fetch_direct_bytes(a: &App, track_id: &str) -> Api<Vec<u8>> {
    let info = resolve_stream_info(a, track_id).await?;
    let res = media::fetch_remote_url(&info.url, &HeaderMap::new()).await?;
    let bytes = media::read_bounded(res).await?;
    if let Some(key) = info.encraw_key {
        Ok(decrypt_encraw_slice(&bytes, &key, 0))
    } else {
        Ok(bytes)
    }
}

pub async fn fetch_download_bytes(
    a: &App,
    track_id: &str,
    artist: &str,
    title: &str,
    duration: u64,
) -> Api<Vec<u8>> {
    let (tok, _, has_plus) = get_saved_token(a).await;
    if has_plus {
        if let Ok(bytes) = fetch_direct_bytes(a, track_id).await {
            if !(duration >= 60 && bytes.len() < 520_000) {
                return Ok(bytes);
            }
        }
    }
    let (resolved_artist, resolved_title, dur) =
        resolve_track_meta(a, &tok, track_id, artist, title, duration).await;
    if !resolved_title.is_empty() {
        if let Ok((bytes, _)) =
            super::download_bytes_via_cross_source(a, &resolved_artist, &resolved_title, dur, "yandex")
                .await
        {
            return Ok(bytes);
        }
    }
    Err(bad("Не удалось скачать трек"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yandex_hmac_md5_and_encraw_roundtrip() {
        let sig = sign_file_info(
            1700000000,
            "117708948",
            "lossless",
            "flac-mp4,aac,mp3",
            "raw,encraw",
        );
        assert_eq!(sig.len(), 43);
        assert!(!sig.ends_with('='));

        let md5_sig = sign_download_md5("/get-mp3/test/file.mp3", "abc123");
        assert_eq!(md5_sig.len(), 32);

        let key = parse_hex_key16("00112233445566778899aabbccddeeff").unwrap();
        let plain = b"RuzTune Yandex Music encraw streaming AES-CTR test payload 1234567890!";
        let encrypted = decrypt_encraw_slice(plain, &key, 0);
        assert_ne!(encrypted.as_slice(), plain);
        assert_eq!(decrypt_encraw_slice(&encrypted, &key, 0).as_slice(), plain);
        // Verify seeking into middle of encrypted stream matches plaintext slice!
        let mid_plain = decrypt_encraw_slice(&encrypted[17..45], &key, 17);
        assert_eq!(mid_plain.as_slice(), &plain[17..45]);
    }
}
