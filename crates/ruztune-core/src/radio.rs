use super::*;
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Filter {
    q: String,
    tag: String,
}

fn genre(tag: &str) -> &str {
    match tag {
        "чилл" => "chillout",
        "рэп" => "hiphop",
        "джаз" => "jazz",
        "рок" => "rock",
        "lo-fi" => "lofi",
        "электроника" => "electronic",
        "поп" => "pop",
        v => v,
    }
}

fn station(row: Value) -> Option<Value> {
    let id = row["stationuuid"].as_str()?;
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let url = ["url_resolved", "url"].iter().find_map(|k| {
        row[*k]
            .as_str()
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
    })?;
    Some(json!({
        "id": format!("rb_{id}"),
        "name": row["name"].as_str().unwrap_or("Радиостанция"),
        "tags": row["tags"].as_str().filter(|s|!s.is_empty()).unwrap_or("Онлайн-радио"),
        "url": url,
        "country": row["countrycode"],
        "bitrate": row["bitrate"],
        "favicon": row["favicon"],
        "accent": "linear-gradient(135deg, #334155, #0f172a)"
    }))
}

static BASE_STATIONS: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();

pub async fn stations(State(a): State<Shared>, Query(f): Query<Filter>) -> Json<Value> {
    let q = f.q.trim().to_lowercase();
    let tag = f.tag.trim().to_lowercase();
    let mut rows: Vec<Value> = BASE_STATIONS
        .get_or_init(|| serde_json::from_str(include_str!("stations.json")).unwrap())
        .clone();
    rows.retain(|s| {
        format!("{} {}", s["name"], s["tags"])
            .to_lowercase()
            .contains(&q)
            && s["tags"].to_string().to_lowercase().contains(&tag)
    });
    if !q.is_empty() || !tag.is_empty() {
        let mut params = vec![
            ("limit", "36"),
            ("hidebroken", "true"),
            ("order", "clickcount"),
            ("reverse", "true"),
        ];
        if !q.is_empty() {
            params.push(("name", q.as_str()))
        }
        if !tag.is_empty() {
            params.push(("tag", genre(&tag)))
        }
        for host in ["de1", "at1", "nl1"] {
            let Ok(res) = a
                .client
                .get(format!(
                    "https://{host}.api.radio-browser.info/json/stations/search"
                ))
                .header(header::USER_AGENT, "RuzTune/1.0")
                .timeout(Duration::from_secs(4))
                .query(&params)
                .send()
                .await
                .and_then(|r| r.error_for_status())
            else {
                continue;
            };
            if let Ok(found) = res.json::<Vec<Value>>().await {
                for item in found.into_iter().filter_map(station) {
                    if !rows.iter().any(|r| r["url"] == item["url"]) {
                        rows.push(item)
                    }
                }
                break;
            }
        }
    }
    Json(json!({"stations":rows}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolved_stream_and_localized_genre() {
        let entry = station(json!({
            "stationuuid": "xyz",
            "url": "http://radio.example",
            "url_resolved": "https://radio.example/stream",
            "countrycode": "RU",
            "tags": "rock"
        }))
        .unwrap();
        assert_eq!(entry["id"], "rb_xyz");
        assert_eq!(entry["url"], "https://radio.example/stream");
        assert_eq!(genre("рок"), entry["tags"]);
        assert!(station(json!({"stationuuid":"xyz","url":"file:///a"})).is_none());
    }
}
