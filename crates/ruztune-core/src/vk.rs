use super::*;
use std::collections::HashSet;
pub const UA: &str = "KateMobileAndroid/56 lite-460 (Android 4.4.2; SDK 19; x86; unknown Android SDK built for x86; en)";
const ALT: &str = "VKAndroidApp/7.26-12345 (Android 12; SDK 31; arm64-v8a; Pixel 6; ru)";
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
    let mut agent = UA;
    let mut retries = 0;
    loop {
        let res = a
            .client
            .get(format!("{}{method}", a.vk_base))
            .header(header::USER_AGENT, agent)
            .query(&args)
            .query(&[("access_token", key), ("v", "5.131")])
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;
        if let Some(response) = res.get("response") {
            return Ok(response.clone());
        }
        let e = &res["error"];
        if agent == UA && matches!(e["error_code"].as_i64(), Some(15 | 25)) {
            agent = ALT;
            continue;
        }
        if method == "audio.get" && e["error_code"] == 6 && retries < 3 {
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
    loop {
        params["count"] = json!(1000);
        params["offset"] = json!(out.len());
        let page = call(a, key, "audio.get", params.clone()).await?;
        let count = page["count"].as_u64().unwrap_or(items(&page).len() as u64);
        out.extend(tracks(&page));
        if items(&page).len() < 50 || out.len() as u64 >= count {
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
        return Err(bad("Укажите access_token ВКонтакте"));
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
    let _ = a.update(|s| s["vkToken"] = json!(key)).await?;
    let (tracks, count, warning) = match library(&a, key, json!({})).await {
        Ok((t, n)) => (t, n, None),
        Err(e) => (vec![], 0, Some(e.1)),
    };
    let lists = call(
        &a,
        key,
        "audio.getPlaylists",
        json!({"owner_id":u["id"],"count":100,"offset":0}),
    )
    .await
    .unwrap_or_default();
    Ok(Json(json!({
        "user": user,
        "tracks": tracks,
        "totalCount": count,
        "audio_warning": warning,
        "playlists": items(&lists).iter().map(list).collect::<Vec<_>>()
    })))
}

pub async fn disconnect(State(a): State<Shared>) -> Api {
    a.update(|s| {
        s["vkToken"] = json!("");
        s["mixHistory"] = json!({})
    })
    .await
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

fn matches_language(t: &Value, lang: &str) -> bool {
    if lang.is_empty() {
        return true;
    }
    let artist = t["artist"].as_str().unwrap_or("");
    let title = t["title"].as_str().unwrap_or("");
    let combined = format!("{artist} {title}").to_lowercase();
    match lang {
        "ru" => has_cyrillic(artist) || has_cyrillic(title),
        "foreign" => !has_cyrillic(artist) && !has_cyrillic(title),
        "instrumental" => {
            [
                "instrumental",
                "beat",
                "lofi",
                "lo-fi",
                "ambient",
                "piano",
                "ost",
                "soundtrack",
                "synthwave",
                "phonk",
                "chill",
                "минус",
                "инструментал",
            ]
            .iter()
            .any(|kw| combined.contains(kw))
        }
        _ => true,
    }
}

fn mood_query(mood: &str) -> Option<&'static str> {
    match mood {
        "happy" => Some("позитивная музыка хиты драйв"),
        "sad" => Some("грустная лирика меланхолия"),
        "active" => Some("энергичная тренировка фонк драйв"),
        "calm" => Some("спокойная чилл lo-fi ambient"),
        _ => None,
    }
}

pub async fn discover(State(a): State<Shared>, Json(r): Json<DiscoverReq>) -> Api {
    let key = token(&r.token);
    let mut pool = vec![];
    if !key.is_empty() {
        if let Some(gid) = r.genre_id {
            if let Ok(v) = call(
                &a,
                key,
                "audio.getPopular",
                json!({"genre_id": gid, "count": 60, "only_eng": 0}),
            )
            .await
            {
                pool.extend(tracks(&v));
            }
        }
        if !r.query.trim().is_empty() {
            if let Ok(v) = call(
                &a,
                key,
                "audio.search",
                json!({"q": r.query.trim(), "count": 50, "auto_complete": 1, "sort": 2}),
            )
            .await
            {
                pool.extend(tracks(&v));
            }
        }
        if pool.len() < 15 {
            if let Ok(v) = call(
                &a,
                key,
                "audio.getRecommendations",
                json!({"count": 50, "shuffle": 1}),
            )
            .await
            {
                pool.extend(tracks(&v));
            }
        }
    } else {
        let s = a.state.lock().await;
        pool.extend(s["localTracks"].as_array().unwrap().iter().cloned());
    }

    let mut seen = HashSet::new();
    let mut seen_keys = HashSet::new();
    pool.retain(|t| {
        let k = norm_key(t);
        t["url"].as_str().is_some_and(|u| !u.is_empty())
            && seen.insert(t["id"].clone())
            && (k.is_empty() || seen_keys.insert(k))
    });
    pool.truncate(40);
    let covers: Vec<_> = pool
        .iter()
        .filter_map(|t| t["cover"].as_str())
        .take(4)
        .collect();
    let badge = if r.kind == "genre" {
        "ЖАНР • VK"
    } else {
        "НАСТРОЕНИЕ • VK"
    };
    Ok(Json(json!({
        "section": {
            "id": format!("discover_{}", r.id),
            "title": if r.title.is_empty() { "Подборка".to_string() } else { r.title },
            "subtitle": format!("{} треков", pool.len()),
            "badge": badge,
            "covers": covers,
            "trackCount": pool.len(),
            "tracks": pool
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

    if !key.is_empty() {
        if let Ok(v) = call(
            &a,
            key,
            "audio.getRecommendations",
            json!({"count": 150, "shuffle": 1}),
        )
        .await
        {
            recs.extend(tracks(&v));
        }
        if let Ok((t, _)) = library(&a, key, json!({})).await {
            user_lib.extend(t);
        }
        // Truly independent new/popular releases unrelated to user's library
        let only_eng = if r.prefs.language == "foreign" { 1 } else { 0 };
        if let Ok(v) = call(
            &a,
            key,
            "audio.getPopular",
            json!({"count": 100, "only_eng": only_eng}),
        )
        .await
        {
            popular.extend(tracks(&v));
        }
        if popular.len() < 20 {
            let fallback_q = if r.prefs.language == "foreign" {
                "new hits 2026"
            } else {
                "новинки 2026"
            };
            if let Ok(v) = call(
                &a,
                key,
                "audio.search",
                json!({"q": fallback_q, "count": 60, "auto_complete": 1, "sort": 2}),
            )
            .await
            {
                popular.extend(tracks(&v));
            }
        }
        // Similar to user's recent tracks
        if let Some(seed) = user_lib.first() {
            if let (Some(oid), Some(aid)) = (seed["vkOwnerId"].as_i64(), seed["vkAudioId"].as_i64())
            {
                if let Ok(v) = call(
                    &a,
                    key,
                    "audio.getRecommendations",
                    json!({"target_audio": format!("{oid}_{aid}"), "count": 40, "shuffle": 1}),
                )
                .await
                {
                    similar.extend(tracks(&v));
                }
            }
        }
        // Optional mood / instrumental boost when user tuned the mix
        if let Some(mq) = mood_query(&r.prefs.mood) {
            if let Ok(v) = call(
                &a,
                key,
                "audio.search",
                json!({"q": mq, "count": 50, "auto_complete": 1, "sort": 2}),
            )
            .await
            {
                mood_pool.extend(tracks(&v));
            }
        }
        if r.prefs.language == "instrumental" {
            if let Ok(v) = call(
                &a,
                key,
                "audio.search",
                json!({"q": "instrumental lo-fi ambient beat", "count": 50, "auto_complete": 1, "sort": 2}),
            )
            .await
            {
                mood_pool.extend(tracks(&v));
            }
        }
    }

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

    // 1. Fresh personalized recs NOT already in user's library
    let recs_fresh: Vec<Value> = recs_clean
        .iter()
        .filter(|t| !is_in_lib(t))
        .cloned()
        .collect();

    // 2. Truly independent NEW releases (exclude user's library AND user's existing artists first!)
    let mut new_unrelated: Vec<Value> = pop_clean
        .iter()
        .filter(|t| !is_in_lib(t) && !lib_artists.contains(&norm_artist(t)))
        .cloned()
        .collect();
    if new_unrelated.len() < 15 {
        for t in &pop_clean {
            if !is_in_lib(t) && !new_unrelated.iter().any(|x| x["id"] == t["id"]) {
                new_unrelated.push(t.clone());
            }
        }
    }
    if new_unrelated.is_empty() {
        new_unrelated = recs_fresh.clone();
    }

    // 3. Build Hero Mix ("Специально для вас") respecting MixPrefs!
    // Default: ~75% new personalized music + ~25% tracks from user's own music!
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

    let f_mood = filter_lang(&mood_clean);
    let f_recs = filter_lang(&recs_fresh);
    let f_new = filter_lang(&new_unrelated);
    let f_lib = filter_lang(&lib_clean);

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
                push_unique(&mut hero_tracks, &mut hero_seen, &f_mood, 18);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &f_recs, 27);
            push_unique(&mut hero_tracks, &mut hero_seen, &f_new, 18);
        }
        "new" => {
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &f_mood, 12);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &f_new, 33);
            push_unique(&mut hero_tracks, &mut hero_seen, &f_recs, 12);
        }
        _ => {
            // Standard smart balance: mostly fresh tailored tracks + some of user's own music
            if !f_mood.is_empty() {
                push_unique(&mut hero_tracks, &mut hero_seen, &f_mood, 16);
            }
            push_unique(&mut hero_tracks, &mut hero_seen, &f_recs, 32);
            push_unique(&mut hero_tracks, &mut hero_seen, &f_lib, 12);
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
            "По вашему вкусу".to_string()
        } else {
            format!("Вы слушали: {}", names.join(", "))
        }
    };

    // Build personalized "Плейлист дня 1 / 2 / 3" slices from distinct mixes of recs + lib
    let mut combined_taste = vec![];
    let mut taste_seen = HashSet::new();
    for t in recs_fresh.iter().chain(lib_clean.iter()) {
        if taste_seen.insert(t["id"].clone()) {
            combined_taste.push(t.clone());
        }
    }
    sort_seeded(&mut combined_taste, "day_clusters");
    let day_slice = |offset: usize| -> Vec<Value> {
        if combined_taste.is_empty() {
            return vec![];
        }
        let len = combined_taste.len();
        (0..len.min(30))
            .map(|i| combined_taste[(offset + i * 3) % len].clone())
            .collect()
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
            "Свежие треки вне вашей медиатеки",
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
