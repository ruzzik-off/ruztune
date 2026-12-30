use super::*;
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use std::{io::Write, path::Path as FilePath};
use uuid::Uuid;

pub const MAX: usize = 150 * 1024 * 1024;
pub async fn save(dir: &FilePath, state: &Value) -> std::io::Result<()> {
    let dir = dir.to_owned();
    let bytes = serde_json::to_vec(state)?;
    tokio::task::spawn_blocking(move || {
        let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
        tmp.write_all(&bytes)?;
        tmp.persist(dir.join("state.json"))?;
        Ok(())
    })
    .await?
}

pub async fn load(dir: &FilePath) -> anyhow::Result<Value> {
    for sub in ["music", "downloads"] {
        fs::create_dir_all(dir.join(sub)).await?;
    }
    let mut state = json!({
        "settings": {
          "theme":"dark","accent":"#A3E635","dynamicAccent":false,"blur":28,"density":"normal",
          "overlayEnabled":false,"overlayPos":8,"overlaySize":"expanded","overlayOpacity":92,
          "clickThrough":false,"playlistsCollapsed":false,"volume":0.8,"shuffle":false,"repeat":"off","syncLikes":false,
          "hotkeys":{"playPause":"Space","nextTrack":"Shift+ArrowRight","prevTrack":"Shift+ArrowLeft","toggleHud":"KeyH+KeyJ"}
        },
        "customPlaylists":[],"likedIds":[],"likedTracksCache":{},"dislikes":{"tracks":[],"artists":[],"similar":[]},"localTracks":[],"providers":{},"vkToken":"","vkExchangeToken":"","vkUserId":0,"vkDeviceId":"","vkAuthKind":"","mixHistory":{"date":"","playedIds":[],"seedNonce":0}});
    match fs::read(dir.join("state.json")).await {
        Ok(bytes) => {
            let stored: serde_json::Map<String, Value> = serde_json::from_slice(&bytes)?;
            state.as_object_mut().unwrap().extend(stored);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    anyhow::ensure!(
        state["likedIds"].is_array()
            && state["customPlaylists"].is_array()
            && state["likedTracksCache"].is_object()
            && state["settings"].is_object(),
        "Invalid state.json"
    );
    ensure_dislikes_shape(&mut state);
    let tracks = state["localTracks"]
        .as_array_mut()
        .ok_or_else(|| anyhow::anyhow!("Invalid localTracks"))?;
    let mut entries = fs::read_dir(dir.join("music")).await?;
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.file_type().await?.is_file()
            && audio(&name)
            && !tracks.iter().any(|t| t["filename"] == name)
        {
            tracks.push(track(&name, &name, 0));
        }
    }
    save(dir, &state).await?;
    Ok(state)
}

pub fn safe(name: &str) -> bool {
    !name.starts_with('.') && !name.is_empty() && !name.contains(['/', '\\', ':', '\0'])
}

fn audio(name: &str) -> bool {
    safe(name)
        && matches!(
            name.rsplit('.')
                .next()
                .unwrap_or("")
                .to_lowercase()
                .as_str(),
            "mp3"
                | "m4a"
                | "aac"
                | "ogg"
                | "opus"
                | "flac"
                | "wav"
                | "webm"
                | "oga"
                | "mp4"
                | "aiff"
                | "wma"
        )
}

pub fn encode(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

fn track(name: &str, file: &str, duration: u64) -> Value {
    let stem = name.rsplit_once('.').map_or(name, |v| v.0);
    let (artist, title) = stem
        .split_once(" - ")
        .unwrap_or(("Неизвестный исполнитель", stem));
    json!({
        "id": format!("local_{}",Uuid::new_v4()),
        "source": "local",
        "filename": file,
        "title": title,
        "artist": artist,
        "album": "Папка RuzTune",
        "duration": duration,
        "url": format!("/music/{}",encode(file)),
        "rawUrl": null,
        "cover": null,
        "vkAudioId": null,
        "vkOwnerId": null
    })
}

pub async fn add(a: &App, name: &str, duration: u64, bytes: &[u8]) -> Api<Value> {
    if bytes.is_empty() || bytes.len() > MAX {
        return Err(bad("Недопустимый размер файла"));
    }
    if !audio(name) {
        return Err(bad("Недопустимое имя аудиофайла"));
    }
    let filename = format!("{}.{}", Uuid::new_v4(), name.rsplit('.').next().unwrap());
    let path = a.config.data_dir.join("music").join(&filename);
    fs::write(&path, bytes).await?;
    let t = track(name, &filename, duration);
    if let Err(e) = a
        .update(|s| {
            s["localTracks"]
                .as_array_mut()
                .unwrap()
                .insert(0, t.clone())
        })
        .await
    {
        let _ = fs::remove_file(path).await;
        return Err(e);
    }
    Ok(t)
}

pub async fn upload(State(a): State<Shared>, headers: HeaderMap, body: axum::body::Bytes) -> Api {
    let get = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    let name = percent_decode_str(get("x-file-name")).decode_utf8_lossy();
    let t = add(&a, &name, get("x-duration").parse().unwrap_or(0), &body).await?;
    Ok(Json(json!({"ok":true,"track":t})))
}

pub async fn music(
    State(a): State<Shared>,
    Path(name): Path<String>,
    req: Request,
) -> Api<Response> {
    if !audio(&name) {
        return Err(bad("Invalid filename"));
    }
    let path = a.config.data_dir.join("music").join(name);
    if !fs::symlink_metadata(&path).await.is_ok_and(|m| m.is_file()) {
        return Err(Error(StatusCode::NOT_FOUND, "Файл не найден".into()));
    }
    Ok(ServeFile::new(path)
        .oneshot(req)
        .await
        .unwrap()
        .into_response())
}

pub async fn settings(State(a): State<Shared>, Json(v): Json<Value>) -> Api {
    if !v["settings"].is_object() {
        return Err(bad("Expected settings"));
    }
    let response = a.update(|s| s["settings"] = v["settings"].clone()).await?;
    a.bridge.on_settings(&v["settings"]);
    if let Some(theme) = v["settings"]["theme"].as_str() {
        a.bridge.set_theme(theme);
    }
    Ok(response)
}

pub async fn playlists(State(a): State<Shared>, Json(v): Json<Value>) -> Api {
    if !v["customPlaylists"].is_array() {
        return Err(bad("Expected customPlaylists"));
    }
    a.update(|s| s["customPlaylists"] = v["customPlaylists"].clone())
        .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Favorite {
    track_id: String,
    liked: bool,
    track_meta: Option<Value>,
}

pub async fn favorite(State(a): State<Shared>, Json(f): Json<Favorite>) -> Api {
    a.update(|s| {
        let ids = s["likedIds"].as_array_mut().unwrap();
        ids.retain(|id| *id != f.track_id);
        if f.liked {
            ids.push(json!(f.track_id));
            if let Some(t) = f.track_meta {
                s["likedTracksCache"][f.track_id] = t
            }
        } else {
            s["likedTracksCache"]
                .as_object_mut()
                .unwrap()
                .remove(&f.track_id);
        }
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationUpdate {
    track_id: String,
    duration: f64,
}

pub async fn duration(State(a): State<Shared>, Json(d): Json<DurationUpdate>) -> Api {
    a.update(|s| {
        if let Some(t) = s["localTracks"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|v| v["id"] == d.track_id)
        {
            t["duration"] = json!(d.duration.max(0.).round() as u64);
        }
    })
    .await
}

pub async fn remove(State(a): State<Shared>, Path(id): Path<String>) -> Api {
    let mut filename = None;
    let _ = a
        .update(|s| {
            s["localTracks"].as_array_mut().unwrap().retain(|t| {
                if t["id"] == id {
                    filename = t["filename"].as_str().map(String::from);
                    false
                } else {
                    true
                }
            });
            s["likedIds"].as_array_mut().unwrap().retain(|v| *v != id);
            s["likedTracksCache"].as_object_mut().unwrap().remove(&id);
            for pl in s["customPlaylists"].as_array_mut().unwrap() {
                if let Some(ids) = pl["trackIds"].as_array_mut() {
                    ids.retain(|v| *v != id)
                }
            }
        })
        .await?;
    let deleted = filename.is_some();
    if let Some(file) = filename.filter(|f| audio(f)) {
        let path = a.config.data_dir.join("music").join(file);
        if let Err(e) = fs::remove_file(path).await {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e.into());
            }
        }
    }
    Ok(Json(json!({"ok":true,"deleted":deleted})))
}

pub fn ensure_dislikes_shape(state: &mut Value) {
    if !state["dislikes"].is_object() {
        state["dislikes"] = json!({"tracks":[],"artists":[],"similar":[]});
        return;
    }
    let obj = state["dislikes"].as_object_mut().unwrap();
    if !obj.get("tracks").is_some_and(Value::is_array) {
        obj.insert("tracks".into(), json!([]));
    }
    if !obj.get("artists").is_some_and(Value::is_array) {
        obj.insert("artists".into(), json!([]));
    }
    if !obj.get("similar").is_some_and(Value::is_array) {
        obj.insert("similar".into(), json!([]));
    }
}

fn norm_text(s: &str) -> String {
    crate::providers::normalize_text(s)
}

fn norm_track_key(track: &Value) -> String {
    let a = norm_text(track["artist"].as_str().unwrap_or(""));
    let t = norm_text(track["title"].as_str().unwrap_or(""));
    if a.is_empty() && t.is_empty() {
        String::new()
    } else {
        format!("{a}|{t}")
    }
}

fn extract_artist_keys(artist: &str) -> Vec<String> {
    let mut out = Vec::new();
    let full = norm_text(artist);
    if !full.is_empty() {
        out.push(full);
    }
    for part in crate::artist::split_artist_names(artist) {
        let n = norm_text(&part);
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

fn primary_artist_display(artist: &str) -> String {
    crate::artist::split_artist_names(artist)
        .into_iter()
        .next()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| artist.trim().to_owned())
}

fn is_generic_album(norm: &str) -> bool {
    norm.is_empty()
        || norm.len() < 3
        || matches!(
            norm,
            "single"
                | "сингл"
                | "soundcloud"
                | "youtube music"
                | "youtube"
                | "яндекс музыка"
                | "вк музыка"
                | "spotify"
                | "папка ruztune"
                | "неизвестный альбом"
                | "unknown album"
                | "ruztune"
                | "music"
        )
}

pub fn is_track_disliked(dislikes: &Value, track: &Value) -> bool {
    if !dislikes.is_object() {
        return false;
    }
    let tid = track["id"].as_str().unwrap_or("");
    let tkey = norm_track_key(track);
    let artist_keys = extract_artist_keys(track["artist"].as_str().unwrap_or(""));
    let album_norm = norm_text(track["album"].as_str().unwrap_or(""));
    let track_gid = track["genreId"]
        .as_u64()
        .or_else(|| track["genre_id"].as_u64())
        .unwrap_or(0);

    if let Some(arr) = dislikes["tracks"].as_array() {
        for item in arr {
            let iid = item["id"].as_str().unwrap_or("");
            let ikey = item["key"].as_str().unwrap_or("");
            if (!tid.is_empty() && iid == tid) || (!tkey.is_empty() && !ikey.is_empty() && ikey == tkey)
            {
                return true;
            }
        }
    }
    if let Some(arr) = dislikes["artists"].as_array() {
        for item in arr {
            let akey = item["key"].as_str().unwrap_or("");
            if !akey.is_empty() && artist_keys.iter().any(|k| k == akey) {
                return true;
            }
        }
    }
    if let Some(arr) = dislikes["similar"].as_array() {
        for item in arr {
            let iid = item["trackId"].as_str().unwrap_or("");
            let ikey = item["trackKey"].as_str().unwrap_or("");
            if (!tid.is_empty() && iid == tid) || (!tkey.is_empty() && !ikey.is_empty() && ikey == tkey)
            {
                return true;
            }
            let akey = item["artistKey"].as_str().unwrap_or("");
            if !akey.is_empty() && artist_keys.iter().any(|k| k == akey) {
                return true;
            }
            let alb_key = item["albumKey"].as_str().unwrap_or("");
            if !alb_key.is_empty() && !album_norm.is_empty() && alb_key == album_norm {
                return true;
            }
            if let Some(rel_tracks) = item["relatedTrackKeys"].as_array() {
                if !tkey.is_empty() && rel_tracks.iter().any(|v| v.as_str() == Some(tkey.as_str())) {
                    return true;
                }
            }
            if let Some(rel_artists) = item["relatedArtists"].as_array() {
                if !rel_artists.is_empty()
                    && rel_artists
                        .iter()
                        .filter_map(Value::as_str)
                        .any(|ra| artist_keys.iter().any(|k| k == ra))
                {
                    return true;
                }
            } else {
                let sgid = item["genreId"].as_u64().unwrap_or(0);
                if sgid > 0 && sgid != 18 && sgid != 22 && track_gid == sgid {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct DislikeAddReq {
    pub mode: String, // "track" | "artist" | "similar"
    pub track: Value,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct DislikeRemoveReq {
    pub mode: String, // "track" | "artist" | "similar"
    pub key: String,
}

pub async fn dislike_add(State(a): State<Shared>, Json(req): Json<DislikeAddReq>) -> Api {
    let mode = match req.mode.trim().to_lowercase().as_str() {
        "artist" => "artist",
        "similar" => "similar",
        _ => "track",
    };
    let track = &req.track;
    let tid = track["id"].as_str().unwrap_or("").trim().to_owned();
    let title = track["title"].as_str().unwrap_or("").trim().to_owned();
    let artist = track["artist"].as_str().unwrap_or("").trim().to_owned();
    let album = track["album"].as_str().unwrap_or("").trim().to_owned();
    let genre_id = track["genreId"]
        .as_u64()
        .or_else(|| track["genre_id"].as_u64())
        .unwrap_or(0);
    let tkey = norm_track_key(track);
    let primary_art = primary_artist_display(&artist);
    let primary_art_key = norm_text(&primary_art);
    let alb_norm = norm_text(&album);
    let album_key = if is_generic_album(&alb_norm) {
        String::new()
    } else {
        alb_norm
    };
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let entry_key = match mode {
        "artist" => {
            if primary_art_key.is_empty() {
                return Err(bad("Не удалось определить исполнителя"));
            }
            primary_art_key.clone()
        }
        "similar" => {
            if !tkey.is_empty() {
                tkey.clone()
            } else if !tid.is_empty() {
                tid.clone()
            } else {
                return Err(bad("Не удалось определить трек"));
            }
        }
        _ => {
            if !tkey.is_empty() {
                tkey.clone()
            } else if !tid.is_empty() {
                tid.clone()
            } else {
                return Err(bad("Не удалось определить трек"));
            }
        }
    };

    let mut updated_dislikes = Value::Null;
    let _ = a
        .update(|s| {
            ensure_dislikes_shape(s);
            let d = &mut s["dislikes"];
            match mode {
                "artist" => {
                    let arr = d["artists"].as_array_mut().unwrap();
                    arr.retain(|v| v["key"].as_str() != Some(entry_key.as_str()));
                    arr.insert(
                        0,
                        json!({
                            "key": entry_key,
                            "name": primary_art,
                            "addedAt": now_ts
                        }),
                    );
                    if arr.len() > 300 {
                        arr.truncate(300);
                    }
                }
                "similar" => {
                    let arr = d["similar"].as_array_mut().unwrap();
                    arr.retain(|v| v["key"].as_str() != Some(entry_key.as_str()));
                    let label = if !artist.is_empty() && !title.is_empty() {
                        format!("{artist} — {title}")
                    } else if !title.is_empty() {
                        title.clone()
                    } else {
                        primary_art.clone()
                    };
                    arr.insert(
                        0,
                        json!({
                            "key": entry_key,
                            "trackId": tid,
                            "trackKey": tkey,
                            "artistKey": primary_art_key,
                            "albumKey": album_key,
                            "genreId": genre_id,
                            "label": label,
                            "relatedArtists": [],
                            "relatedTrackKeys": [],
                            "addedAt": now_ts
                        }),
                    );
                    if arr.len() > 200 {
                        arr.truncate(200);
                    }
                }
                _ => {
                    let arr = d["tracks"].as_array_mut().unwrap();
                    arr.retain(|v| {
                        v["key"].as_str() != Some(entry_key.as_str())
                            && (tid.is_empty() || v["id"].as_str() != Some(tid.as_str()))
                    });
                    arr.insert(
                        0,
                        json!({
                            "id": tid,
                            "key": entry_key,
                            "title": title,
                            "artist": artist,
                            "addedAt": now_ts
                        }),
                    );
                    if arr.len() > 1000 {
                        arr.truncate(1000);
                    }
                }
            }
            updated_dislikes = d.clone();
        })
        .await?;

    // For "similar" mode, enrich related artists & tracks asynchronously from connected services
    if mode == "similar" {
        let app_bg = a.clone();
        let track_bg = track.clone();
        let key_bg = entry_key.clone();
        let query_bg = format!("{} {}", artist, title).trim().to_owned();
        tokio::spawn(async move {
            let mut seeds: Vec<Value> = Vec::new();
            let (vk_sim, ym_sim, sc_sim) = tokio::join!(
                crate::vk::similar_tracks_for_dislike(&app_bg, &track_bg),
                async {
                    if crate::providers::yandex::is_connected(&app_bg).await && !query_bg.is_empty() {
                        crate::providers::yandex::discover_internal(&app_bg, "similar", "sim", &query_bg, 0).await
                    } else {
                        vec![]
                    }
                },
                async {
                    if !query_bg.is_empty() {
                        crate::providers::soundcloud::discover_internal(&app_bg, "similar", "sim", &query_bg, 0).await
                    } else {
                        vec![]
                    }
                }
            );
            seeds.extend(vk_sim);
            seeds.extend(ym_sim);
            seeds.extend(sc_sim);
            if seeds.is_empty() {
                return;
            }
            let mut rel_artists: Vec<String> = Vec::new();
            let mut rel_track_keys: Vec<String> = Vec::new();
            for st in seeds.iter().take(40) {
                let rk = norm_track_key(st);
                if !rk.is_empty() && !rel_track_keys.contains(&rk) {
                    rel_track_keys.push(rk);
                }
                if rel_artists.len() < 12 {
                    let pa = primary_artist_display(st["artist"].as_str().unwrap_or(""));
                    let pak = norm_text(&pa);
                    if !pak.is_empty() && pak != primary_art_key && !rel_artists.contains(&pak) {
                        rel_artists.push(pak);
                    }
                }
            }
            if rel_artists.is_empty() && rel_track_keys.is_empty() {
                return;
            }
            let _ = app_bg
                .update(|s| {
                    ensure_dislikes_shape(s);
                    if let Some(arr) = s["dislikes"]["similar"].as_array_mut() {
                        if let Some(item) = arr
                            .iter_mut()
                            .find(|v| v["key"].as_str() == Some(key_bg.as_str()))
                        {
                            item["relatedArtists"] = json!(rel_artists);
                            item["relatedTrackKeys"] = json!(rel_track_keys);
                        }
                    }
                })
                .await;
        });
    }

    Ok(Json(json!({
        "ok": true,
        "mode": mode,
        "key": entry_key,
        "dislikes": updated_dislikes
    })))
}

pub async fn dislike_remove(State(a): State<Shared>, Json(req): Json<DislikeRemoveReq>) -> Api {
    let mode = req.mode.trim().to_lowercase();
    let key = req.key.trim().to_owned();
    let mut updated_dislikes = Value::Null;
    let _ = a
        .update(|s| {
            ensure_dislikes_shape(s);
            let d = &mut s["dislikes"];
            match mode.as_str() {
                "artist" => {
                    d["artists"]
                        .as_array_mut()
                        .unwrap()
                        .retain(|v| v["key"].as_str() != Some(key.as_str()));
                }
                "similar" => {
                    d["similar"]
                        .as_array_mut()
                        .unwrap()
                        .retain(|v| v["key"].as_str() != Some(key.as_str()));
                }
                _ => {
                    d["tracks"].as_array_mut().unwrap().retain(|v| {
                        v["key"].as_str() != Some(key.as_str())
                            && v["id"].as_str() != Some(key.as_str())
                    });
                }
            }
            updated_dislikes = d.clone();
        })
        .await?;
    Ok(Json(json!({
        "ok": true,
        "dislikes": updated_dislikes
    })))
}

#[cfg(test)]
mod dislike_tests {
    use super::*;

    #[test]
    fn filters_track_artist_and_similar_dislikes() {
        let dislikes = json!({
            "tracks": [{ "id": "vk_1_2", "key": "якорь|ко мне домой" }],
            "artists": [{ "key": "bad artist" }],
            "similar": [{
                "key": "seed|song",
                "trackId": "ym_99",
                "trackKey": "seed|song",
                "artistKey": "seed",
                "albumKey": "dark nights",
                "relatedArtists": ["clone artist"],
                "relatedTrackKeys": ["other|close vibe"]
            }]
        });
        // Exact id or normalized cross-platform artist|title
        assert!(is_track_disliked(&dislikes, &json!({"id": "vk_1_2", "artist": "X", "title": "Y"})));
        assert!(is_track_disliked(&dislikes, &json!({"id": "yt_abc", "artist": "ЯКОРЪ", "title": "КО МНЕ ДОМОЙ"})));
        // Blocked artist (including collabs)
        assert!(is_track_disliked(&dislikes, &json!({"id": "yt_2", "artist": "Bad Artist, Guest", "title": "New"})));
        // Blocked similar (album, related artist, related track key)
        assert!(is_track_disliked(&dislikes, &json!({"id": "yt_3", "artist": "Someone", "title": "Other", "album": "Dark Nights"})));
        assert!(is_track_disliked(&dislikes, &json!({"id": "yt_4", "artist": "Clone Artist", "title": "Song"})));
        assert!(is_track_disliked(&dislikes, &json!({"id": "yt_5", "artist": "Other", "title": "Close Vibe"})));
        // Unrelated track remains allowed
        assert!(!is_track_disliked(&dislikes, &json!({"id": "yt_6", "artist": "Good Artist", "title": "Great Song", "album": "Fresh"})));
    }
}
