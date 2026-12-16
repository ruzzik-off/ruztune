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
        "customPlaylists":[],"likedIds":[],"likedTracksCache":{},"localTracks":[],"providers":{},"vkToken":"","vkExchangeToken":"","vkUserId":0,"vkDeviceId":"","vkAuthKind":"","mixHistory":{"date":"","playedIds":[],"seedNonce":0}});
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
