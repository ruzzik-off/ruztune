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

pub async fn discover(State(a): State<Shared>, Json(r): Json<DiscoverReq>) -> Api {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::sync::atomic::Ordering;

    let key = token(&r.token);
    let (primary_gids, allowed_gids) = discover_genre_spec(&r.id, r.genre_id);
    let forbidden_gids = discover_forbidden_genres(&r.id);
    let click_seq = DISCOVER_COUNTER.fetch_add(1, Ordering::Relaxed);

    let mut tier1_fresh: Vec<Value> = vec![];
    let mut tier2_fresh: Vec<Value> = vec![];
    let mut tier3_played_fresh: Vec<Value> = vec![];
    let mut tier4_recs_any: Vec<Value> = vec![];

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

    if !key.is_empty() {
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

        // Batch 1 (parallel): personalized recs, cached user library (for exclusion!),
        // 3 curated artist track IDs (strictly for ML seeding!), and bonus popular chart
        let (recs, user_lib, seed_a, seed_b, seed_c, pop1) = tokio::join!(
            cached_recs(&a, key, false),
            cached_library(&a, key),
            fetch_artist_seed(&a, key, art_a, track_pick),
            fetch_artist_seed(&a, key, art_b, track_pick + 1),
            fetch_artist_seed(&a, key, art_c, track_pick + 2),
            fetch_popular(&a, key, g1, first_eng, 80),
        );

        let lib_ids: HashSet<Value> = user_lib.iter().map(|t| t["id"].clone()).collect();
        let lib_keys: HashSet<String> = user_lib
            .iter()
            .map(norm_key)
            .filter(|k| !k.is_empty())
            .collect();
        let is_in_lib = |t: &Value| {
            let k = norm_key(t);
            lib_ids.contains(&t["id"]) || (!k.is_empty() && lib_keys.contains(&k))
        };
        let is_allowed = |t: &Value| {
            let gid = track_genre_id(t);
            gid > 0 && allowed_gids.contains(&gid)
        };
        let is_primary = |t: &Value| {
            let gid = track_genre_id(t);
            gid > 0 && primary_gids.contains(&gid)
        };
        let is_forbidden = |t: &Value| {
            let gid = track_genre_id(t);
            gid > 0 && forbidden_gids.contains(&gid)
        };

        // Pick 3 seeds for VK's neural `audio.getRecommendations(target_audio=...)` graph:
        // 2 curated genre/mood seeds + 1 personalized seed matching this genre (or 3rd curated seed)
        let pers_seed = recs
            .iter()
            .filter(|t| is_primary(t) && !is_in_lib(t))
            .nth(rot % 3)
            .or_else(|| user_lib.iter().filter(|t| is_primary(t)).nth(rot % 4))
            .cloned();
        let s1 = seed_a;
        let s2 = seed_b;
        let s3 = pers_seed.or(seed_c);

        // Batch 2 (parallel): expand all 3 seeds through VK's genuine ML recommendation engine!
        let (ml1, ml2, ml3) = tokio::join!(
            async {
                if let Some(ref s) = s1 {
                    fetch_target_recs(&a, key, s, 80).await
                } else {
                    vec![]
                }
            },
            async {
                if let Some(ref s) = s2 {
                    fetch_target_recs(&a, key, s, 80).await
                } else {
                    vec![]
                }
            },
            async {
                if let Some(ref s) = s3 {
                    fetch_target_recs(&a, key, s, 80).await
                } else {
                    vec![]
                }
            },
        );

        // STRICT FRESHNESS RULE: NEVER include tracks already in user's "Моя музыка"!
        // 1. Personalized VK ML recommendations matching this exact genre
        for t in recs {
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

        // 2. Multi-seed VK ML recommendation waves (exact genre/mood sound!)
        for t in ml1.into_iter().chain(ml2.into_iter()).chain(ml3.into_iter()) {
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

        // 3. Bonus VK popular chart for this genre (when token supports it)
        for t in pop1 {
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
    } else {
        let s = a.state.lock().await;
        tier1_fresh.extend(s["localTracks"].as_array().unwrap().iter().cloned());
    }

    let tier1_fresh = diversify_artists(tier1_fresh, 2);
    let tier2_fresh = diversify_artists(tier2_fresh, 2);
    let tier3_played_fresh = diversify_artists(tier3_played_fresh, 2);

    let mut seen = HashSet::new();
    let mut seen_keys = HashSet::new();
    let mut final_tracks = vec![];
    for t in tier1_fresh
        .into_iter()
        .chain(tier2_fresh.into_iter())
        .chain(tier3_played_fresh.into_iter())
        .chain(tier4_recs_any.into_iter())
    {
        if final_tracks.len() >= 45 {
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
    let badge = if r.kind == "genre" {
        "ЖАНР • РЕКОМЕНДАЦИИ VK"
    } else {
        "НАСТРОЕНИЕ • РЕКОМЕНДАЦИИ VK"
    };
    let subtitle = format!("{} новых треков из рекомендаций VK", final_tracks.len());
    Ok(Json(json!({
        "section": {
            "id": format!("discover_{}", r.id),
            "title": if r.title.is_empty() { "Подборка".to_string() } else { r.title },
            "subtitle": subtitle,
            "badge": badge,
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

    if !key.is_empty() {
        let (mood_prim, _) = mood_genre_ids(&r.prefs.mood);
        let mood_g1 = mood_prim.first().copied();
        let mood_artists = mood_seed_artists(&r.prefs.mood);
        let mood_art = if mood_artists.is_empty() {
            None
        } else {
            Some(mood_artists[nonce % mood_artists.len()])
        };
        let want_inst = r.prefs.language == "instrumental";

        // Batch 1 (parallel): 2-page personalized recs, cached user library, charts, and mood seed
        let (r_recs, r_lib, r_pop_ru, r_pop_en, r_mood_pop, r_mood_seed, r_inst_seed) = tokio::join!(
            cached_recs(&a, key, r.force_refresh),
            cached_library(&a, key),
            fetch_popular(&a, key, None, 0, 150),
            fetch_popular(&a, key, None, 1, 80),
            async {
                if let Some(g) = mood_g1 {
                    fetch_popular(&a, key, Some(g), 0, 70).await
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

        recs = r_recs;
        user_lib = r_lib;
        if r.prefs.language == "foreign" {
            popular.extend(r_pop_en);
            popular.extend(r_pop_ru);
        } else {
            popular.extend(r_pop_ru);
            popular.extend(r_pop_en);
        }
        mood_pool.extend(r_mood_pop);

        // Batch 2 (parallel): expand 3 rotated user seeds for fresh ML recs + mood/instrumental ML waves!
        let lib_len = user_lib.len();
        let pick_lib = |offset: usize| -> Option<Value> {
            if lib_len == 0 {
                None
            } else {
                Some(user_lib[(nonce * 3 + offset) % lib_len].clone())
            }
        };
        let seed1 = pick_lib(0);
        let seed2 = if lib_len > 3 { pick_lib(3) } else { None };
        let seed3 = if lib_len > 7 { pick_lib(7) } else { None };

        let (sim1, sim2, sim3, mood_ml, inst_ml) = tokio::join!(
            async {
                if let Some(ref s) = seed1 {
                    fetch_target_recs(&a, key, s, 45).await
                } else {
                    vec![]
                }
            },
            async {
                if let Some(ref s) = seed2 {
                    fetch_target_recs(&a, key, s, 45).await
                } else {
                    vec![]
                }
            },
            async {
                if let Some(ref s) = seed3 {
                    fetch_target_recs(&a, key, s, 45).await
                } else {
                    vec![]
                }
            },
            async {
                if let Some(ref s) = r_mood_seed {
                    fetch_target_recs(&a, key, s, 60).await
                } else {
                    vec![]
                }
            },
            async {
                if let Some(ref s) = r_inst_seed {
                    fetch_target_recs(&a, key, s, 60).await
                } else {
                    vec![]
                }
            },
        );
        similar.extend(sim1);
        similar.extend(sim2);
        similar.extend(sim3);
        mood_pool.extend(mood_ml);
        mood_pool.extend(inst_ml);
    }

    let s = a.state.lock().await;
    user_lib.extend(s["localTracks"].as_array().unwrap().iter().cloned());
    user_lib.extend(s["likedTracksCache"].as_object().unwrap().values().cloned());
    drop(s);

    Ok(Json(json!({
        "mixes": build_rich(recs, user_lib, popular, similar, mood_pool, &hist, &r.prefs)
    })))
}

fn build_rich(
    recs: Vec<Value>,
    user_lib: Vec<Value>,
    popular: Vec<Value>,
    similar_raw: Vec<Value>,
    mood_pool: Vec<Value>,
    h: &Value,
    prefs: &MixPrefs,
) -> Value {
    use std::hash::{DefaultHasher, Hash, Hasher};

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

    // 1. Fresh personalized recs + target-seeded ML waves NOT already in user's library
    let mut fresh_pool: Vec<Value> = Vec::new();
    let mut fresh_seen_ids = HashSet::new();
    for t in recs_clean.iter().chain(sim_clean.iter()) {
        if !is_in_lib(t) && fresh_seen_ids.insert(t["id"].clone()) {
            fresh_pool.push(t.clone());
        }
    }
    let recs_fresh: Vec<Value> = diversify_artists(fresh_pool, 2);

    // 2. Truly independent NEW & CURRENTLY POPULAR releases:
    //    Prefers VK popular charts + recent fresh VK recs outside user's library & existing artists!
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
        new_unrelated.retain(|t| seen_new.insert(t["id"].clone()));
    }
    sort_newest(&mut new_unrelated, "new_rel_indep");

    if new_unrelated.len() < 30 {
        let mut extra: Vec<Value> = pop_clean
            .iter()
            .chain(recs_fresh.iter())
            .filter(|t| !is_in_lib(t) && !new_unrelated.iter().any(|x| x["id"] == t["id"]))
            .cloned()
            .collect();
        let mut seen_extra = HashSet::new();
        extra.retain(|t| seen_extra.insert(t["id"].clone()));
        sort_newest(&mut extra, "new_rel_pop");
        new_unrelated.extend(extra);
    }
    let new_unrelated = diversify_artists(new_unrelated, 2);

    // 3. Build Hero Mix ("Специально для вас") respecting MixPrefs!
    // Default: ~75% new personalized music + ~25% tracks from user's own music!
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
        if filtered.len() >= 6 {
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
        if filtered.len() >= 8 {
            filtered
        } else {
            src.to_vec()
        }
    };

    let mut hero_tracks: Vec<Value> = vec![];
    let mut hero_seen: HashSet<Value> = HashSet::new();
    fn push_unique(
        dest: &mut Vec<Value>,
        seen: &mut HashSet<Value>,
        src: &[Value],
        limit: usize,
    ) {
        let mut added = 0;
        for t in src {
            if added >= limit {
                break;
            }
            if seen.insert(t["id"].clone()) {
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
                push_unique(&mut hero_tracks, &mut hero_seen, &f_mood, 10);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &f_lib, 34);
            push_unique(&mut hero_tracks, &mut hero_seen, &f_recs, 11);
        }
        "unfamiliar" => {
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &f_mood, 20);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &f_recs, 30);
            push_unique(&mut hero_tracks, &mut hero_seen, &f_new, 15);
        }
        "new" => {
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &f_mood, 12);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &f_new, 33);
            push_unique(&mut hero_tracks, &mut hero_seen, &f_recs, 12);
        }
        _ => {
            // Standard smart balance: ~85% brand-new tailored VK recommendations + ~15% user's own favorites
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &f_mood, 18);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &f_recs, 38);
            push_unique(&mut hero_tracks, &mut hero_seen, &f_lib, 7);
            if hero_tracks.len() < 45 {
                let rem = 45 - hero_tracks.len();
                push_unique(&mut hero_tracks, &mut hero_seen, &f_new, rem);
            }
            if hero_tracks.len() < 45 {
                let rem = 45 - hero_tracks.len();
                push_unique(&mut hero_tracks, &mut hero_seen, &f_lib, rem);
            }
        }
    }
    sort_seeded(&mut hero_tracks, "hero_order");
    hero_tracks.truncate(45);

    let make_section = |id: &str,
                        title: &str,
                        subtitle: &str,
                        badge: &str,
                        gradient: &str,
                        mut tracks_list: Vec<Value>| {
        tracks_list.truncate(if id == "mix_daily" { 45 } else { 30 });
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

    // Build personalized "Плейлист дня 1 / 2 / 3" slices: ~85% brand-new VK recs + ~15% favorites
    let mut fresh_day_pool = recs_fresh.clone();
    sort_seeded(&mut fresh_day_pool, "day_fresh_clusters");
    let day_slice = |offset: usize| -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let mut d_seen: HashSet<Value> = HashSet::new();
        // Up to 25 fresh VK recommendations per daily playlist (non-overlapping stride-3 slices)
        if !fresh_day_pool.is_empty() {
            let flen = fresh_day_pool.len();
            let take_fresh = (flen / 3).max(1).min(25);
            for i in 0..take_fresh {
                let idx = (offset + i * 3) % flen;
                let t = &fresh_day_pool[idx];
                if d_seen.insert(t["id"].clone()) {
                    out.push(t.clone());
                }
            }
            // If fresh pool is smaller than 75, fill up to 25 from remaining fresh tracks
            if out.len() < 25 {
                for i in 0..flen {
                    if out.len() >= 25 {
                        break;
                    }
                    let idx = (offset * 7 + i) % flen;
                    let t = &fresh_day_pool[idx];
                    if d_seen.insert(t["id"].clone()) {
                        out.push(t.clone());
                    }
                }
            }
        }
        // Add up to 5 familiar favorites (or fill remaining if offline/no recs)
        if !lib_clean.is_empty() {
            let llen = lib_clean.len();
            let target_total = 30;
            for i in 0..llen {
                if out.len() >= target_total {
                    break;
                }
                let idx = (offset + i * 3) % llen;
                let t = &lib_clean[idx];
                if d_seen.insert(t["id"].clone()) {
                    out.push(t.clone());
                }
            }
        }
        sort_seeded(&mut out, match offset {
            0 => "day_ord_1",
            1 => "day_ord_2",
            _ => "day_ord_3",
        });
        out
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

    let hero = make_section(
        "mix_daily",
        "Специально для вас",
        &hero_sub,
        &format!("VK МИКС • {}", h["date"].as_str().unwrap_or("")),
        "linear-gradient(125deg, #101614 0%, #1d3314 55%, #84cc16 100%)",
        hero_tracks,
    );

    let discover_tracks = if !recs_fresh.is_empty() {
        recs_fresh.clone()
    } else {
        new_unrelated.clone()
    };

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

    // Similar to recently played (prefer tracks not already in user's library)
    let mut similar_tracks: Vec<Value> = sim_clean
        .iter()
        .filter(|t| !is_in_lib(t))
        .cloned()
        .collect();
    if similar_tracks.len() < 9 {
        for t in recs_fresh.iter().chain(sim_clean.iter()) {
            if !similar_tracks.iter().any(|x| x["id"] == t["id"]) {
                similar_tracks.push(t.clone());
                if similar_tracks.len() >= 12 {
                    break;
                }
            }
        }
    }
    similar_tracks.truncate(12);

    json!({
        "date": h["date"],
        "prefs": prefs,
        "hero": hero,
        "sections": sections,
        "similar": similar_tracks
    })
}

#[cfg(test)]
fn build(pool: Vec<Value>, h: &Value) -> Value {
    build_rich(vec![], pool, vec![], vec![], vec![], h, &MixPrefs::default())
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
        let m = build_rich(vec![], vec![], vec![old, recent], vec![], vec![], &h, &MixPrefs::default());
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
        let recs: Vec<Value> = (0..90)
            .map(|i| json!({"id":format!("rec_{i}"),"artist":format!("NewArt{i}"),"title":format!("New{i}"),"url":"u"}))
            .collect();
        let m = build_rich(recs, lib, vec![], vec![], vec![], &h, &MixPrefs::default());
        let day1_tracks = m["sections"][2]["tracks"].as_array().unwrap();
        let fresh_count = day1_tracks
            .iter()
            .filter(|t| t["id"].as_str().unwrap_or("").starts_with("rec_"))
            .count();
        assert!(fresh_count >= 24, "Expected mostly new tracks in day1, got {fresh_count}");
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
        let args = json!({"audioId":22,"ownerId":5});
        assert_eq!(post("audio/add", args.clone()).await["newAudioId"], 23);
        assert_eq!(post("audio/delete", args).await["ok"], true);
        assert_eq!(
            post("mixes", json!({})).await["mixes"]["hero"]["trackCount"],
            45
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
