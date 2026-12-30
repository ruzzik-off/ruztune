use super::*;
use std::collections::HashSet;
pub const UA: &str = vk_auth::MOBILE_UA;
const ALT: &str = vk_auth::LEGACY_UA;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    token: String,
}

fn token(raw: &str) -> &str {
    let s = raw.trim();
    s.split_once("access_token=")
        .map_or(s, |(_, r)| r.split('&').next().unwrap_or(""))
}

async fn call(a: &App, key: &str, method: &str, args: Value) -> Api<Value> {
    if key.is_empty() {
        return Err(bad("Сначала войдите в аккаунт ВКонтакте"));
    }
    let mut current_key = key.to_owned();
    let mut agent = UA;
    let mut retries = 0;
    let mut refreshed = false;
    loop {
        let res = a
            .client
            .get(format!("{}{method}", a.vk_base))
            .header(header::USER_AGENT, agent)
            .query(&args)
            .query(&[("access_token", current_key.as_str()), ("v", "5.131")])
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;
        if let Some(response) = res.get("response") {
            return Ok(response.clone());
        }
        let e = &res["error"];
        let code = e["error_code"].as_i64();
        if !refreshed && code == Some(5) {
            refreshed = true;
            if let Some(new_key) = vk_auth::refresh_session(a).await {
                current_key = new_key;
                agent = UA;
                continue;
            }
        }
        if agent == UA && matches!(code, Some(15 | 25)) {
            agent = ALT;
            continue;
        }
        if method == "audio.get" && code == Some(6) && retries < 3 {
            retries += 1;
            tokio::time::sleep(Duration::from_millis(600)).await;
            continue;
        }
        return Err(bad(e["error_msg"].as_str().unwrap_or("Ошибка VK Audio")));
    }
}

fn cover(v: &Value) -> Value {
    ["photo_300", "photo_270", "photo_135", "photo_68"]
        .iter()
        .find_map(|k| v[*k].as_str().filter(|s| !s.is_empty()))
        .map_or(Value::Null, Value::from)
}

fn track(t: &Value) -> Value {
    let id = &t["id"];
    let owner = &t["owner_id"];
    let raw = t["url"].as_str().unwrap_or("");
    let url = if raw.is_empty() {
        String::new()
    } else {
        format!("/api/vk/stream?url={}", library::encode(raw))
    };
    let img = cover(&t["album"]["thumb"]);
    json!({
        "id": format!("vk_{owner}_{id}"),
        "source": "vk",
        "filename": null,
        "vkOwnerId": owner,
        "vkAudioId": id,
        "lyricsId": t["lyrics_id"].as_i64().unwrap_or(0),
        "artist": t["artist"],
        "title": t["title"],
        "album": t["album"]["title"].as_str().unwrap_or("VK Музыка"),
        "cover": if img.is_null(){cover(&t["thumb"])}else{img},
        "duration": t["duration"],
        "genreId": t["genre_id"].as_u64().unwrap_or(0),
        "date": t["date"].as_u64().unwrap_or(0),
        "rawUrl": raw,
        "url": url
    })
}

fn items(v: &Value) -> &[Value] {
    v["items"].as_array().map_or(&[], Vec::as_slice)
}

fn tracks(v: &Value) -> Vec<Value> {
    items(v).iter().map(track).collect()
}

async fn library(a: &App, key: &str, mut params: Value) -> Api<(Vec<Value>, u64)> {
    let mut out = vec![];
    let mut seen_ids = HashSet::new();
    let mut offset = 0usize;
    loop {
        params["count"] = json!(1000);
        params["offset"] = json!(offset);
        let page = call(a, key, "audio.get", params.clone()).await?;
        let count = page["count"].as_u64().unwrap_or(items(&page).len() as u64);
        let page_tracks = tracks(&page);
        let batch_len = page_tracks.len();
        offset += batch_len;
        for t in page_tracks {
            if let Some(id) = t["id"].as_str() {
                if seen_ids.insert(id.to_owned()) {
                    out.push(t);
                }
            }
        }
        if batch_len < 50 || offset as u64 >= count {
            return Ok((out, count));
        }
        tokio::time::sleep(Duration::from_millis(340)).await;
    }
}

fn list(p: &Value) -> Value {
    let owner = &p["owner_id"];
    let id = &p["id"];
    let mut img = cover(&p["photo"]);
    if img.is_null() {
        img = cover(&p["thumbs"][0])
    }
    json!({
        "id": format!("vkpl_{owner}_{id}"),
        "source": "vk",
        "vkOwnerId": owner,
        "vkPlaylistId": id,
        "accessKey": p["access_key"].as_str().unwrap_or(""),
        "title": p["title"].as_str().unwrap_or("Плейлист"),
        "description": p["description"],
        "count": p["count"],
        "cover": img
    })
}

pub async fn connect(State(a): State<Shared>, Json(req): Json<Token>) -> Api {
    let key = token(&req.token);
    if key.is_empty() {
        return Err(bad("Сначала войдите в аккаунт ВКонтакте"));
    }
    let users = call(
        &a,
        key,
        "users.get",
        json!({"fields":"photo_100,screen_name"}),
    )
    .await?;
    let u = users.get(0).ok_or_else(|| bad("Ошибка авторизации VK"))?;
    let user = json!({
        "id": u["id"],
        "firstName": u["first_name"],
        "lastName": u["last_name"],
        "photo": u["photo_100"],
        "screenName": u["screen_name"]
    });
    let uid = u["id"].as_i64().unwrap_or(0);
    let effective_key = {
        let s = a.state.lock().await;
        let saved = s["vkToken"].as_str().unwrap_or("");
        if !saved.is_empty() && saved != key && s["vkUserId"].as_i64() == Some(uid) && uid > 0 {
            // Keep freshly auto-refreshed token if call() just rotated it during users.get
            saved.to_owned()
        } else {
            key.to_owned()
        }
    };
    let _ = a
        .update(|s| {
            s["vkToken"] = json!(effective_key);
            if uid > 0 {
                s["vkUserId"] = json!(uid);
            }
        })
        .await?;
    let (lib_res, lists_res) = tokio::join!(
        library(&a, &effective_key, json!({})),
        call(
            &a,
            &effective_key,
            "audio.getPlaylists",
            json!({"owner_id":u["id"],"count":100,"offset":0}),
        )
    );
    let (tracks, count, warning) = match lib_res {
        Ok((t, n)) => {
            *a.vk_lib_cache.lock().await =
                Some((effective_key.clone(), Instant::now(), t.clone()));
            (t, n, None)
        }
        Err(e) => (vec![], 0, Some(e.1)),
    };
    let lists = lists_res.unwrap_or_default();
    Ok(Json(json!({
        "user": user,
        "token": effective_key,
        "tracks": tracks,
        "totalCount": count,
        "audio_warning": warning,
        "playlists": items(&lists).iter().map(list).collect::<Vec<_>>()
    })))
}

pub async fn disconnect(State(a): State<Shared>) -> Api {
    *a.vk_lib_cache.lock().await = None;
    *a.vk_recs_cache.lock().await = None;
    *a.qr_auth.lock().await = None;
    a.bridge.clear_vk_session();
    a.update(|s| {
        s["vkToken"] = json!("");
        s["vkExchangeToken"] = json!("");
        s["vkUserId"] = json!(0);
        s["vkAuthKind"] = json!("");
        s["mixHistory"] = json!({})
    })
    .await
}

pub async fn resolve_tracks(a: &App, raw_token: &str, metas: &[Value]) -> Vec<Value> {
    if metas.is_empty() {
        return vec![];
    }
    let key = token(raw_token);
    let mut resolved_by_key: std::collections::HashMap<String, Value> =
        std::collections::HashMap::new();

    if !key.is_empty() {
        // 1. Fast batch resolve via VK audio.getById (up to 80 per call)
        let mut pair_ids: Vec<String> = Vec::new();
        for m in metas {
            if let (Some(o), Some(id)) = (m["vkOwnerId"].as_i64(), m["vkAudioId"].as_i64()) {
                pair_ids.push(format!("{o}_{id}"));
            }
        }
        for chunk in pair_ids.chunks(80) {
            if chunk.is_empty() {
                continue;
            }
            if let Ok(res) = call(
                a,
                key,
                "audio.getById",
                json!({"audios": chunk.join(",")}),
            )
            .await
            {
                let list = res
                    .as_array()
                    .or_else(|| res["items"].as_array())
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                for raw in list {
                    let tr = track(raw);
                    if !tr["url"].as_str().unwrap_or("").is_empty() {
                        if let Some(id) = tr["id"].as_str() {
                            resolved_by_key.insert(id.to_owned(), tr);
                        }
                    }
                }
            }
        }

        // 2. Fallback search for tracks whose original copy is private/unavailable (cap 12)
        let mut fallback_queries: Vec<(String, String)> = Vec::new();
        for m in metas {
            let meta_key = m["key"].as_str().unwrap_or("").to_owned();
            let vk_id = match (m["vkOwnerId"].as_i64(), m["vkAudioId"].as_i64()) {
                (Some(o), Some(id)) => format!("vk_{o}_{id}"),
                _ => meta_key.clone(),
            };
            if resolved_by_key.contains_key(&vk_id) || resolved_by_key.contains_key(&meta_key) {
                continue;
            }
            let artist = m["artist"].as_str().unwrap_or("").trim();
            let title = m["title"].as_str().unwrap_or("").trim();
            if !artist.is_empty() && !title.is_empty() && fallback_queries.len() < 12 {
                fallback_queries.push((meta_key, format!("{artist} {title}")));
            }
        }
        for (meta_key, q) in fallback_queries {
            if let Ok(res) = call(
                a,
                key,
                "audio.search",
                json!({"q": q, "count": 3, "auto_complete": 1, "sort": 2}),
            )
            .await
            {
                if let Some(found) = tracks(&res)
                    .into_iter()
                    .find(|t| !t["url"].as_str().unwrap_or("").is_empty())
                {
                    resolved_by_key.insert(meta_key, found);
                }
            }
        }
    }

    metas
        .iter()
        .map(|m| {
            let meta_key = m["key"].as_str().unwrap_or("").to_owned();
            let vk_id = match (m["vkOwnerId"].as_i64(), m["vkAudioId"].as_i64()) {
                (Some(o), Some(id)) => format!("vk_{o}_{id}"),
                _ => meta_key.clone(),
            };
            let found = resolved_by_key
                .get(&vk_id)
                .or_else(|| resolved_by_key.get(&meta_key));
            let cover = found
                .and_then(|t| t["cover"].as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| m["cover"].as_str().filter(|s| !s.is_empty()));
            json!({
                "id": found.and_then(|t| t["id"].as_str()).unwrap_or(if vk_id.is_empty() { &meta_key } else { &vk_id }),
                "sharedKey": if meta_key.is_empty() { &vk_id } else { &meta_key },
                "source": "vk",
                "filename": null,
                "vkOwnerId": found.map(|t| t["vkOwnerId"].clone()).unwrap_or_else(|| m["vkOwnerId"].clone()),
                "vkAudioId": found.map(|t| t["vkAudioId"].clone()).unwrap_or_else(|| m["vkAudioId"].clone()),
                "artist": m["artist"].as_str().filter(|s| !s.is_empty()).or_else(|| found.and_then(|t| t["artist"].as_str())).unwrap_or("Неизвестный"),
                "title": m["title"].as_str().filter(|s| !s.is_empty()).or_else(|| found.and_then(|t| t["title"].as_str())).unwrap_or("Без названия"),
                "album": m["album"].as_str().filter(|s| !s.is_empty()).or_else(|| found.and_then(|t| t["album"].as_str())).unwrap_or("Общая папка"),
                "cover": cover.map(Value::from).unwrap_or(Value::Null),
                "duration": found.and_then(|t| t["duration"].as_u64()).filter(|&d| d > 0).or_else(|| m["duration"].as_u64()).unwrap_or(0),
                "rawUrl": found.and_then(|t| t["rawUrl"].as_str()).unwrap_or(""),
                "url": found.and_then(|t| t["url"].as_str()).unwrap_or(""),
                "addedBy": m["addedBy"].as_str().unwrap_or(""),
                "addedAt": m["addedAt"].as_u64().unwrap_or(0)
            })
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    token: String,
    owner_id: i64,
    playlist_id: i64,
    #[serde(default)]
    access_key: String,
}

pub async fn playlist(State(a): State<Shared>, Json(p): Json<Playlist>) -> Api {
    let mut args = json!({"owner_id":p.owner_id,"album_id":p.playlist_id});
    if !p.access_key.is_empty() {
        args["access_key"] = json!(p.access_key)
    }
    let (t, n) = library(&a, token(&p.token), args).await?;
    Ok(Json(json!({"tracks":t,"totalCount":n})))
}

#[derive(Deserialize)]
pub struct Search {
    token: String,
    q: String,
}

pub async fn search_raw(a: &App, raw_token: &str, q: &str, count: usize) -> Api<Vec<Value>> {
    let v = call(
        a,
        token(raw_token),
        "audio.search",
        json!({"q": q, "count": count.min(100), "auto_complete": 1, "sort": 2}),
    )
    .await?;
    Ok(tracks(&v))
}

pub async fn fetch_lyrics_internal(
    a: &App,
    owner_id: Option<i64>,
    audio_id: Option<i64>,
    lyrics_id: Option<i64>,
    artist: &str,
    title: &str,
) -> Option<String> {
    let vk_token = {
        let s = a.state.lock().await;
        s["vkToken"].as_str().unwrap_or("").to_owned()
    };
    let key = token(&vk_token);
    if key.is_empty() {
        return None;
    }
    let mut lid = lyrics_id.unwrap_or(0);
    if lid <= 0 {
        if let (Some(o), Some(id)) = (owner_id, audio_id) {
            if let Ok(res) = call(a, key, "audio.getById", json!({ "audios": format!("{o}_{id}") })).await {
                let first = res.as_array().and_then(|arr| arr.first()).or_else(|| items(&res).first());
                if let Some(f) = first {
                    lid = f["lyrics_id"].as_i64().unwrap_or(0);
                }
            }
        }
    }
    if lid <= 0 && !title.trim().is_empty() {
        let q = format!("{artist} {title}").trim().to_owned();
        if let Ok(res) = call(a, key, "audio.search", json!({ "q": q, "count": 5, "sort": 2 })).await {
            for item in items(&res) {
                let id_cand = item["lyrics_id"].as_i64().unwrap_or(0);
                if id_cand > 0 {
                    let ca = item["artist"].as_str().unwrap_or("");
                    let ct = item["title"].as_str().unwrap_or("");
                    if providers::score_track_match(artist, title, 0, ca, ct, 0) >= 65 {
                        lid = id_cand;
                        break;
                    }
                }
            }
        }
    }
    if lid <= 0 {
        return None;
    }
    let res = call(a, key, "audio.getLyrics", json!({ "lyrics_id": lid })).await.ok()?;
    let txt = res["text"].as_str().unwrap_or("").trim();
    if txt.is_empty() {
        None
    } else {
        Some(txt.to_owned())
    }
}

fn vk_raw_matches_artist(raw_item: &Value, target: &str) -> (bool, bool, Option<String>) {
    // Returns (is_match, is_featured_only, optional_artist_id)
    if let Some(arr) = raw_item["main_artists"].as_array() {
        for ma in arr {
            let nm = ma["name"].as_str().unwrap_or("");
            if crate::artist::artist_match_score(target, nm) >= 75 {
                let aid = ma["id"]
                    .as_str()
                    .or_else(|| ma["domain"].as_str())
                    .map(str::to_owned);
                return (true, false, aid);
            }
        }
    }
    if let Some(arr) = raw_item["featured_artists"].as_array() {
        for fa in arr {
            let nm = fa["name"].as_str().unwrap_or("");
            if crate::artist::artist_match_score(target, nm) >= 75 {
                let aid = fa["id"]
                    .as_str()
                    .or_else(|| fa["domain"].as_str())
                    .map(str::to_owned);
                return (true, true, aid);
            }
        }
    }
    let art_str = raw_item["artist"].as_str().unwrap_or("");
    let parts = crate::artist::split_artist_names(art_str);
    for (idx, p) in parts.iter().enumerate() {
        if crate::artist::artist_match_score(target, p) >= 75 {
            return (true, idx > 0 && parts.len() > 1, None);
        }
    }
    (false, false, None)
}

pub async fn fetch_artist_avatar(a: &App, name: &str) -> Option<String> {
    let vk_token = {
        let s = a.state.lock().await;
        s["vkToken"].as_str().unwrap_or("").to_owned()
    };
    let key = token(&vk_token);
    if key.is_empty() {
        return None;
    }
    let res = call(
        a,
        key,
        "audio.search",
        json!({ "q": name.trim(), "performer_only": 1, "count": 15, "sort": 2 }),
    )
    .await
    .ok()?;
    for item in items(&res) {
        let (matched, _, _) = vk_raw_matches_artist(item, name);
        if matched {
            let c = cover(&item["album"]["thumb"]);
            if let Some(u) = c.as_str().filter(|s| !s.is_empty()) {
                return Some(u.to_owned());
            }
        }
    }
    None
}

pub async fn fetch_artist_page(a: &App, name: &str, known_id: &str) -> Option<Value> {
    let vk_token = {
        let s = a.state.lock().await;
        s["vkToken"].as_str().unwrap_or("").to_owned()
    };
    let key = token(&vk_token);
    if key.is_empty() {
        return None;
    }
    let search_res = call(
        a,
        key,
        "audio.search",
        json!({ "q": name.trim(), "performer_only": 1, "count": 60, "sort": 2 }),
    )
    .await
    .ok()?;

    let mut matched_raws: Vec<Value> = Vec::new();
    let mut featured_raws: Vec<Value> = Vec::new();
    let mut found_artist_id = if !known_id.trim().is_empty() {
        Some(known_id.trim().to_owned())
    } else {
        None
    };

    for item in items(&search_res) {
        let (matched, is_feat, aid) = vk_raw_matches_artist(item, name);
        if matched {
            if found_artist_id.is_none() {
                found_artist_id = aid;
            }
            if is_feat {
                featured_raws.push(item.clone());
            } else {
                matched_raws.push(item.clone());
            }
        }
    }

    if matched_raws.is_empty() && featured_raws.is_empty() && found_artist_id.is_none() {
        return None;
    }

    let mut popular_tracks: Vec<Value> = Vec::new();
    let mut seen_t = HashSet::new();
    let mut releases: Vec<Value> = Vec::new();
    let mut appears_on: Vec<Value> = Vec::new();
    let mut seen_rel = HashSet::new();
    let mut artist_banner = Value::Null;
    let mut canonical_name = name.trim().to_owned();
    let mut total_plays: u64 = 0;

    // If VK provided an official artist_id, fetch artist profile (photo/plays), ALL tracks (paginated), & ALL albums!
    if let Some(ref aid) = found_artist_id {
        let info_args = json!({ "artist_id": aid, "extended": 1 });
        let aud_args_0 = json!({ "artist_id": aid, "count": 200, "offset": 0 });
        let alb_args = json!({ "artist_id": aid, "count": 100, "offset": 0 });
        let (info_res, aud_res_0, alb_res) = tokio::join!(
            call(a, key, "audio.getArtistById", info_args),
            call(a, key, "audio.getAudiosByArtist", aud_args_0),
            call(a, key, "audio.getAlbumsByArtist", alb_args)
        );
        if let Ok(iv) = info_res {
            if let Some(nm) = iv["name"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                canonical_name = nm.to_owned();
            }
            if let Some(photos) = iv["photo"].as_array() {
                if let Some(best_photo) = photos
                    .iter()
                    .max_by_key(|p| p["width"].as_u64().unwrap_or(0))
                    .and_then(|p| p["url"].as_str())
                    .filter(|u| u.starts_with("http"))
                {
                    artist_banner = json!(best_photo);
                }
            }
            for k in ["plays", "listeners", "monthly_listeners", "auditions"] {
                if let Some(n) = iv[k].as_u64().filter(|&n| n > 0) {
                    total_plays = total_plays.max(n);
                }
            }
        }
        let mut first_page_len = 0usize;
        if let Ok(av) = aud_res_0 {
            let page_items = items(&av);
            first_page_len = page_items.len();
            for raw in page_items {
                if let Some(p) = raw["plays"].as_u64() {
                    total_plays = total_plays.saturating_add(p);
                }
                let t = track(raw);
                if seen_t.insert(t["id"].clone()) {
                    popular_tracks.push(t);
                }
            }
        }
        // Paginate remaining pages of artist tracks so ALL songs are loaded (up to 1000, not capped at 35!)
        if first_page_len >= 150 {
            for page_idx in 1..5usize {
                let offset = page_idx * 200;
                let args = json!({ "artist_id": aid, "count": 200, "offset": offset });
                let Ok(av) = call(a, key, "audio.getAudiosByArtist", args).await else {
                    break;
                };
                let page_items = items(&av);
                let got = page_items.len();
                for raw in page_items {
                    let t = track(raw);
                    if seen_t.insert(t["id"].clone()) {
                        popular_tracks.push(t);
                    }
                }
                if got < 150 {
                    break;
                }
            }
        }
        let mut album_plays_sum: u64 = 0;
        if let Ok(albv) = alb_res {
            for p in items(&albv) {
                if let Some(pl) = p["plays"].as_u64() {
                    album_plays_sum = album_plays_sum.saturating_add(pl);
                }
                let owner = p["owner_id"].as_i64().unwrap_or(0);
                let pid = p["id"].as_i64().unwrap_or(0);
                let title = p["title"].as_str().unwrap_or("").trim();
                if pid == 0 || title.is_empty() {
                    continue;
                }
                let rid = format!("vk_{owner}_{pid}");
                if !seen_rel.insert(rid.clone()) {
                    continue;
                }
                let mut img = cover(&p["photo"]);
                if img.is_null() {
                    img = cover(&p["thumbs"][0]);
                }
                let year = p["year"].as_u64().unwrap_or(0);
                let tc = p["count"].as_u64().unwrap_or(0);
                let kind = if p["is_single"].as_bool() == Some(true) || tc <= 2 {
                    "single"
                } else if tc <= 6 {
                    "ep"
                } else {
                    "album"
                };
                let rartists = p["main_artists"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x["name"].as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| canonical_name.clone());
                releases.push(json!({
                    "id": rid,
                    "source": "vk",
                    "vkOwnerId": owner,
                    "vkAlbumId": pid,
                    "accessKey": p["access_key"].as_str().unwrap_or(""),
                    "title": title,
                    "artist": rartists,
                    "cover": img,
                    "year": year,
                    "releaseDate": if year > 0 { format!("{year}-01-01") } else { String::new() },
                    "trackCount": tc,
                    "plays": p["plays"].as_u64().unwrap_or(0),
                    "kind": kind
                }));
            }
        }
        if total_plays == 0 && album_plays_sum > 0 {
            total_plays = album_plays_sum;
        }
    }

    // Add matched tracks & extract albums from track metadata
    for raw in matched_raws.iter().chain(featured_raws.iter()) {
        if let Some(ma_name) = raw["main_artists"]
            .as_array()
            .and_then(|arr| {
                arr.iter().find(|x| {
                    crate::artist::artist_match_score(name, x["name"].as_str().unwrap_or("")) >= 75
                })
            })
            .and_then(|x| x["name"].as_str())
        {
            canonical_name = ma_name.to_owned();
        }
        let t = track(raw);
        if artist_banner.is_null() && !t["cover"].is_null() {
            artist_banner = t["cover"].clone();
        }
        if seen_t.insert(t["id"].clone()) {
            popular_tracks.push(t);
        }
        // Extract album card if not already present
        if let Some(alb) = raw.get("album").filter(|v| v.is_object()) {
            let aowner = alb["owner_id"].as_i64().unwrap_or(0);
            let aid_num = alb["id"].as_i64().unwrap_or(0);
            let atitle = alb["title"].as_str().unwrap_or("").trim();
            if aid_num != 0 && !atitle.is_empty() {
                let rid = format!("vk_{aowner}_{aid_num}");
                if seen_rel.insert(rid.clone()) {
                    let img = cover(&alb["thumb"]);
                    let is_feat = featured_raws.iter().any(|fr| fr["id"] == raw["id"]);
                    let entry = json!({
                        "id": rid,
                        "source": "vk",
                        "vkOwnerId": aowner,
                        "vkAlbumId": aid_num,
                        "accessKey": alb["access_key"].as_str().unwrap_or(""),
                        "title": atitle,
                        "artist": raw["artist"].as_str().unwrap_or(&canonical_name),
                        "cover": img,
                        "year": 0,
                        "releaseDate": "",
                        "trackCount": 1,
                        "kind": "single"
                    });
                    if is_feat {
                        appears_on.push(entry);
                    } else {
                        releases.push(entry);
                    }
                }
            }
        }
    }
    // Keep ALL tracks of the artist (no 35-track cap!)

    releases.sort_by(|a, b| {
        b["year"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&a["year"].as_u64().unwrap_or(0))
    });
    if artist_banner.is_null() {
        artist_banner = releases
            .iter()
            .find_map(|r| r["cover"].as_str().map(Value::from))
            .unwrap_or(Value::Null);
    }
    let latest_release = releases.first().cloned().unwrap_or(Value::Null);

    // Build similar artists via VK audio.getRecommendations(target_audio=...)
    let mut similar_artists: Vec<Value> = Vec::new();
    let mut seen_sa = HashSet::new();
    seen_sa.insert(crate::providers::normalize_text(&canonical_name));
    if let Some(top) = popular_tracks.first() {
        if let (Some(o), Some(id)) = (top["vkOwnerId"].as_i64(), top["vkAudioId"].as_i64()) {
            if let Ok(rec) = call(
                a,
                key,
                "audio.getRecommendations",
                json!({ "target_audio": format!("{o}_{id}"), "count": 45, "shuffle": 1 }),
            )
            .await
            {
                for item in items(&rec) {
                    let primary = item["main_artists"]
                        .as_array()
                        .and_then(|arr| arr.first())
                        .and_then(|x| x["name"].as_str())
                        .map(str::to_owned)
                        .or_else(|| {
                            crate::artist::split_artist_names(
                                item["artist"].as_str().unwrap_or(""),
                            )
                            .into_iter()
                            .next()
                        })
                        .unwrap_or_default();
                    let norm = crate::providers::normalize_text(&primary);
                    if primary.is_empty() || norm.is_empty() || !seen_sa.insert(norm) {
                        continue;
                    }
                    let sav = cover(&item["album"]["thumb"]);
                    let said = item["main_artists"]
                        .as_array()
                        .and_then(|arr| arr.first())
                        .and_then(|x| x["id"].as_str().or_else(|| x["domain"].as_str()))
                        .unwrap_or("");
                    similar_artists.push(json!({
                        "id": said,
                        "name": primary,
                        "avatar": sav,
                        "source": "vk"
                    }));
                    if similar_artists.len() >= 16 {
                        break;
                    }
                }
            }
        }
    }

    Some(json!({
        "source": "vk",
        "artist": {
            "id": found_artist_id.unwrap_or_default(),
            "name": canonical_name,
            "avatar": artist_banner.clone(),
            "banner": artist_banner,
            "followers": 0,
            "plays": total_plays,
            "trackCount": popular_tracks.len() as u64
        },
        "popularTracks": popular_tracks,
        "latestRelease": latest_release,
        "releases": releases,
        "compilations": [],
        "appearsOn": appears_on,
        "similarArtists": similar_artists
    }))
}

pub async fn fetch_release_tracks(
    a: &App,
    owner_id: i64,
    album_id: i64,
    access_key: &str,
    artist: &str,
    title: &str,
) -> Api<Vec<Value>> {
    let vk_token = {
        let s = a.state.lock().await;
        s["vkToken"].as_str().unwrap_or("").to_owned()
    };
    let key = token(&vk_token);
    if key.is_empty() {
        return Err(bad("Сначала войдите в аккаунт ВКонтакте"));
    }
    if album_id != 0 {
        let mut args = json!({ "owner_id": owner_id, "album_id": album_id });
        if !access_key.is_empty() {
            args["access_key"] = json!(access_key);
        }
        if let Ok((t, _)) = library(a, key, args).await {
            if !t.is_empty() {
                return Ok(t);
            }
        }
    }
    let q = format!("{artist} {title}").trim().to_owned();
    search_raw(a, key, &q, 30).await
}

pub async fn modify_internal(
    a: &App,
    raw_token: &str,
    owner_id: i64,
    audio_id: i64,
    add: bool,
) -> bool {
    let action = if add { "audio.add" } else { "audio.delete" };
    let ok_res = call(
        a,
        token(raw_token),
        action,
        json!({"owner_id": owner_id, "audio_id": audio_id}),
    )
    .await
    .is_ok();
    if ok_res {
        *a.vk_lib_cache.lock().await = None;
    }
    ok_res
}

pub async fn search(State(a): State<Shared>, Json(r): Json<Search>) -> Api {
    let v = call(
        &a,
        token(&r.token),
        "audio.search",
        json!({"q":r.q,"count":60,"auto_complete":1,"sort":2}),
    )
    .await?;
    Ok(Json(json!({"tracks":tracks(&v),"totalCount":v["count"]})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Audio {
    token: String,
    owner_id: i64,
    audio_id: i64,
}

pub async fn modify(
    State(a): State<Shared>,
    Path(action): Path<String>,
    Json(r): Json<Audio>,
) -> Api {
    if !matches!(action.as_str(), "add" | "delete") {
        return Err(Error(StatusCode::NOT_FOUND, "Not found".into()));
    }
    let v = call(
        &a,
        token(&r.token),
        &format!("audio.{action}"),
        json!({"owner_id":r.owner_id,"audio_id":r.audio_id}),
    )
    .await?;
    *a.vk_lib_cache.lock().await = None;
    Ok(if action == "add" {
        Json(json!({"ok":true,"newAudioId":v}))
    } else {
        ok()
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Played {
    track_id: String,
}

fn history(s: &mut Value) -> &mut Value {
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    if s["mixHistory"]["date"] != date || !s["mixHistory"]["playedIds"].is_array() {
        s["mixHistory"] = json!({"date":date,"playedIds":[],"seedNonce":0})
    }
    &mut s["mixHistory"]
}

pub async fn played(State(a): State<Shared>, Json(p): Json<Played>) -> Api {
    a.update(|s| {
        let ids = history(s)["playedIds"].as_array_mut().unwrap();
        if !ids.contains(&json!(p.track_id)) {
            ids.push(json!(p.track_id))
        }
    })
    .await
}

#[derive(Deserialize, Serialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct MixPrefs {
    pub mood: String,        // "" | "happy" | "sad" | "active" | "calm"
    pub familiarity: String, // "" | "familiar" | "unfamiliar" | "new"
    pub language: String,    // "" | "ru" | "foreign" | "instrumental"
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Mix {
    token: String,
    force_refresh: bool,
    prefs: MixPrefs,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct DiscoverReq {
    token: String,
    kind: String,
    id: String,
    title: String,
    genre_id: Option<u32>,
    query: String,
}

fn has_cyrillic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
}

fn norm_key(t: &Value) -> String {
    let a = t["artist"].as_str().unwrap_or("").trim().to_lowercase();
    let b = t["title"].as_str().unwrap_or("").trim().to_lowercase();
    if a.is_empty() || b.is_empty() {
        String::new()
    } else {
        format!("{a}|{b}")
    }
}

fn norm_artist(t: &Value) -> String {
    t["artist"]
        .as_str()
        .unwrap_or("")
        .split([',', '&', '×'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase()
}

fn track_genre_id(t: &Value) -> u64 {
    t["genreId"]
        .as_u64()
        .or_else(|| t["genre_id"].as_u64())
        .unwrap_or(0)
}

fn track_date(t: &Value) -> u64 {
    t["date"].as_u64().unwrap_or(0)
}

fn matches_language(t: &Value, lang: &str) -> bool {
    if lang.is_empty() {
        return true;
    }
    let artist = t["artist"].as_str().unwrap_or("");
    let title = t["title"].as_str().unwrap_or("");
    match lang {
        "ru" => has_cyrillic(artist) || has_cyrillic(title),
        "foreign" => !has_cyrillic(artist) && !has_cyrillic(title),
        "instrumental" => matches!(track_genre_id(t), 6 | 4 | 16),
        _ => true,
    }
}

/// Official VK Audio genre taxonomy (never keyword search!):
/// 1=Rock, 2=Pop, 3=Rap&Hip-Hop, 4=EasyListening, 5=Dance&House, 6=Instrumental,
/// 7=Metal, 8=Dubstep, 10=DnB, 11=Trance, 14=Acoustic&Vocal, 15=Reggae,
/// 16=Classical, 17=IndiePop, 21=Alternative, 22=Electropop&Disco, 1001=Jazz&Blues
fn mood_genre_ids(mood: &str) -> (&'static [u64], &'static [u64]) {
    match mood {
        "happy" => (&[2, 22], &[2, 5, 15, 22]),
        "sad" => (&[17, 14], &[14, 17, 21, 16, 1001]),
        "active" => (&[5, 3], &[1, 3, 5, 7, 8, 10, 11, 21]),
        "calm" => (&[6, 4], &[4, 6, 14, 16, 17, 1001]),
        _ => (&[], &[]),
    }
}

/// Reorder tracks so no single artist floods the top of a mix (soft cap: 2 tracks per artist first).
fn diversify_artists(tracks: Vec<Value>, max_per_artist: usize) -> Vec<Value> {
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut primary = Vec::with_capacity(tracks.len());
    let mut overflow = Vec::new();
    for t in tracks {
        let a = norm_artist(&t);
        if a.is_empty() {
            primary.push(t);
            continue;
        }
        let c = counts.entry(a).or_insert(0);
        if *c < max_per_artist {
            *c += 1;
            primary.push(t);
        } else {
            overflow.push(t);
        }
    }
    primary.extend(overflow);
    primary
}

fn discover_genre_spec(id: &str, requested_gid: Option<u32>) -> (Vec<u64>, Vec<u64>) {
    match id {
        "pop" => (vec![2, 22], vec![2, 22]),
        "hiphop" => (vec![3], vec![3]),
        "rap" => (vec![3], vec![3]),
        "rock" => (vec![1, 21], vec![1, 21]),
        "electronic" => (vec![5, 22, 11], vec![5, 8, 10, 11, 22]),
        "indie" => (vec![17, 21], vec![17, 21, 14]),
        "lofi" => (vec![6, 4, 1001], vec![4, 6, 14, 1001]),
        "metal" => (vec![7, 21], vec![7]),
        "workout" => (vec![5, 10, 3], vec![3, 5, 7, 8, 10, 11, 21]),
        "road" => (vec![1, 22, 2], vec![1, 2, 5, 17, 21, 22]),
        "focus" => (vec![6, 16, 4], vec![4, 6, 16, 1001]),
        "evening" => (vec![4, 14, 1001], vec![4, 6, 14, 17, 1001]),
        "drive" => (vec![8, 10, 3], vec![3, 5, 7, 8, 10, 21]),
        "night" => (vec![11, 22, 17], vec![4, 5, 11, 17, 22]),
        _ => {
            if let Some(g) = requested_gid {
                let g64 = u64::from(g);
                (vec![g64], vec![g64])
            } else {
                (vec![2], vec![1, 2, 3, 5, 17, 22])
            }
        }
    }
}

fn mood_seed_artists(mood: &str) -> &'static [&'static str] {
    match mood {
        "happy" => &["Dua Lipa", "The Weeknd", "Zivert", "Calvin Harris", "Harry Styles", "JONY"],
        "sad" => &["Billie Eilish", "Cigarettes After Sex", "Lana Del Rey", "Joji", "Три дня дождя", "Сироткин"],
        "active" => &["The Prodigy", "Pendulum", "Kordhell", "NEFFEX", "Skrillex", "Linkin Park"],
        "calm" => &["Ludovico Einaudi", "Nils Frahm", "Jinsang", "Tycho", "Bonobo", "Ólafur Arnalds"],
        _ => &[],
    }
}

/// Curated representative artists used ONLY to seed VK's ML `audio.getRecommendations(target_audio=...)`.
/// Raw search results are NEVER returned directly to users.
fn discover_seed_artists(id: &str) -> &'static [&'static str] {
    match id {
        "pop" => &[
            "The Weeknd", "Dua Lipa", "Billie Eilish", "Zivert", "ANNA ASTI",
            "MONA", "Harry Styles", "Sabrina Carpenter", "JONY", "МОТ",
        ],
        "hiphop" => &[
            "Travis Scott", "Kendrick Lamar", "Metro Boomin", "Future", "Drake",
            "21 Savage", "A$AP Rocky", "Playboi Carti", "Don Toliver", "Kanye West",
        ],
        "rap" => &[
            "Скриптонит", "Miyagi & Эндшпиль", "FRIENDLY THUG 52 NGG", "OBLADAET", "ALBLAK 52",
            "Big Baby Tape", "OG Buda", "MACAN", "kizaru", "Баста",
        ],
        "rock" => &[
            "Arctic Monkeys", "Linkin Park", "Кино", "Король и Шут", "Muse",
            "Bring Me The Horizon", "Сплин", "Три дня дождя", "Nirvana", "Земфира",
        ],
        "electronic" => &[
            "Fred again..", "Disclosure", "RÜFÜS DU SOL", "Skrillex", "Calvin Harris",
            "Peggy Gou", "deadmau5", "Flume", "Anyma", "Bicep",
        ],
        "indie" => &[
            "Tame Impala", "Mac DeMarco", "Сироткин", "Дайте танк (!)", "The Neighbourhood",
            "Phoebe Bridgers", "Wallows", "Clairo", "Перемотка", "Børns",
        ],
        "lofi" => &[
            "Jinsang", "Idealism", "Kupla", "eevee", "SwuM",
            "Nujabes", "L'Indécis", "Purrple Cat", "Mondo Loops", "j'san",
        ],
        "metal" => &[
            "Slipknot", "Rammstein", "Metallica", "System Of A Down", "Slaughter to Prevail",
            "Ария", "Architects", "Deftones", "Korn", "Lorna Shore",
        ],
        "workout" => &[
            "NEFFEX", "The Prodigy", "Pendulum", "Skillet", "Eminem",
            "NF", "Sub Focus", "Chase & Status", "Zardonic", "Linkin Park",
        ],
        "road" => &[
            "The Weeknd", "Tame Impala", "Daft Punk", "M83", "Imagine Dragons",
            "Twenty One Pilots", "Скриптонит", "Coldplay", "Foster The People", "Баста",
        ],
        "focus" => &[
            "Ludovico Einaudi", "Ólafur Arnalds", "Nils Frahm", "Max Richter", "Tycho",
            "Brian Eno", "Hans Zimmer", "Bonobo", "Hammock", "Kiasmos",
        ],
        "evening" => &[
            "Cigarettes After Sex", "Lana Del Rey", "Frank Ocean", "Men I Trust", "Rhye",
            "Sade", "The xx", "Chet Faker", "Joji", "FKA twigs",
        ],
        "drive" => &[
            "Kordhell", "DVRST", "INTERWORLD", "PlayaPhonk", "Pharmacist",
            "KSLV Noh", "LXST CXNTURY", "SXMPRA", "SHADXWBXRN", "Ghostface Playa",
        ],
        "night" => &[
            "Kavinsky", "The Midnight", "Timecop1983", "Molchat Doma", "Mr.Kitty",
            "Home", "Lorn", "M83", "Crystal Castles", "Boy Harsher",
        ],
        _ => &[
            "The Weeknd", "Tame Impala", "Dua Lipa", "Arctic Monkeys", "Daft Punk", "Billie Eilish",
        ],
    }
}

fn discover_forbidden_genres(id: &str) -> &'static [u64] {
    match id {
        "focus" | "lofi" | "evening" => &[7, 8, 10, 12],
        "metal" => &[2, 4, 12, 15, 16],
        "rock" => &[12, 16],
        "classical" => &[3, 7, 8, 12],
        "pop" => &[7, 12, 16],
        "hiphop" | "rap" => &[7, 12, 16],
        "electronic" => &[12, 16],
        "drive" | "workout" => &[4, 12, 16],
        _ => &[],
    }
}

static DISCOVER_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn fetch_artist_seed(a: &App, key: &str, artist: &str, pick_idx: usize) -> Option<Value> {
    let v = call(
        a,
        key,
        "audio.search",
        json!({"q": artist, "performer_only": 1, "count": 10, "sort": 2}),
    )
    .await
    .ok()?;
    let list: Vec<Value> = tracks(&v)
        .into_iter()
        .filter(|t| {
            t["vkOwnerId"].as_i64().is_some()
                && t["vkAudioId"].as_i64().is_some()
                && t["url"].as_str().is_some_and(|u| !u.is_empty())
        })
        .collect();
    if list.is_empty() {
        None
    } else {
        Some(list[pick_idx % list.len()].clone())
    }
}

async fn cached_library(a: &App, key: &str) -> Vec<Value> {
    if key.is_empty() {
        return vec![];
    }
    {
        let guard = a.vk_lib_cache.lock().await;
        if let Some((cached_key, ts, tracks)) = guard.as_ref() {
            if cached_key == key && ts.elapsed() < Duration::from_secs(600) {
                return tracks.clone();
            }
        }
    }
    if let Ok((t, _)) = library(a, key, json!({})).await {
        *a.vk_lib_cache.lock().await = Some((key.to_string(), Instant::now(), t.clone()));
        t
    } else {
        vec![]
    }
}

async fn cached_recs(a: &App, key: &str, force: bool) -> Vec<Value> {
    if key.is_empty() {
        return vec![];
    }
    if !force {
        let guard = a.vk_recs_cache.lock().await;
        if let Some((cached_key, ts, tracks)) = guard.as_ref() {
            if cached_key == key && ts.elapsed() < Duration::from_secs(180) {
                return tracks.clone();
            }
        }
    }
    // Pull 2 pages of VK personalized ML recommendations in parallel (up to ~350-400 fresh tracks!)
    let (p1, p2) = tokio::join!(
        call(
            a,
            key,
            "audio.getRecommendations",
            json!({"count": 200, "offset": 0, "shuffle": 1}),
        ),
        call(
            a,
            key,
            "audio.getRecommendations",
            json!({"count": 200, "offset": 200, "shuffle": 1}),
        ),
    );
    let mut list = Vec::new();
    let mut seen = HashSet::new();
    for res in [p1, p2] {
        if let Ok(v) = res {
            for t in tracks(&v) {
                if seen.insert(t["id"].clone()) {
                    list.push(t);
                }
            }
        }
    }
    if !list.is_empty() {
        *a.vk_recs_cache.lock().await = Some((key.to_string(), Instant::now(), list.clone()));
    }
    list
}

async fn fetch_popular(a: &App, key: &str, genre_id: Option<u64>, only_eng: u8, count: u32) -> Vec<Value> {
    let mut args = json!({"count": count, "only_eng": only_eng});
    if let Some(g) = genre_id {
        args["genre_id"] = json!(g);
    }
    call(a, key, "audio.getPopular", args)
        .await
        .map(|v| tracks(&v))
        .unwrap_or_default()
}

async fn fetch_target_recs(a: &App, key: &str, seed: &Value, count: u32) -> Vec<Value> {
    if let (Some(oid), Some(aid)) = (seed["vkOwnerId"].as_i64(), seed["vkAudioId"].as_i64()) {
        call(
            a,
            key,
            "audio.getRecommendations",
            json!({"target_audio": format!("{oid}_{aid}"), "count": count, "shuffle": 1}),
        )
        .await
        .map(|v| tracks(&v))
        .unwrap_or_default()
    } else {
        vec![]
    }
}

fn track_source_key(t: &Value) -> &'static str {
    match t["source"].as_str().unwrap_or("") {
        "vk" => "vk",
        "yandex" => "yandex",
        "spotify" => "spotify",
        "soundcloud" => "soundcloud",
        "youtube" => "youtube",
        _ => {
            let id = t["id"].as_str().unwrap_or("");
            if id.starts_with("vk_") {
                "vk"
            } else if id.starts_with("ym_") {
                "yandex"
            } else if id.starts_with("sp_") {
                "spotify"
            } else if id.starts_with("sc_") {
                "soundcloud"
            } else if id.starts_with("yt_") {
                "youtube"
            } else {
                "local"
            }
        }
    }
}

/// Round-robin interleave tracks across connected sources so multi-platform
/// recommendations blend VK, Yandex, Spotify, and SoundCloud evenly from track #1.
fn interleave_by_source(tracks: Vec<Value>) -> Vec<Value> {
    if tracks.len() < 2 {
        return tracks;
    }
    let mut order: Vec<&'static str> = Vec::new();
    let mut buckets: std::collections::HashMap<&'static str, std::collections::VecDeque<Value>> =
        std::collections::HashMap::new();
    for t in tracks {
        let src = track_source_key(&t);
        if !buckets.contains_key(src) {
            order.push(src);
        }
        buckets.entry(src).or_default().push_back(t);
    }
    if order.len() <= 1 {
        return buckets
            .into_values()
            .next()
            .map(Vec::from)
            .unwrap_or_default();
    }
    let mut out = Vec::new();
    loop {
        let mut pushed = false;
        for &src in &order {
            if let Some(q) = buckets.get_mut(src) {
                if let Some(item) = q.pop_front() {
                    out.push(item);
                    pushed = true;
                }
            }
        }
        if !pushed {
            break;
        }
    }
    out
}

fn sources_label(sources: &[&str]) -> String {
    if sources.is_empty() {
        return "RUZTUNE".into();
    }
    if sources.len() >= 4 {
        return "ВСЕ СЕРВИСЫ".into();
    }
    let names: Vec<&'static str> = sources
        .iter()
        .filter_map(|&s| match s {
            "vk" => Some("VK"),
            "yandex" => Some("ЯНДЕКС"),
            "spotify" => Some("SPOTIFY"),
            "soundcloud" => Some("SOUNDCLOUD"),
            "youtube" => Some("YOUTUBE"),
            _ => None,
        })
        .collect();
    if names.is_empty() {
        "RUZTUNE".into()
    } else {
        names.join(" + ")
    }
}

pub async fn discover(State(a): State<Shared>, Json(r): Json<DiscoverReq>) -> Api {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::sync::atomic::Ordering;

    let key = token(&r.token);
    let (primary_gids, allowed_gids) = discover_genre_spec(&r.id, r.genre_id);
    let forbidden_gids = discover_forbidden_genres(&r.id);
    let click_seq = DISCOVER_COUNTER.fetch_add(1, Ordering::Relaxed);

    let (has_vk, has_ym, has_sc, has_sp, has_yt) = (
        !key.is_empty(),
        providers::yandex::is_connected(&a).await,
        providers::soundcloud::is_connected(&a).await,
        providers::spotify::is_connected(&a).await,
        providers::youtube::is_connected(&a).await,
    );
    let use_sc_public = !has_vk && !has_ym && !has_sc && !has_sp && !has_yt;
    let mut active_sources: Vec<&'static str> = Vec::new();
    if has_vk {
        active_sources.push("vk");
    }
    if has_ym {
        active_sources.push("yandex");
    }
    if has_yt {
        active_sources.push("youtube");
    }
    if has_sp {
        active_sources.push("spotify");
    }
    if has_sc || use_sc_public {
        active_sources.push("soundcloud");
    }

    let (played_ids, date_str, nonce) = {
        let s = a.state.lock().await;
        let h = &s["mixHistory"];
        let played: HashSet<Value> = h["playedIds"]
            .as_array()
            .map(|arr| arr.iter().cloned().collect())
            .unwrap_or_default();
        let d = h["date"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
        let n = h["seedNonce"].as_u64().unwrap_or(0);
        (played, d, n)
    };
    let seed_step = (nonce as usize).wrapping_add(click_seq as usize);

    // Fetch ALL active platforms in parallel!
    let (vk_out, ym_out, sc_out, sp_out, yt_out) = tokio::join!(
        async {
            if !has_vk {
                return (vec![], vec![], vec![], vec![]);
            }
            if r.kind == "similar" && !r.query.trim().is_empty() {
                let (search_res, user_lib, recs) = tokio::join!(
                    call(
                        &a,
                        key,
                        "audio.search",
                        json!({"q": r.query.trim(), "count": 6, "sort": 2}),
                    ),
                    cached_library(&a, key),
                    cached_recs(&a, key, false),
                );
                let seeds: Vec<Value> = search_res
                    .map(|v| tracks(&v))
                    .unwrap_or_default()
                    .into_iter()
                    .take(2)
                    .collect();
                let (ml1, ml2) = tokio::join!(
                    async {
                        if let Some(s) = seeds.first() {
                            fetch_target_recs(&a, key, s, 100).await
                        } else {
                            vec![]
                        }
                    },
                    async {
                        if let Some(s) = seeds.get(1) {
                            fetch_target_recs(&a, key, s, 80).await
                        } else {
                            vec![]
                        }
                    }
                );
                let mut ml = ml1;
                ml.extend(ml2);
                return (recs, user_lib, ml, vec![]);
            }

            let g1 = primary_gids.first().copied();
            let first_eng = if r.id == "hiphop" { 1 } else { 0 };
            let artists = discover_seed_artists(&r.id);
            let rot = {
                let mut h = DefaultHasher::new();
                (&r.id, &date_str, nonce, click_seq).hash(&mut h);
                h.finish() as usize
            };
            let art_a = artists[rot % artists.len()];
            let art_b = artists[(rot + 3) % artists.len()];
            let art_c = artists[(rot + 6) % artists.len()];
            let track_pick = (rot / 7) % 5;

            let (recs, user_lib, seed_a, seed_b, seed_c, pop1) = tokio::join!(
                cached_recs(&a, key, false),
                cached_library(&a, key),
                fetch_artist_seed(&a, key, art_a, track_pick),
                fetch_artist_seed(&a, key, art_b, track_pick + 1),
                fetch_artist_seed(&a, key, art_c, track_pick + 2),
                fetch_popular(&a, key, g1, first_eng, 100),
            );

            let is_primary = |t: &Value| {
                let gid = track_genre_id(t);
                gid > 0 && primary_gids.contains(&gid)
            };
            let vk_lib_ids: HashSet<Value> = user_lib.iter().map(|t| t["id"].clone()).collect();
            let pers_seed = recs
                .iter()
                .filter(|t| is_primary(t) && !vk_lib_ids.contains(&t["id"]))
                .nth(rot % 3)
                .or_else(|| user_lib.iter().filter(|t| is_primary(t)).nth(rot % 4))
                .cloned();
            let s1 = seed_a;
            let s2 = seed_b;
            let s3 = pers_seed.or(seed_c);

            let (ml1, ml2, ml3) = tokio::join!(
                async {
                    if let Some(ref s) = s1 {
                        fetch_target_recs(&a, key, s, 100).await
                    } else {
                        vec![]
                    }
                },
                async {
                    if let Some(ref s) = s2 {
                        fetch_target_recs(&a, key, s, 100).await
                    } else {
                        vec![]
                    }
                },
                async {
                    if let Some(ref s) = s3 {
                        fetch_target_recs(&a, key, s, 100).await
                    } else {
                        vec![]
                    }
                },
            );
            let mut ml = Vec::with_capacity(ml1.len() + ml2.len() + ml3.len());
            ml.extend(ml1);
            ml.extend(ml2);
            ml.extend(ml3);
            (recs, user_lib, ml, pop1)
        },
        async {
            if !has_ym {
                return (vec![], vec![]);
            }
            tokio::join!(
                providers::yandex::discover_internal(&a, &r.kind, &r.id, &r.query, seed_step),
                providers::yandex::library_cached(&a)
            )
        },
        async {
            if !has_sc && !use_sc_public {
                return (vec![], vec![]);
            }
            tokio::join!(
                providers::soundcloud::discover_internal(&a, &r.kind, &r.id, &r.query, seed_step),
                async {
                    if has_sc {
                        providers::soundcloud::library_cached(&a).await
                    } else {
                        vec![]
                    }
                }
            )
        },
        async {
            if !has_sp {
                return (vec![], vec![]);
            }
            tokio::join!(
                providers::spotify::discover_internal(&a, &r.kind, &r.id, &r.query, seed_step),
                providers::spotify::library_cached(&a)
            )
        },
        async {
            if !has_yt {
                return (vec![], vec![]);
            }
            tokio::join!(
                providers::youtube::discover_internal(&a, &r.kind, &r.id, &r.query, seed_step),
                providers::youtube::library_cached(&a)
            )
        }
    );

    let (vk_recs, vk_lib, vk_ml, vk_pop) = vk_out;
    let (ym_tracks, ym_lib) = ym_out;
    let (sc_tracks, sc_lib) = sc_out;
    let (sp_tracks, sp_lib) = sp_out;
    let (yt_tracks, yt_lib) = yt_out;

    // Exclude tracks already saved in ANY connected service library!
    let mut lib_ids: HashSet<Value> = HashSet::new();
    let mut lib_keys: HashSet<String> = HashSet::new();
    for t in vk_lib
        .iter()
        .chain(ym_lib.iter())
        .chain(sc_lib.iter())
        .chain(sp_lib.iter())
        .chain(yt_lib.iter())
    {
        lib_ids.insert(t["id"].clone());
        let k = norm_key(t);
        if !k.is_empty() {
            lib_keys.insert(k);
        }
    }
    let is_in_lib = |t: &Value| {
        let k = norm_key(t);
        lib_ids.contains(&t["id"]) || (!k.is_empty() && lib_keys.contains(&k))
    };
    let is_allowed = |t: &Value| {
        let gid = track_genre_id(t);
        gid > 0 && allowed_gids.contains(&gid)
    };
    let is_forbidden = |t: &Value| {
        let gid = track_genre_id(t);
        gid > 0 && forbidden_gids.contains(&gid)
    };

    let mut tier1_fresh: Vec<Value> = vec![];
    let mut tier2_fresh: Vec<Value> = vec![];
    let mut tier3_played_fresh: Vec<Value> = vec![];
    let mut tier4_recs_any: Vec<Value> = vec![];

    // 1. VK results (strict genre matching for genre/mood; full ML wave for similar)
    if has_vk {
        if r.kind == "similar" {
            for t in vk_ml {
                if is_in_lib(&t) {
                    continue;
                }
                if played_ids.contains(&t["id"]) {
                    tier3_played_fresh.push(t);
                } else {
                    tier1_fresh.push(t);
                }
            }
            for t in vk_recs {
                if !is_in_lib(&t) {
                    tier4_recs_any.push(t);
                }
            }
        } else {
            for t in vk_recs {
                if is_in_lib(&t) || is_forbidden(&t) {
                    continue;
                }
                if is_allowed(&t) {
                    if played_ids.contains(&t["id"]) {
                        tier3_played_fresh.push(t);
                    } else {
                        tier1_fresh.push(t);
                    }
                } else {
                    tier4_recs_any.push(t);
                }
            }
            for t in vk_ml.into_iter().chain(vk_pop.into_iter()) {
                if is_in_lib(&t) || is_forbidden(&t) {
                    continue;
                }
                let gid = track_genre_id(&t);
                if played_ids.contains(&t["id"]) {
                    tier3_played_fresh.push(t);
                } else if is_allowed(&t) || gid == 0 || gid == 18 {
                    tier1_fresh.push(t);
                } else {
                    tier2_fresh.push(t);
                }
            }
        }
    }

    // 2. Yandex Music, YouTube Music, Spotify & SoundCloud native genre/mood/similar discoveries
    for t in ym_tracks
        .into_iter()
        .chain(yt_tracks.into_iter())
        .chain(sp_tracks.into_iter())
        .chain(sc_tracks.into_iter())
    {
        if is_in_lib(&t) {
            continue;
        }
        if played_ids.contains(&t["id"]) {
            tier3_played_fresh.push(t);
        } else {
            tier1_fresh.push(t);
        }
    }

    // Local fallback only if all online sources yielded nothing
    if tier1_fresh.is_empty() && tier2_fresh.is_empty() && tier3_played_fresh.is_empty() {
        let s = a.state.lock().await;
        tier4_recs_any.extend(s["localTracks"].as_array().unwrap().iter().cloned());
    }

    let shuffle_list = |list: &mut Vec<Value>, salt: &str| {
        list.sort_by_cached_key(|t| {
            let mut hash = DefaultHasher::new();
            (salt, &r.id, &date_str, nonce, click_seq, &t["id"]).hash(&mut hash);
            hash.finish()
        });
    };
    shuffle_list(&mut tier1_fresh, "disc_t1");
    shuffle_list(&mut tier2_fresh, "disc_t2");
    shuffle_list(&mut tier3_played_fresh, "disc_t3");
    shuffle_list(&mut tier4_recs_any, "disc_t4");

    let dislikes = a.state.lock().await["dislikes"].clone();
    tier1_fresh.retain(|t| !library::is_track_disliked(&dislikes, t));
    tier2_fresh.retain(|t| !library::is_track_disliked(&dislikes, t));
    tier3_played_fresh.retain(|t| !library::is_track_disliked(&dislikes, t));
    tier4_recs_any.retain(|t| !library::is_track_disliked(&dislikes, t));

    let tier1_fresh = diversify_artists(interleave_by_source(tier1_fresh), 3);
    let tier2_fresh = diversify_artists(interleave_by_source(tier2_fresh), 3);
    let tier3_played_fresh = diversify_artists(interleave_by_source(tier3_played_fresh), 3);
    let tier4_recs_any = diversify_artists(interleave_by_source(tier4_recs_any), 3);

    let mut seen = HashSet::new();
    let mut seen_keys = HashSet::new();
    let mut final_tracks = vec![];
    for t in tier1_fresh
        .into_iter()
        .chain(tier2_fresh.into_iter())
        .chain(tier3_played_fresh.into_iter())
        .chain(tier4_recs_any.into_iter())
    {
        if final_tracks.len() >= 75 {
            break;
        }
        let k = norm_key(&t);
        if t["url"].as_str().is_some_and(|u| !u.is_empty())
            && seen.insert(t["id"].clone())
            && (k.is_empty() || seen_keys.insert(k))
        {
            final_tracks.push(t);
        }
    }

    let covers: Vec<_> = final_tracks
        .iter()
        .filter_map(|t| t["cover"].as_str())
        .take(4)
        .collect();
    let src_lbl = sources_label(&active_sources);
    let badge = match r.kind.as_str() {
        "genre" => format!("ЖАНР • {src_lbl}"),
        "similar" => format!("ВОЛНА ПО ТРЕКУ • {src_lbl}"),
        _ => format!("НАСТРОЕНИЕ • {src_lbl}"),
    };
    let subtitle = if r.kind == "similar" {
        format!("{} похожих треков • {}", final_tracks.len(), src_lbl)
    } else {
        format!("{} треков • {}", final_tracks.len(), src_lbl)
    };
    Ok(Json(json!({
        "section": {
            "id": format!("discover_{}", r.id),
            "title": if r.title.is_empty() { "Подборка".to_string() } else { r.title },
            "subtitle": subtitle,
            "badge": badge,
            "activeSources": active_sources,
            "covers": covers,
            "trackCount": final_tracks.len(),
            "tracks": final_tracks
        }
    })))
}

pub async fn mixes(State(a): State<Shared>, Json(r): Json<Mix>) -> Api {
    let key = token(&r.token);
    let mut recs = vec![];
    let mut user_lib = vec![];
    let mut popular = vec![];
    let mut similar = vec![];
    let mut mood_pool = vec![];

    let mut hist = Value::Null;
    let _ = a
        .update(|s| {
            let h = history(s);
            if r.force_refresh {
                h["seedNonce"] = json!(h["seedNonce"].as_u64().unwrap_or(0) + 1)
            }
            hist = h.clone();
        })
        .await?;
    let nonce = hist["seedNonce"].as_u64().unwrap_or(0) as usize;

    let (has_vk, has_ym, has_sc, has_sp, has_yt) = (
        !key.is_empty(),
        providers::yandex::is_connected(&a).await,
        providers::soundcloud::is_connected(&a).await,
        providers::spotify::is_connected(&a).await,
        providers::youtube::is_connected(&a).await,
    );
    let mut active_sources: Vec<&'static str> = Vec::new();
    if has_vk {
        active_sources.push("vk");
    }
    if has_ym {
        active_sources.push("yandex");
    }
    if has_yt {
        active_sources.push("youtube");
    }
    if has_sp {
        active_sources.push("spotify");
    }
    if has_sc {
        active_sources.push("soundcloud");
    }

    if !active_sources.is_empty() {
        let (vk_res, ym_res, sc_res, sp_res, yt_res) = tokio::join!(
            async {
                if !has_vk {
                    return (vec![], vec![], vec![], vec![], vec![]);
                }
                let (mood_prim, _) = mood_genre_ids(&r.prefs.mood);
                let mood_g1 = mood_prim.first().copied();
                let mood_artists = mood_seed_artists(&r.prefs.mood);
                let mood_art = if mood_artists.is_empty() {
                    None
                } else {
                    Some(mood_artists[nonce % mood_artists.len()])
                };
                let want_inst = r.prefs.language == "instrumental";

                let (r_recs, r_lib, r_pop_ru, r_pop_en, r_mood_pop, r_mood_seed, r_inst_seed) = tokio::join!(
                    cached_recs(&a, key, r.force_refresh),
                    cached_library(&a, key),
                    fetch_popular(&a, key, None, 0, 180),
                    fetch_popular(&a, key, None, 1, 100),
                    async {
                        if let Some(g) = mood_g1 {
                            fetch_popular(&a, key, Some(g), 0, 80).await
                        } else {
                            vec![]
                        }
                    },
                    async {
                        if let Some(art) = mood_art {
                            fetch_artist_seed(&a, key, art, nonce % 4).await
                        } else {
                            None
                        }
                    },
                    async {
                        if want_inst {
                            fetch_artist_seed(&a, key, "Ludovico Einaudi", nonce % 4).await
                        } else {
                            None
                        }
                    },
                );

                let mut v_pop = Vec::new();
                if r.prefs.language == "foreign" {
                    v_pop.extend(r_pop_en);
                    v_pop.extend(r_pop_ru);
                } else {
                    v_pop.extend(r_pop_ru);
                    v_pop.extend(r_pop_en);
                }
                let mut v_mood = r_mood_pop;

                let lib_len = r_lib.len();
                let pick_lib = |offset: usize| -> Option<Value> {
                    if lib_len == 0 {
                        None
                    } else {
                        Some(r_lib[(nonce * 3 + offset) % lib_len].clone())
                    }
                };
                let seed1 = pick_lib(0);
                let seed2 = if lib_len > 3 { pick_lib(3) } else { None };
                let seed3 = if lib_len > 7 { pick_lib(7) } else { None };

                let (sim1, sim2, sim3, mood_ml, inst_ml) = tokio::join!(
                    async {
                        if let Some(ref s) = seed1 {
                            fetch_target_recs(&a, key, s, 70).await
                        } else {
                            vec![]
                        }
                    },
                    async {
                        if let Some(ref s) = seed2 {
                            fetch_target_recs(&a, key, s, 70).await
                        } else {
                            vec![]
                        }
                    },
                    async {
                        if let Some(ref s) = seed3 {
                            fetch_target_recs(&a, key, s, 70).await
                        } else {
                            vec![]
                        }
                    },
                    async {
                        if let Some(ref s) = r_mood_seed {
                            fetch_target_recs(&a, key, s, 80).await
                        } else {
                            vec![]
                        }
                    },
                    async {
                        if let Some(ref s) = r_inst_seed {
                            fetch_target_recs(&a, key, s, 80).await
                        } else {
                            vec![]
                        }
                    },
                );
                let mut v_sim = Vec::new();
                v_sim.extend(sim1);
                v_sim.extend(sim2);
                v_sim.extend(sim3);
                v_mood.extend(mood_ml);
                v_mood.extend(inst_ml);
                (r_recs, r_lib, v_pop, v_sim, v_mood)
            },
            async {
                if !has_ym {
                    return (vec![], vec![], vec![], vec![], vec![]);
                }
                let ym_mood_st = providers::yandex::mood_station_for(&r.prefs.mood);
                let (w1, w2, lib, chart, mood_w) = tokio::join!(
                    providers::yandex::rotor_tracks_internal(&a, "user:onyourwave", 5, nonce),
                    providers::yandex::rotor_tracks_internal(&a, "user:onyourwave", 3, nonce + 13),
                    providers::yandex::library_cached(&a),
                    providers::yandex::new_releases_and_chart_internal(&a),
                    async {
                        if let Some(st) = ym_mood_st {
                            providers::yandex::rotor_tracks_internal(&a, st, 3, nonce + 5).await
                        } else {
                            vec![]
                        }
                    }
                );
                let mut y_recs = w1;
                let y_sim = w2.clone();
                y_recs.extend(w2);
                (y_recs, lib, chart, y_sim, mood_w)
            },
            async {
                if !has_sc {
                    return (vec![], vec![], vec![]);
                }
                providers::soundcloud::mix_pools_internal(&a, nonce).await
            },
            async {
                if !has_sp {
                    return (vec![], vec![], vec![]);
                }
                providers::spotify::mix_pools_internal(&a, nonce).await
            },
            async {
                if !has_yt {
                    return (vec![], vec![], vec![]);
                }
                providers::youtube::mix_pools_internal(&a, nonce).await
            }
        );

        let (vk_r, vk_l, vk_p, vk_s, vk_m) = vk_res;
        let (ym_r, ym_l, ym_p, ym_s, ym_m) = ym_res;
        let (sc_r, sc_l, sc_p) = sc_res;
        let (sp_r, sp_l, sp_p) = sp_res;
        let (yt_r, yt_l, yt_p) = yt_res;

        recs.extend(vk_r);
        recs.extend(ym_r);
        recs.extend(yt_r.clone());
        recs.extend(sp_r.clone());
        recs.extend(sc_r.clone());

        user_lib.extend(vk_l);
        user_lib.extend(ym_l);
        user_lib.extend(yt_l);
        user_lib.extend(sp_l);
        user_lib.extend(sc_l);

        popular.extend(vk_p);
        popular.extend(ym_p);
        popular.extend(yt_p);
        popular.extend(sp_p);
        popular.extend(sc_p);

        similar.extend(vk_s);
        similar.extend(ym_s);
        similar.extend(yt_r);
        similar.extend(sp_r);
        similar.extend(sc_r);

        mood_pool.extend(vk_m);
        mood_pool.extend(ym_m);
    }

    let (local_tracks, liked_cache, dislikes) = {
        let s = a.state.lock().await;
        (
            s["localTracks"].as_array().cloned().unwrap_or_default(),
            s["likedTracksCache"]
                .as_object()
                .map(|m| m.values().cloned().collect::<Vec<_>>())
                .unwrap_or_default(),
            s["dislikes"].clone(),
        )
    };
    user_lib.extend(local_tracks);
    user_lib.extend(liked_cache);
    recs.retain(|t| !library::is_track_disliked(&dislikes, t));
    user_lib.retain(|t| !library::is_track_disliked(&dislikes, t));
    popular.retain(|t| !library::is_track_disliked(&dislikes, t));
    similar.retain(|t| !library::is_track_disliked(&dislikes, t));
    mood_pool.retain(|t| !library::is_track_disliked(&dislikes, t));

    Ok(Json(json!({
        "mixes": build_rich(recs, user_lib, popular, similar, mood_pool, &hist, &r.prefs, &active_sources)
    })))
}

pub async fn similar_tracks_for_dislike(a: &App, track: &Value) -> Vec<Value> {
    let raw_tok = {
        let s = a.state.lock().await;
        s["vkToken"].as_str().unwrap_or("").to_owned()
    };
    let key = token(&raw_tok);
    if key.is_empty() {
        return vec![];
    }
    if track["vkOwnerId"].as_i64().is_some() && track["vkAudioId"].as_i64().is_some() {
        return fetch_target_recs(a, key, track, 30).await;
    }
    let q = format!(
        "{} {}",
        track["artist"].as_str().unwrap_or(""),
        track["title"].as_str().unwrap_or("")
    )
    .trim()
    .to_owned();
    if q.is_empty() {
        return vec![];
    }
    if let Ok(list) = search_raw(a, key, &q, 3).await {
        if let Some(first) = list.first() {
            return fetch_target_recs(a, key, first, 30).await;
        }
    }
    vec![]
}

fn build_rich(
    recs: Vec<Value>,
    user_lib: Vec<Value>,
    popular: Vec<Value>,
    similar_raw: Vec<Value>,
    mood_pool: Vec<Value>,
    h: &Value,
    prefs: &MixPrefs,
    active_sources: &[&str],
) -> Value {
    use std::hash::{DefaultHasher, Hash, Hasher};

    const HERO_LIMIT: usize = 100;
    const SECTION_LIMIT: usize = 75;

    let played: HashSet<Value> = h["playedIds"]
        .as_array()
        .map(|a| a.iter().cloned().collect())
        .unwrap_or_default();

    let clean_dedup = |items: Vec<Value>, skip_played: bool| -> Vec<Value> {
        let mut seen_ids = HashSet::new();
        items
            .into_iter()
            .filter(|t| {
                t["url"].as_str().is_some_and(|u| !u.is_empty())
                    && (!skip_played || !played.contains(&t["id"]))
                    && seen_ids.insert(t["id"].clone())
            })
            .collect()
    };

    let mut lib_clean = clean_dedup(user_lib, true);
    let mut recs_clean = clean_dedup(recs, true);
    let mut pop_clean = clean_dedup(popular, true);
    let mut sim_clean = clean_dedup(similar_raw, true);
    let mut mood_clean = clean_dedup(mood_pool, true);

    let lib_ids: HashSet<Value> = lib_clean.iter().map(|t| t["id"].clone()).collect();
    let lib_keys: HashSet<String> = lib_clean
        .iter()
        .map(norm_key)
        .filter(|k| !k.is_empty())
        .collect();
    let lib_artists: HashSet<String> = lib_clean
        .iter()
        .map(norm_artist)
        .filter(|a| !a.is_empty())
        .collect();

    let is_in_lib = |t: &Value| {
        let k = norm_key(t);
        lib_ids.contains(&t["id"]) || (!k.is_empty() && lib_keys.contains(&k))
    };

    let sort_seeded = |list: &mut Vec<Value>, salt: &str| {
        list.sort_by_cached_key(|t| {
            let mut hash = DefaultHasher::new();
            (salt, &h["date"], &h["seedNonce"], &t["id"]).hash(&mut hash);
            hash.finish()
        });
    };

    sort_seeded(&mut lib_clean, "lib");
    sort_seeded(&mut recs_clean, "recs");
    sort_seeded(&mut pop_clean, "pop");
    sort_seeded(&mut sim_clean, "sim");
    sort_seeded(&mut mood_clean, "mood");

    let lib_clean = interleave_by_source(lib_clean);
    let recs_clean = interleave_by_source(recs_clean);
    let pop_clean = interleave_by_source(pop_clean);
    let sim_clean = interleave_by_source(sim_clean);
    let mood_clean = interleave_by_source(mood_clean);

    // 1. Fresh personalized recs + wave expansions NOT already in user's library
    let mut fresh_pool: Vec<Value> = Vec::new();
    let mut fresh_seen_ids = HashSet::new();
    let mut fresh_seen_keys = HashSet::new();
    for t in recs_clean.iter().chain(sim_clean.iter()) {
        let k = norm_key(t);
        if !is_in_lib(t)
            && fresh_seen_ids.insert(t["id"].clone())
            && (k.is_empty() || fresh_seen_keys.insert(k))
        {
            fresh_pool.push(t.clone());
        }
    }
    let recs_fresh: Vec<Value> = diversify_artists(interleave_by_source(fresh_pool), 3);

    // 2. Truly independent NEW & CURRENTLY POPULAR releases across connected services
    let sort_newest = |list: &mut Vec<Value>, salt: &str| {
        list.sort_by_cached_key(|t| {
            let bucket = track_date(t) / (14 * 86_400);
            let mut hash = DefaultHasher::new();
            (salt, &h["date"], &h["seedNonce"], &t["id"]).hash(&mut hash);
            (std::cmp::Reverse(bucket), hash.finish())
        });
    };

    let mut new_unrelated: Vec<Value> = pop_clean
        .iter()
        .chain(recs_fresh.iter())
        .filter(|t| !is_in_lib(t) && !lib_artists.contains(&norm_artist(t)))
        .cloned()
        .collect();
    {
        let mut seen_new = HashSet::new();
        let mut seen_new_keys = HashSet::new();
        new_unrelated.retain(|t| {
            let k = norm_key(t);
            seen_new.insert(t["id"].clone()) && (k.is_empty() || seen_new_keys.insert(k))
        });
    }
    sort_newest(&mut new_unrelated, "new_rel_indep");
    new_unrelated = interleave_by_source(new_unrelated);

    if new_unrelated.len() < SECTION_LIMIT {
        let mut extra: Vec<Value> = pop_clean
            .iter()
            .chain(recs_fresh.iter())
            .filter(|t| !is_in_lib(t) && !new_unrelated.iter().any(|x| x["id"] == t["id"]))
            .cloned()
            .collect();
        let mut seen_extra = HashSet::new();
        extra.retain(|t| seen_extra.insert(t["id"].clone()));
        sort_newest(&mut extra, "new_rel_pop");
        new_unrelated.extend(interleave_by_source(extra));
    }
    let new_unrelated = diversify_artists(new_unrelated, 3);

    // 3. Build Hero Mix ("Специально для вас", up to 100 tracks!) respecting MixPrefs
    let (_, mood_allowed) = mood_genre_ids(&prefs.mood);
    let filter_mood = |src: &[Value]| -> Vec<Value> {
        if mood_allowed.is_empty() {
            return src.to_vec();
        }
        let filtered: Vec<Value> = src
            .iter()
            .filter(|t| {
                let gid = track_genre_id(t);
                gid > 0 && mood_allowed.contains(&gid)
            })
            .cloned()
            .collect();
        if filtered.len() >= 12 {
            filtered
        } else {
            src.to_vec()
        }
    };

    let filter_lang = |src: &[Value]| -> Vec<Value> {
        let filtered: Vec<Value> = src
            .iter()
            .filter(|t| matches_language(t, &prefs.language))
            .cloned()
            .collect();
        if filtered.len() >= 14 {
            filtered
        } else {
            src.to_vec()
        }
    };

    let mut hero_tracks: Vec<Value> = vec![];
    let mut hero_seen: HashSet<Value> = HashSet::new();
    let mut hero_keys: HashSet<String> = HashSet::new();
    fn push_unique(
        dest: &mut Vec<Value>,
        seen: &mut HashSet<Value>,
        seen_keys: &mut HashSet<String>,
        src: &[Value],
        limit: usize,
    ) {
        let mut added = 0;
        for t in src {
            if added >= limit {
                break;
            }
            let k = norm_key(t);
            if seen.insert(t["id"].clone()) && (k.is_empty() || seen_keys.insert(k)) {
                dest.push(t.clone());
                added += 1;
            }
        }
    }

    let f_mood: Vec<Value> = filter_lang(&mood_clean)
        .into_iter()
        .filter(|t| !is_in_lib(t))
        .collect();
    let f_recs = filter_lang(&filter_mood(&recs_fresh));
    let f_new = filter_lang(&filter_mood(&new_unrelated));
    let f_lib = filter_lang(&filter_mood(&lib_clean));

    match prefs.familiarity.as_str() {
        "familiar" => {
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_mood, 20);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_lib, 75);
            push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_recs, 25);
            if hero_tracks.len() < HERO_LIMIT {
                let rem = HERO_LIMIT - hero_tracks.len();
                push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_new, rem);
            }
        }
        "unfamiliar" => {
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_mood, 35);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_recs, 65);
            push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_new, 35);
        }
        "new" => {
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_mood, 20);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_new, 75);
            push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_recs, 25);
        }
        _ => {
            // Standard smart balance: ~85% brand-new tailored recommendations + ~15% user favorites
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_mood, 30);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_recs, 85);
            push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_lib, 15);
            if hero_tracks.len() < HERO_LIMIT {
                let rem = HERO_LIMIT - hero_tracks.len();
                push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_new, rem);
            }
            if hero_tracks.len() < HERO_LIMIT {
                let rem = HERO_LIMIT - hero_tracks.len();
                push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &f_lib, rem);
            }
        }
    }
    // Top up up to HERO_LIMIT from unfiltered pools if filtered pools were small (except strict unfamiliar)
    if hero_tracks.len() < HERO_LIMIT {
        let rem = HERO_LIMIT - hero_tracks.len();
        push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &recs_fresh, rem);
    }
    if hero_tracks.len() < HERO_LIMIT {
        let rem = HERO_LIMIT - hero_tracks.len();
        push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &new_unrelated, rem);
    }
    if hero_tracks.len() < HERO_LIMIT && prefs.familiarity != "unfamiliar" && prefs.familiarity != "new" {
        let rem = HERO_LIMIT - hero_tracks.len();
        push_unique(&mut hero_tracks, &mut hero_seen, &mut hero_keys, &lib_clean, rem);
    }
    sort_seeded(&mut hero_tracks, "hero_order");
    let mut hero_tracks = interleave_by_source(hero_tracks);
    hero_tracks.truncate(HERO_LIMIT);

    let make_section = |id: &str,
                        title: &str,
                        subtitle: &str,
                        badge: &str,
                        gradient: &str,
                        mut tracks_list: Vec<Value>| {
        tracks_list.truncate(if id == "mix_daily" {
            HERO_LIMIT
        } else {
            SECTION_LIMIT
        });
        let covers: Vec<_> = tracks_list
            .iter()
            .filter_map(|t| t["cover"].as_str())
            .take(4)
            .collect();
        json!({
            "id": id,
            "title": title,
            "subtitle": subtitle,
            "badge": badge,
            "gradient": gradient,
            "covers": covers,
            "trackCount": tracks_list.len(),
            "tracks": tracks_list
        })
    };

    let sample_artists = |list: &[Value]| -> String {
        let mut names = vec![];
        for t in list {
            if let Some(a) = t["artist"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                let first = a.split([',', '&']).next().unwrap_or(a).trim();
                if !first.is_empty() && !names.iter().any(|n: &String| n.eq_ignore_ascii_case(first))
                {
                    names.push(first.to_string());
                    if names.len() == 3 {
                        break;
                    }
                }
            }
        }
        if names.is_empty() {
            "Новые рекомендации по вашему вкусу".to_string()
        } else {
            format!("Новые треки · {}", names.join(", "))
        }
    };

    // Build personalized "Плейлист дня 1 / 2 / 3" slices (up to 75 tracks each!):
    // ~83% brand-new recommendations (62 tracks) + ~17% user favorites (13 tracks)
    let mut fresh_day_pool = recs_fresh.clone();
    sort_seeded(&mut fresh_day_pool, "day_fresh_clusters");
    let fresh_day_pool = interleave_by_source(fresh_day_pool);
    let day_slice = |offset: usize| -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let mut d_seen: HashSet<Value> = HashSet::new();
        let mut d_keys: HashSet<String> = HashSet::new();
        let fresh_cap = 62usize;
        if !fresh_day_pool.is_empty() {
            let flen = fresh_day_pool.len();
            let take_fresh = (flen / 3).max(1).min(fresh_cap);
            for i in 0..take_fresh {
                let idx = (offset + i * 3) % flen;
                let t = &fresh_day_pool[idx];
                let k = norm_key(t);
                if d_seen.insert(t["id"].clone()) && (k.is_empty() || d_keys.insert(k)) {
                    out.push(t.clone());
                }
            }
            if out.len() < fresh_cap {
                for i in 0..flen {
                    if out.len() >= fresh_cap {
                        break;
                    }
                    let idx = (offset * 11 + i) % flen;
                    let t = &fresh_day_pool[idx];
                    let k = norm_key(t);
                    if d_seen.insert(t["id"].clone()) && (k.is_empty() || d_keys.insert(k)) {
                        out.push(t.clone());
                    }
                }
            }
        }
        if out.len() < fresh_cap && !new_unrelated.is_empty() {
            let nlen = new_unrelated.len();
            for i in 0..nlen {
                if out.len() >= fresh_cap {
                    break;
                }
                let idx = (offset * 13 + i) % nlen;
                let t = &new_unrelated[idx];
                let k = norm_key(t);
                if d_seen.insert(t["id"].clone()) && (k.is_empty() || d_keys.insert(k)) {
                    out.push(t.clone());
                }
            }
        }
        if !lib_clean.is_empty() {
            let llen = lib_clean.len();
            for i in 0..llen {
                if out.len() >= SECTION_LIMIT {
                    break;
                }
                let idx = (offset + i * 3) % llen;
                let t = &lib_clean[idx];
                let k = norm_key(t);
                if d_seen.insert(t["id"].clone()) && (k.is_empty() || d_keys.insert(k)) {
                    out.push(t.clone());
                }
            }
        }
        // If user library is small/empty, top up remaining slots up to 75 from fresh recs & new releases
        if out.len() < SECTION_LIMIT && !fresh_day_pool.is_empty() {
            let flen = fresh_day_pool.len();
            for i in 0..flen {
                if out.len() >= SECTION_LIMIT {
                    break;
                }
                let idx = (offset * 17 + i) % flen;
                let t = &fresh_day_pool[idx];
                let k = norm_key(t);
                if d_seen.insert(t["id"].clone()) && (k.is_empty() || d_keys.insert(k)) {
                    out.push(t.clone());
                }
            }
        }
        if out.len() < SECTION_LIMIT && !new_unrelated.is_empty() {
            let nlen = new_unrelated.len();
            for i in 0..nlen {
                if out.len() >= SECTION_LIMIT {
                    break;
                }
                let idx = (offset * 19 + i) % nlen;
                let t = &new_unrelated[idx];
                let k = norm_key(t);
                if d_seen.insert(t["id"].clone()) && (k.is_empty() || d_keys.insert(k)) {
                    out.push(t.clone());
                }
            }
        }
        sort_seeded(&mut out, match offset {
            0 => "day_ord_1",
            1 => "day_ord_2",
            _ => "day_ord_3",
        });
        interleave_by_source(out)
    };
    let day1 = day_slice(0);
    let day2 = day_slice(1);
    let day3 = day_slice(2);

    let hero_sub = {
        let mut tags = vec![];
        match prefs.mood.as_str() {
            "happy" => tags.push("Радостно"),
            "sad" => tags.push("Грустно"),
            "active" => tags.push("Активно"),
            "calm" => tags.push("Спокойно"),
            _ => {}
        }
        match prefs.familiarity.as_str() {
            "familiar" => tags.push("Знакомое"),
            "unfamiliar" => tags.push("Незнакомое"),
            "new" => tags.push("Новинки"),
            _ => {}
        }
        match prefs.language.as_str() {
            "ru" => tags.push("Русский"),
            "foreign" => tags.push("Иностранный"),
            "instrumental" => tags.push("Без слов"),
            _ => {}
        }
        if tags.is_empty() {
            format!(
                "{} треков • Новое под ваш вкус и любимые хиты",
                hero_tracks.len()
            )
        } else {
            format!("{} треков • {}", hero_tracks.len(), tags.join(" · "))
        }
    };

    let hero_badge = if active_sources.is_empty() {
        format!("RUZTUNE МИКС • {}", h["date"].as_str().unwrap_or(""))
    } else {
        format!("RUZTUNE МИКС • {}", sources_label(active_sources))
    };

    let hero = make_section(
        "mix_daily",
        "Специально для вас",
        &hero_sub,
        &hero_badge,
        "linear-gradient(125deg, #101614 0%, #1d3314 55%, #84cc16 100%)",
        hero_tracks,
    );

    let mut discover_tracks = if !recs_fresh.is_empty() {
        recs_fresh.clone()
    } else {
        new_unrelated.clone()
    };
    if discover_tracks.len() < SECTION_LIMIT {
        let mut dseen: HashSet<Value> = discover_tracks.iter().map(|t| t["id"].clone()).collect();
        for t in &new_unrelated {
            if discover_tracks.len() >= SECTION_LIMIT {
                break;
            }
            if dseen.insert(t["id"].clone()) {
                discover_tracks.push(t.clone());
            }
        }
    }

    let sub1 = sample_artists(&day1);
    let sub2 = sample_artists(&day2);
    let sub3 = sample_artists(&day3);

    let sections = [
        make_section(
            "mix_discover",
            "Открытия",
            "В вашем вкусе",
            "ОТКРЫТИЯ",
            "linear-gradient(160deg, #9333ea 0%, #c026d3 52%, #581c87 100%)",
            discover_tracks,
        ),
        make_section(
            "mix_new",
            "Новинки",
            "Свежие популярные релизы",
            "НОВИНКИ",
            "linear-gradient(160deg, #0891b2 0%, #06b6d4 52%, #164e63 100%)",
            new_unrelated,
        ),
        make_section(
            "mix_day_1",
            "Плейлист дня 1",
            &sub1,
            "МИКС ДНЯ",
            "linear-gradient(160deg, #2563eb 0%, #3b82f6 52%, #1e3a8a 100%)",
            day1,
        ),
        make_section(
            "mix_day_2",
            "Плейлист дня 2",
            &sub2,
            "МИКС ДНЯ",
            "linear-gradient(160deg, #db2777 0%, #ec4899 52%, #831843 100%)",
            day2,
        ),
        make_section(
            "mix_day_3",
            "Плейлист дня 3",
            &sub3,
            "МИКС ДНЯ",
            "linear-gradient(160deg, #ea580c 0%, #f97316 52%, #7c2d12 100%)",
            day3,
        ),
    ];

    // Similar to recently played (prefer tracks not already in user's library, interleaved across sources)
    let mut similar_tracks: Vec<Value> = sim_clean
        .iter()
        .filter(|t| !is_in_lib(t))
        .cloned()
        .collect();
    if similar_tracks.len() < 18 {
        for t in recs_fresh.iter().chain(sim_clean.iter()) {
            if !similar_tracks.iter().any(|x| x["id"] == t["id"]) {
                similar_tracks.push(t.clone());
                if similar_tracks.len() >= 18 {
                    break;
                }
            }
        }
    }
    let mut similar_tracks = interleave_by_source(similar_tracks);
    similar_tracks.truncate(18);

    json!({
        "date": h["date"],
        "prefs": prefs,
        "activeSources": active_sources,
        "hero": hero,
        "sections": sections,
        "similar": similar_tracks
    })
}

#[cfg(test)]
fn build(pool: Vec<Value>, h: &Value) -> Value {
    build_rich(vec![], pool, vec![], vec![], vec![], h, &MixPrefs::default(), &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping() {
        let t = track(
            &json!({"id":42,"owner_id":-5,"url":"https://a.com/music?id=a&b=1","album":{"thumb":{"photo_270":"cover"}}}),
        );
        assert_eq!(t["id"], "vk_-5_42");
        assert_eq!(t["cover"], "cover");
        assert!(t["url"].as_str().unwrap().contains("%26"));
        assert_eq!(
            token("https://oauth.vk.com/blank.html#access_token=test&expires_in=0"),
            "test"
        );
    }
    #[test]
    fn daily() {
        let h = json!({"date":"2026-12-12","playedIds":["b"],"seedNonce":0});
        let a = json!({"id":"a","url":"x"});
        let m = build(vec![a.clone(), a, json!({"id":"b","url":"y"})], &h);
        assert_eq!(m["hero"]["trackCount"], 1);
        assert_eq!(m["sections"].as_array().unwrap().len(), 5)
    }
    #[test]
    fn new_releases_sorted_by_recency() {
        let h = json!({"date":"2026-12-12","playedIds":[],"seedNonce":0});
        let old = json!({"id":"old","artist":"A","title":"Old","url":"u1","date":1500000000u64});
        let recent = json!({"id":"new","artist":"B","title":"New","url":"u2","date":1770000000u64});
        let m = build_rich(
            vec![],
            vec![],
            vec![old, recent],
            vec![],
            vec![],
            &h,
            &MixPrefs::default(),
            &["vk"],
        );
        let new_sec = &m["sections"][1];
        assert_eq!(new_sec["id"], "mix_new");
        assert_eq!(new_sec["tracks"][0]["id"], "new");
    }
    #[test]
    fn day_playlists_are_mostly_new() {
        let h = json!({"date":"2026-12-12","playedIds":[],"seedNonce":0});
        let lib: Vec<Value> = (0..100)
            .map(|i| json!({"id":format!("lib_{i}"),"artist":format!("OldArt{i}"),"title":format!("Old{i}"),"url":"u"}))
            .collect();
        let recs: Vec<Value> = (0..220)
            .map(|i| json!({"id":format!("rec_{i}"),"artist":format!("NewArt{i}"),"title":format!("New{i}"),"url":"u"}))
            .collect();
        let m = build_rich(recs, lib, vec![], vec![], vec![], &h, &MixPrefs::default(), &["vk"]);
        let day1_tracks = m["sections"][2]["tracks"].as_array().unwrap();
        assert_eq!(day1_tracks.len(), 75);
        let fresh_count = day1_tracks
            .iter()
            .filter(|t| t["id"].as_str().unwrap_or("").starts_with("rec_"))
            .count();
        assert!(fresh_count >= 60, "Expected mostly new tracks in day1 (75), got {fresh_count}");
    }
    #[test]
    fn multi_source_mixes_hit_100_and_75_and_interleave() {
        let h = json!({"date":"2026-12-16","playedIds":[],"seedNonce":0});
        let mut recs = Vec::new();
        let mut pop = Vec::new();
        for i in 0..80 {
            recs.push(json!({"id":format!("vk_1_{i}"),"source":"vk","artist":format!("VkArt{i}"),"title":format!("VkTrack{i}"),"url":"u"}));
            recs.push(json!({"id":format!("ym_{i}"),"source":"yandex","artist":format!("YmArt{i}"),"title":format!("YmTrack{i}"),"url":"u"}));
            recs.push(json!({"id":format!("sp_{i}"),"source":"spotify","artist":format!("SpArt{i}"),"title":format!("SpTrack{i}"),"url":"u"}));
            recs.push(json!({"id":format!("sc_{i}"),"source":"soundcloud","artist":format!("ScArt{i}"),"title":format!("ScTrack{i}"),"url":"u"}));
            pop.push(json!({"id":format!("ym_p_{i}"),"source":"yandex","artist":format!("PopYm{i}"),"title":format!("NewYm{i}"),"url":"u","date":1770000000u64}));
            pop.push(json!({"id":format!("sc_p_{i}"),"source":"soundcloud","artist":format!("PopSc{i}"),"title":format!("NewSc{i}"),"url":"u","date":1770000000u64}));
        }
        let m = build_rich(
            recs,
            vec![],
            pop,
            vec![],
            vec![],
            &h,
            &MixPrefs::default(),
            &["vk", "yandex", "spotify", "soundcloud"],
        );
        assert_eq!(m["hero"]["trackCount"], 100);
        assert_eq!(m["hero"]["badge"], "RUZTUNE МИКС • ВСЕ СЕРВИСЫ");
        let hero_first4: HashSet<&str> = m["hero"]["tracks"].as_array().unwrap()[..4]
            .iter()
            .filter_map(|t| t["source"].as_str())
            .collect();
        assert_eq!(hero_first4.len(), 4, "Top 4 hero tracks should interleave all 4 services");
        for sec in m["sections"].as_array().unwrap() {
            assert_eq!(sec["trackCount"], 75, "Section {} should have 75 tracks", sec["id"]);
        }
        assert_eq!(m["similar"].as_array().unwrap().len(), 18);
    }
}

#[cfg(test)]
mod provider {
    use super::*;
    use std::collections::HashMap;
    async fn upstream(
        Path(method): Path<String>,
        headers: HeaderMap,
        Query(q): Query<HashMap<String, String>>,
    ) -> Json<Value> {
        assert_eq!(q["access_token"], "fixture");
        assert_eq!(q["v"], "5.131");
        let track = json!({"owner_id":5,"id":22,"title":"Test","artist":"Artist","url":"https://music.example/x.mp3"});
        let data = match method.as_str() {
            "users.get" => {
                assert_eq!(q["fields"], "photo_100,screen_name");
                json!([{"id":5,"first_name":"Test"}])
            }
            "audio.getPlaylists" => {
                assert_eq!(q["count"], "100");
                json!({"items":[{"id":1,"owner_id":5,"access_key":"key"}]})
            }
            "audio.get" => {
                assert_eq!(q["count"], "1000");
                if q.contains_key("album_id") {
                    assert_eq!(q["access_key"], "key");
                    assert_eq!(q["album_id"], "1")
                }
                let offset = q["offset"].parse::<usize>().unwrap();
                let rows: Vec<_> = (offset..51)
                    .take(50)
                    .map(|i| {
                        let mut t = track.clone();
                        t["id"] = json!(22 + i);
                        t
                    })
                    .collect();
                json!({"count":51,"items":rows})
            }
            "audio.search" => {
                if headers[header::USER_AGENT] == UA && q.get("q").map(String::as_str) == Some("a + b") {
                    return Json(json!({"error":{"error_code":15}}));
                }
                if q.get("q").map(String::as_str) == Some("a + b") {
                    assert_eq!(headers[header::USER_AGENT], ALT);
                    assert_eq!(q["sort"], "2");
                    assert_eq!(q["auto_complete"], "1");
                    assert_eq!(q["count"], "60");
                }
                json!({"count":1,"items":[track]})
            }
            "audio.add" => {
                assert_eq!(q["audio_id"], "22");
                json!(23)
            }
            "audio.delete" => json!(1),
            "audio.getRecommendations" => {
                assert_eq!(q["shuffle"], "1");
                json!({"items":[track]})
            }
            "audio.getPopular" => {
                let fresh = json!({"owner_id":99,"id":500,"title":"Fresh Hit","artist":"New Star","url":"https://music.example/fresh.mp3"});
                json!({"items":[fresh]})
            }
            _ => panic!("Unexpected VK method: {method}"),
        };
        Json(json!({"response":data}))
    }
    #[tokio::test]
    async fn account_to_playback() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = format!("http://{}/", listener.local_addr().unwrap());
        let mock = tokio::spawn(async move {
            axum::serve(listener, Router::new().route("/{method}", get(upstream)))
                .await
                .unwrap()
        });
        let dir =
            tempfile::tempdir_in(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target")).unwrap();
        let server = serve(
            CoreConfig {
                data_dir: dir.path().into(),
                ..Default::default()
            },
            Arc::new(Headless),
            root,
        )
        .await
        .unwrap();
        let client = reqwest::Client::new();
        let post = |name: &str, mut args: Value| {
            args["token"] = json!("fixture");
            let req = client
                .post(format!("http://{}/api/vk/{name}", server.addr))
                .json(&args);
            async move {
                req.send()
                    .await
                    .unwrap()
                    .error_for_status()
                    .unwrap()
                    .json::<Value>()
                    .await
                    .unwrap()
            }
        };
        let v = post("connect", json!({})).await;
        assert_eq!(v["user"]["firstName"], "Test");
        assert_eq!(v["tracks"][1]["id"], "vk_5_23");
        assert_eq!(v["playlists"][0]["id"], "vkpl_5_1");
        let v = post(
            "playlist_tracks",
            json!({"playlistId":1,"ownerId":5,"accessKey":"key"}),
        )
        .await;
        assert_eq!(v["totalCount"], 51);
        assert_eq!(v["tracks"][50]["id"], "vk_5_72");
        let v = post("search", json!({"q":"a + b"})).await;
        assert_eq!(v["tracks"][0]["title"], "Test");
        // Verify /api/search/unified accepts "q", "query", AND BOTH together (regression test for 422!)
        for payload in [
            json!({ "q": "a + b", "sources": ["vk"] }),
            json!({ "query": "a + b", "sources": ["vk"] }),
            json!({ "q": "a + b", "query": "a + b", "sources": ["vk"] }),
        ] {
            let u = client
                .post(format!("http://{}/api/search/unified", server.addr))
                .json(&payload)
                .send()
                .await
                .unwrap()
                .error_for_status()
                .unwrap()
                .json::<Value>()
                .await
                .unwrap();
            assert_eq!(u["bySource"]["vk"], 1, "unified search failed for payload {payload}");
            assert_eq!(u["tracks"][0]["title"], "Test");
            assert!(u["errors"].as_object().unwrap().is_empty());
        }
        // Verify disconnected providers return explicit Russian reason in `errors`
        let u_err = client
            .post(format!("http://{}/api/search/unified", server.addr))
            .json(&json!({ "query": "a + b", "sources": ["yandex", "spotify"] }))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        assert!(u_err["errors"]["yandex"].as_str().unwrap_or("").contains("Яндекс"));
        assert!(u_err["errors"]["spotify"].as_str().unwrap_or("").contains("Spotify"));
        let args = json!({"audioId":22,"ownerId":5});
        assert_eq!(post("audio/add", args.clone()).await["newAudioId"], 23);
        assert_eq!(post("audio/delete", args).await["ok"], true);
        // In account_to_playback mock, 51 library tracks share identical title/artist ("Test"/"Artist")
        // so hero deduplicates by norm_key + keeps "Fresh Hit" (total 2 unique songs in this tiny fixture)
        assert!(
            post("mixes", json!({})).await["mixes"]["hero"]["trackCount"]
                .as_u64()
                .unwrap_or(0)
                >= 2
        );
        let disc = post("discover", json!({"kind":"genre","id":"rock","title":"Рок"})).await;
        let disc_tracks = disc["section"]["tracks"].as_array().unwrap();
        assert!(!disc_tracks.is_empty());
        assert!(disc_tracks.iter().all(|t| t["id"] != "vk_5_22"));
        let state = || {
            serde_json::from_slice::<Value>(&std::fs::read(dir.path().join("state.json")).unwrap())
                .unwrap()
        };
        assert_eq!(state()["vkToken"], "fixture");
        post("disconnect", json!({})).await;
        assert_eq!(state()["vkToken"], "");
        mock.abort();
    }
}
