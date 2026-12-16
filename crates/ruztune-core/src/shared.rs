use super::*;

const DEFAULT_SYNC_BASE: &str = "https://ruztune-sync.netlify.app/api/folders";
const SHARE_LINK_BASE: &str = "https://ruzzik-off.github.io/ruztune/?folder=";

fn sync_base() -> String {
    std::env::var("RUZTUNE_SYNC_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SYNC_BASE.to_owned())
}

pub fn extract_folder_id(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i..].starts_with(b"rt_") {
            let start = i;
            let mut j = i + 3;
            while j < bytes.len()
                && (bytes[j].is_ascii_lowercase() || bytes[j].is_ascii_digit())
            {
                j += 1;
            }
            let suffix_len = j - (start + 3);
            if (8..=24).contains(&suffix_len) {
                return Some(raw[start..j].to_owned());
            }
        }
        i += 1;
    }
    None
}

fn share_url(id: &str) -> String {
    format!("{SHARE_LINK_BASE}{id}")
}

async fn parse_cloud(res: reqwest::Response) -> Api<Value> {
    let status = res.status();
    let data = res.json::<Value>().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let msg = data["error"]
            .as_str()
            .unwrap_or("Облачный сервер общих папок временно недоступен");
        return Err(Error(
            if status.is_client_error() {
                status
            } else {
                StatusCode::BAD_GATEWAY
            },
            msg.to_owned(),
        ));
    }
    Ok(data)
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CreateReq {
    title: String,
    creator: String,
    tracks: Vec<Value>,
}

pub async fn create(State(a): State<Shared>, Json(req): Json<CreateReq>) -> Api {
    let title = req.title.trim();
    if title.is_empty() {
        return Err(bad("Укажите название общей папки"));
    }
    let res = a
        .client
        .post(sync_base())
        .json(&json!({
            "title": title,
            "creator": req.creator.trim(),
            "tracks": req.tracks
        }))
        .send()
        .await?;
    let data = parse_cloud(res).await?;
    let id = data["folder"]["id"].as_str().unwrap_or("");
    Ok(Json(json!({
        "ok": true,
        "folder": data["folder"],
        "shareUrl": share_url(id)
    })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct JoinReq {
    link: String,
    member: String,
    token: String,
}

pub async fn join(State(a): State<Shared>, Json(req): Json<JoinReq>) -> Api {
    let id = extract_folder_id(&req.link)
        .ok_or_else(|| bad("Неверная ссылка или код общей папки"))?;
    let res = a
        .client
        .post(format!("{}/{id}/join", sync_base()))
        .json(&json!({ "member": req.member.trim() }))
        .send()
        .await?;
    let data = parse_cloud(res).await?;
    let metas = data["folder"]["tracks"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let resolved = providers::resolve_shared_tracks(&a, &req.token, metas).await;
    Ok(Json(json!({
        "ok": true,
        "folder": data["folder"],
        "tracks": resolved,
        "shareUrl": share_url(&id)
    })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct FetchReq {
    id: String,
    token: String,
}

pub async fn fetch(State(a): State<Shared>, Json(req): Json<FetchReq>) -> Api {
    let id = extract_folder_id(&req.id)
        .ok_or_else(|| bad("Неверный идентификатор общей папки"))?;
    let res = a
        .client
        .get(format!("{}/{id}", sync_base()))
        .send()
        .await?;
    let data = parse_cloud(res).await?;
    let metas = data["folder"]["tracks"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let resolved = providers::resolve_shared_tracks(&a, &req.token, metas).await;
    Ok(Json(json!({
        "ok": true,
        "folder": data["folder"],
        "tracks": resolved,
        "shareUrl": share_url(&id)
    })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct AddTrackReq {
    id: String,
    track: Value,
    added_by: String,
}

pub async fn add_track(State(a): State<Shared>, Json(req): Json<AddTrackReq>) -> Api {
    let id = extract_folder_id(&req.id)
        .ok_or_else(|| bad("Неверный идентификатор общей папки"))?;
    let res = a
        .client
        .post(format!("{}/{id}/tracks", sync_base()))
        .json(&json!({
            "track": req.track,
            "addedBy": req.added_by.trim()
        }))
        .send()
        .await?;
    let data = parse_cloud(res).await?;
    Ok(Json(json!({
        "ok": true,
        "added": data["added"].as_u64().unwrap_or(0),
        "folder": data["folder"],
        "shareUrl": share_url(&id)
    })))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveTrackReq {
    id: String,
    key: String,
}

pub async fn remove_track(State(a): State<Shared>, Json(req): Json<RemoveTrackReq>) -> Api {
    let id = extract_folder_id(&req.id)
        .ok_or_else(|| bad("Неверный идентификатор общей папки"))?;
    let res = a
        .client
        .delete(format!(
            "{}/{id}/tracks?key={}",
            sync_base(),
            library::encode(req.key.trim())
        ))
        .send()
        .await?;
    let data = parse_cloud(res).await?;
    Ok(Json(json!({
        "ok": true,
        "folder": data["folder"],
        "shareUrl": share_url(&id)
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_folder_ids() {
        assert_eq!(
            extract_folder_id("rt_ab12cd34ef56").as_deref(),
            Some("rt_ab12cd34ef56")
        );
        assert_eq!(
            extract_folder_id("https://ruzzik-off.github.io/ruztune/?folder=rt_99x88y77z66a").as_deref(),
            Some("rt_99x88y77z66a")
        );
        assert_eq!(
            extract_folder_id("ruztune://folder/rt_abcd1234ef").as_deref(),
            Some("rt_abcd1234ef")
        );
        assert_eq!(extract_folder_id("invalid"), None);
    }
}
