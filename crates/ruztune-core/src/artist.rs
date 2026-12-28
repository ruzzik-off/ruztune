//! Multi-platform artist pages, avatars, and release tracklists.
use super::*;
use std::collections::{HashMap, HashSet};

static ARTIST_PAGE_CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, (Instant, Value)>>> =
    std::sync::OnceLock::new();
static ARTIST_AVATAR_CACHE: std::sync::OnceLock<
    std::sync::Mutex<HashMap<String, (Instant, Option<String>)>>,
> = std::sync::OnceLock::new();

fn page_cache() -> &'static std::sync::Mutex<HashMap<String, (Instant, Value)>> {
    ARTIST_PAGE_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn avatar_cache() -> &'static std::sync::Mutex<HashMap<String, (Instant, Option<String>)>> {
    ARTIST_AVATAR_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// Split combined artist credits into clean individual artist names.
pub fn split_artist_names(raw: &str) -> Vec<String> {
    let normalized = raw
        .replace(" feat. ", "\n")
        .replace(" Feat. ", "\n")
        .replace(" FEAT. ", "\n")
        .replace(" ft. ", "\n")
        .replace(" Ft. ", "\n")
        .replace(" FT. ", "\n")
        .replace(" feat ", "\n")
        .replace(" Feat ", "\n")
        .replace(" × ", "\n")
        .replace(" x ", "\n")
        .replace(" X ", "\n")
        .replace(" & ", "\n")
        .replace(';', "\n")
        .replace(',', "\n");
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for piece in normalized.lines() {
        let trimmed = piece
            .trim()
            .trim_matches(|c| c == '(' || c == ')' || c == '[' || c == ']')
            .trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_owned());
        }
    }
    if out.is_empty() && !raw.trim().is_empty() {
        out.push(raw.trim().to_owned());
    }
    out
}

/// Strict artist-name match score (0..=100; >= 75 indicates a real match for that artist).
pub fn artist_match_score(query: &str, candidate: &str) -> i32 {
    let nq = providers::normalize_text(query);
    let nc = providers::normalize_text(candidate);
    if nq.is_empty() || nc.is_empty() {
        return 0;
    }
    if nq == nc {
        return 100;
    }
    let sq: HashSet<&str> = nq.split_whitespace().collect();
    let sc: HashSet<&str> = nc.split_whitespace().collect();
    if sq == sc {
        return 94;
    }
    let inter = sq.intersection(&sc).count() as f64;
    let max_tokens = sq.len().max(sc.len()) as f64;
    let overlap = if max_tokens > 0.0 {
        inter / max_tokens
    } else {
        0.0
    };
    let min_len = nq.chars().count().min(nc.chars().count()) as f64;
    let max_len = nq.chars().count().max(nc.chars().count()) as f64;
    let len_ratio = if max_len > 0.0 {
        min_len / max_len
    } else {
        0.0
    };
    if overlap >= 0.85 && len_ratio >= 0.72 {
        return 86;
    }
    if min_len >= 4.0 && (nc.contains(&nq) || nq.contains(&nc)) && len_ratio >= 0.78 {
        return 80;
    }
    (overlap * 65.0) as i32
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ArtistPageReq {
    pub name: String,
    pub source: String,
    pub preferred_source: String,
    pub artist_id: String,
}

pub async fn page(State(a): State<Shared>, Json(req): Json<ArtistPageReq>) -> Api {
    let name = req.name.trim();
    if name.is_empty() {
        return Err(bad("Укажите имя исполнителя"));
    }

    let (has_vk, has_ym, has_sp, has_sc, has_yt) = {
        let s = a.state.lock().await;
        (
            !s["vkToken"].as_str().unwrap_or("").is_empty(),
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

    let pref = req.preferred_source.trim().to_lowercase();
    let explicit_src = req.source.trim().to_lowercase();
    let check_sc = has_sc
        || pref == "soundcloud"
        || explicit_src == "soundcloud"
        || (!has_vk && !has_ym && !has_sp && !has_yt);
    let check_yt = has_yt || pref == "youtube" || explicit_src == "youtube";

    let mask = format!(
        "{}{}{}{}{}",
        u8::from(has_vk),
        u8::from(has_ym),
        u8::from(has_sp),
        u8::from(check_sc),
        u8::from(check_yt)
    );
    let cache_key = format!("{}|{}", providers::normalize_text(name), mask);

    let mut pages_map: serde_json::Map<String, Value> = if req.artist_id.trim().is_empty() {
        if let Ok(guard) = page_cache().lock() {
            if let Some((ts, cached)) = guard.get(&cache_key) {
                if ts.elapsed() < Duration::from_secs(900) {
                    cached.as_object().cloned().unwrap_or_default()
                } else {
                    serde_json::Map::new()
                }
            } else {
                serde_json::Map::new()
            }
        } else {
            serde_json::Map::new()
        }
    } else {
        serde_json::Map::new()
    };

    if pages_map.is_empty() {
        let known_vk = if explicit_src == "vk" || pref == "vk" {
            req.artist_id.trim()
        } else {
            ""
        };
        let known_ym = if explicit_src == "yandex" || pref == "yandex" {
            req.artist_id.trim()
        } else {
            ""
        };
        let known_sp = if explicit_src == "spotify" || pref == "spotify" {
            req.artist_id.trim()
        } else {
            ""
        };
        let known_sc = if explicit_src == "soundcloud" || pref == "soundcloud" {
            req.artist_id.trim()
        } else {
            ""
        };
        let known_yt = if explicit_src == "youtube" || pref == "youtube" {
            req.artist_id.trim()
        } else {
            ""
        };

        let vk_fut = async {
            if has_vk {
                tokio::time::timeout(
                    Duration::from_secs(10),
                    vk::fetch_artist_page(&a, name, known_vk),
                )
                .await
                .ok()
                .flatten()
            } else {
                None
            }
        };
        let ym_fut = async {
            if has_ym {
                tokio::time::timeout(
                    Duration::from_secs(10),
                    providers::yandex::fetch_artist_page(&a, name, known_ym),
                )
                .await
                .ok()
                .flatten()
            } else {
                None
            }
        };
        let sp_fut = async {
            if has_sp {
                tokio::time::timeout(
                    Duration::from_secs(10),
                    providers::spotify::fetch_artist_page(&a, name, known_sp),
                )
                .await
                .ok()
                .flatten()
            } else {
                None
            }
        };
        let sc_fut = async {
            if check_sc {
                tokio::time::timeout(
                    Duration::from_secs(10),
                    providers::soundcloud::fetch_artist_page(&a, name, known_sc),
                )
                .await
                .ok()
                .flatten()
            } else {
                None
            }
        };

        let yt_fut = async {
            if check_yt {
                tokio::time::timeout(
                    Duration::from_secs(9),
                    providers::youtube::fetch_artist_page(&a, name, known_yt),
                )
                .await
                .ok()
                .flatten()
            } else {
                None
            }
        };

        let (vk_page, ym_page, sp_page, sc_page, yt_page) =
            tokio::join!(vk_fut, ym_fut, sp_fut, sc_fut, yt_fut);
        if let Some(p) = vk_page {
            pages_map.insert("vk".into(), p);
        }
        if let Some(p) = ym_page {
            pages_map.insert("yandex".into(), p);
        }
        if let Some(p) = sp_page {
            pages_map.insert("spotify".into(), p);
        }
        if let Some(p) = sc_page {
            pages_map.insert("soundcloud".into(), p);
        }
        if let Some(p) = yt_page {
            pages_map.insert("youtube".into(), p);
        }

        if !pages_map.is_empty() && req.artist_id.trim().is_empty() {
            if let Ok(mut guard) = page_cache().lock() {
                if guard.len() > 96 {
                    guard.retain(|_, (ts, _)| ts.elapsed() < Duration::from_secs(900));
                }
                guard.insert(cache_key, (Instant::now(), Value::Object(pages_map.clone())));
            }
        }
    }

    let order = ["yandex", "vk", "youtube", "spotify", "soundcloud"];
    let mut available_sources: Vec<String> = Vec::new();
    if !pref.is_empty() && pages_map.contains_key(&pref) {
        available_sources.push(pref.clone());
    }
    for s in order {
        if pages_map.contains_key(s) && !available_sources.iter().any(|x| x == s) {
            available_sources.push(s.to_owned());
        }
    }

    if available_sources.is_empty() {
        return Ok(Json(json!({
            "ok": true,
            "found": false,
            "availableSources": [],
            "activeSource": "",
            "page": null,
            "pages": {},
            "message": "Страница этого исполнителя не найдена на подключённых сервисах"
        })));
    }

    let active_source = if !explicit_src.is_empty() && pages_map.contains_key(&explicit_src) {
        explicit_src
    } else if !pref.is_empty() && pages_map.contains_key(&pref) {
        pref
    } else {
        available_sources[0].clone()
    };

    let active_page = pages_map.get(&active_source).cloned().unwrap_or(Value::Null);

    Ok(Json(json!({
        "ok": true,
        "found": true,
        "availableSources": available_sources,
        "activeSource": active_source,
        "page": active_page,
        "pages": Value::Object(pages_map)
    })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ArtistReleaseReq {
    pub source: String,
    pub release_id: String,
    pub vk_owner_id: i64,
    pub vk_album_id: i64,
    pub access_key: String,
    pub artist: String,
    pub title: String,
}

pub async fn release_tracks(State(a): State<Shared>, Json(req): Json<ArtistReleaseReq>) -> Api {
    let src = req.source.trim().to_lowercase();
    let tracks = match src.as_str() {
        "yandex" => providers::yandex::fetch_release_tracks(&a, &req.release_id).await?,
        "spotify" => providers::spotify::fetch_release_tracks(&a, &req.release_id).await?,
        "soundcloud" => providers::soundcloud::fetch_release_tracks(&a, &req.release_id).await?,
        "youtube" => providers::youtube::fetch_release_tracks(&a, &req.release_id).await?,
        "vk" => {
            vk::fetch_release_tracks(
                &a,
                req.vk_owner_id,
                req.vk_album_id,
                &req.access_key,
                &req.artist,
                &req.title,
            )
            .await?
        }
        _ => return Err(bad("Неизвестный сервис для загрузки релиза")),
    };
    Ok(Json(json!({
        "ok": true,
        "tracks": tracks
    })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ArtistAvatarsReq {
    pub names: Vec<String>,
    pub preferred_source: String,
}

async fn resolve_one_avatar(a: &App, name: &str, pref: &str, flags: (bool, bool, bool)) -> Option<String> {
    let key = providers::normalize_text(name);
    if key.is_empty() {
        return None;
    }
    if let Ok(guard) = avatar_cache().lock() {
        if let Some((ts, cached)) = guard.get(&key) {
            if ts.elapsed() < Duration::from_secs(1800) {
                return cached.clone();
            }
        }
    }
    let (has_vk, has_ym, has_sp) = flags;
    let mut order = Vec::new();
    if !pref.is_empty() {
        order.push(pref);
    }
    for s in ["yandex", "spotify", "vk", "youtube", "soundcloud"] {
        if !order.contains(&s) {
            order.push(s);
        }
    }
    let mut found: Option<String> = None;
    for src in order {
        let candidate = match src {
            "yandex" if has_ym => tokio::time::timeout(
                Duration::from_secs(4),
                providers::yandex::fetch_artist_avatar(a, name),
            )
            .await
            .ok()
            .flatten(),
            "spotify" if has_sp => tokio::time::timeout(
                Duration::from_secs(4),
                providers::spotify::fetch_artist_avatar(a, name),
            )
            .await
            .ok()
            .flatten(),
            "vk" if has_vk => tokio::time::timeout(
                Duration::from_secs(4),
                vk::fetch_artist_avatar(a, name),
            )
            .await
            .ok()
            .flatten(),
            "youtube" => tokio::time::timeout(
                Duration::from_secs(4),
                providers::youtube::fetch_artist_avatar(a, name),
            )
            .await
            .ok()
            .flatten(),
            "soundcloud" => tokio::time::timeout(
                Duration::from_secs(4),
                providers::soundcloud::fetch_artist_avatar(a, name),
            )
            .await
            .ok()
            .flatten(),
            _ => None,
        };
        if candidate.is_some() {
            found = candidate;
            break;
        }
    }
    if let Ok(mut guard) = avatar_cache().lock() {
        if guard.len() > 256 {
            guard.retain(|_, (ts, _)| ts.elapsed() < Duration::from_secs(1800));
        }
        guard.insert(key, (Instant::now(), found.clone()));
    }
    found
}

pub async fn resolve_avatars(State(a): State<Shared>, Json(req): Json<ArtistAvatarsReq>) -> Api {
    let flags = {
        let s = a.state.lock().await;
        (
            !s["vkToken"].as_str().unwrap_or("").is_empty(),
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
    let pref = req.preferred_source.trim().to_lowercase();
    let names: Vec<String> = req
        .names
        .into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .take(8)
        .collect();
    let a_ref = &a;
    let pref_ref = pref.as_str();
    let futs = names.iter().map(|nm| async move {
        let av = resolve_one_avatar(a_ref, nm, pref_ref, flags).await;
        (nm.clone(), av)
    });
    let mut map = serde_json::Map::new();
    for (nm, av) in futures_util::future::join_all(futs).await {
        if let Some(u) = av {
            map.insert(nm, json!(u));
        }
    }
    Ok(Json(json!({ "ok": true, "avatars": Value::Object(map) })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_matches_artists_strictly() {
        assert_eq!(
            split_artist_names("DVRST, Игорь Скляр, Atomic Heart"),
            vec!["DVRST", "Игорь Скляр", "Atomic Heart"]
        );
        assert_eq!(
            split_artist_names("Travis Scott feat. Playboi Carti"),
            vec!["Travis Scott", "Playboi Carti"]
        );
        assert_eq!(
            split_artist_names("Юлия Савичева, Братство Атома & DVRST"),
            vec!["Юлия Савичева", "Братство Атома", "DVRST"]
        );
        assert!(artist_match_score("Баста", "Баста") == 100);
        assert!(artist_match_score("Баста", "Бастард") < 75);
        assert!(artist_match_score("Playboi Carti", "Playboi Carti") == 100);
        assert!(artist_match_score("Playboi Carti", "Carti Fanclub") < 75);
        assert!(artist_match_score("Ёлка", "Елка") == 100);
    }
}
