use super::*;
use axum::http::Uri;
use futures_util::StreamExt;
use std::net::IpAddr;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    url: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    add_to_library: bool,
}

fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => {
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_unspecified()
                && !v.is_multicast()
                && !v.is_broadcast()
                && v.octets()[0] != 0
                && !(v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]))
        }
        IpAddr::V6(v) => v.segments()[0] & 0xe000 == 0x2000,
    }
}
static STREAM_CLIENTS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<(String, SocketAddr), reqwest::Client>>,
> = std::sync::OnceLock::new();

fn pinned_client(host: &str, addr: SocketAddr) -> Api<reqwest::Client> {
    let lock = STREAM_CLIENTS
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let key = (host.to_owned(), addr);
    if let Ok(map) = lock.lock() {
        if let Some(c) = map.get(&key) {
            return Ok(c.clone());
        }
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .resolve(host, addr)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(8)
        .tcp_nodelay(true)
        .build()?;
    if let Ok(mut map) = lock.lock() {
        if map.len() >= 32 {
            map.clear();
        }
        map.insert(key, client.clone());
    }
    Ok(client)
}

// Pin the checked address on each hop, including redirects from station URLs.
async fn remote(mut url: Url, h: &HeaderMap) -> Api<reqwest::Response> {
    for _ in 0..6 {
        if !matches!(url.scheme(), "https" | "http")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(bad("Invalid stream URL"));
        }
        let host = url.host_str().ok_or_else(|| bad("Invalid stream URL"))?;
        let addr = tokio::net::lookup_host((
            host.trim_matches(['[', ']']),
            url.port_or_known_default().unwrap(),
        ))
        .await?
        .find(|v| public(v.ip()))
        .ok_or_else(|| bad("Invalid stream URL"))?;
        let client = pinned_client(host, addr)?;
        let mut req = client.get(url.clone()).header(header::USER_AGENT, vk::UA);
        if let Some(range) = h.get(header::RANGE) {
            req = req.header(header::RANGE, range)
        }
        let res = req.send().await?;
        if !res.status().is_redirection() {
            return Ok(res);
        }
        url = res
            .headers()
            .get(header::LOCATION)
            .and_then(|l| url.join(l.to_str().ok()?).ok())
            .ok_or_else(|| bad("Invalid redirect"))?;
    }
    Err(bad("Too many redirects"))
}

fn parse(raw: &str) -> Api<Url> {
    let inner = raw.strip_prefix("/api/vk/stream?").and_then(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .find(|(k, _)| k == "url")
            .map(|v| v.1.into_owned())
    });
    Url::parse(inner.as_deref().unwrap_or(raw)).map_err(|_| bad("Invalid stream URL"))
}

fn playlist(body: &str, base: &Url) -> String {
    let rewrite = |path: &str| {
        base.join(path)
            .map(|v| format!("/api/vk/stream?url={}", library::encode(v.as_str())))
            .unwrap_or_else(|_| path.into())
    };
    body.lines()
        .map(|line| {
            if let Some((prefix, rest)) = line.split_once("URI=\"") {
                if let Some((path, end)) = rest.split_once('"') {
                    return format!("{prefix}URI=\"{}\"{end}", rewrite(path));
                }
            }
            if line.is_empty() || line.starts_with('#') {
                line.to_owned()
            } else {
                rewrite(line)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

async fn proxy(raw: &str, h: &HeaderMap, image: bool) -> Api<Response> {
    let res = remote(parse(raw)?, h).await?;
    relay(res, image).await
}

async fn relay(res: reqwest::Response, image: bool) -> Api<Response> {
    let mime = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if image && !mime.starts_with("image/") {
        return Err(bad("Not an image"));
    }
    if !image && (mime.contains("mpegurl") || res.url().path().ends_with(".m3u8")) {
        let base = res.url().clone();
        let body = bounded(res).await?;
        return Ok((
            [(header::CONTENT_TYPE, "application/vnd.apple.mpegurl")],
            playlist(&String::from_utf8_lossy(&body), &base),
        )
            .into_response());
    }
    let mut out = Response::builder()
        .status(res.status())
        .header("x-content-type-options", "nosniff");
    if image {
        out = out.header(header::CACHE_CONTROL, "public, max-age=86400")
    }
    for key in [
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
    ] {
        if let Some(v) = res.headers().get(&key) {
            out = out.header(key, v)
        }
    }
    let mime = if mime.starts_with("audio/")
        || mime.starts_with("video/")
        || (image && mime.starts_with("image/") && !mime.contains("svg"))
    {
        mime.as_str()
    } else {
        "application/octet-stream"
    };
    Ok(out
        .header(header::CONTENT_TYPE, mime)
        .body(Body::from_stream(res.bytes_stream()))
        .unwrap())
}

pub async fn stream(uri: Uri, headers: HeaderMap, Query(src): Query<Source>) -> Api<Response> {
    proxy(&src.url, &headers, uri.path() == "/api/cover-proxy").await
}

async fn bounded(res: reqwest::Response) -> Api<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut stream = res.error_for_status()?.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        if bytes.len() + chunk.len() > library::MAX {
            return Err(bad("Недопустимый размер файла"));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub fn filename(name: &str) -> String {
    let clean = name.replace(
        [
            '/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0', '\r', '\n',
        ],
        "_",
    );
    let clean = clean.trim_matches([' ', '.']);
    if clean.is_empty() {
        "RuzTune_Track.mp3".into()
    } else if clean.to_lowercase().ends_with(".mp3") {
        clean.into()
    } else {
        format!("{clean}.mp3")
    }
}

async fn local(a: &App, src: &str) -> Api<PathBuf> {
    let file =
        percent_encoding::percent_decode_str(src.trim_start_matches("/music/")).decode_utf8_lossy();
    if !library::safe(&file) {
        return Err(bad("Invalid filename"));
    }
    let path = a.config.data_dir.join("music").join(file.as_ref());
    if !fs::symlink_metadata(&path).await.is_ok_and(|m| m.is_file()) {
        return Err(Error(StatusCode::NOT_FOUND, "Файл не найден".into()));
    }
    Ok(path)
}

pub async fn download(
    State(a): State<Shared>,
    Query(src): Query<Source>,
    req: Request,
) -> Api<Response> {
    let mut out = if src.url.starts_with("/music/") {
        ServeFile::new(local(&a, &src.url).await?)
            .oneshot(req)
            .await
            .unwrap()
            .into_response()
    } else {
        proxy(&src.url, req.headers(), false).await?
    };
    out.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!(
            "attachment; filename*=UTF-8''{}",
            library::encode(&filename(&src.name))
        )
        .parse()
        .unwrap(),
    );
    Ok(out)
}

pub async fn save(State(a): State<Shared>, Json(src): Json<Source>) -> Api {
    let bytes = if src.url.starts_with("/music/") {
        fs::read(local(&a, &src.url).await?).await?
    } else {
        bounded(remote(parse(&src.url)?, &HeaderMap::new()).await?).await?
    };
    if bytes.is_empty() || bytes.len() > library::MAX {
        return Err(bad("Недопустимый размер файла"));
    }
    let mut name = filename(&src.name);
    let dir = a.config.data_dir.join("downloads");
    let mut file = loop {
        match fs::File::create_new(dir.join(&name)).await {
            Ok(f) => break f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                name = format!("{}_{}", uuid::Uuid::new_v4(), filename(&src.name))
            }
            Err(e) => return Err(e.into()),
        }
    };
    use tokio::io::AsyncWriteExt;
    file.write_all(&bytes).await?;
    file.flush().await?;
    let track = if src.add_to_library {
        Some(library::add(&a, &filename(&src.name), 0, &bytes).await?)
    } else {
        None
    };
    Ok(Json(json!({"ok":true,"filename":name,"track":track})))
}

pub async fn mobile_download(State(a): State<Shared>, Json(src): Json<Source>) -> Api {
    let clean_name = filename(&src.name);
    let download_path = format!(
        "/api/download?url={}&name={}",
        library::encode(&src.url),
        library::encode(&clean_name)
    );
    let native = a.bridge.download_track(&download_path, &clean_name);
    Ok(Json(json!({
        "ok": true,
        "native": native,
        "filename": clean_name
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rewrites_hls() {
        let u = parse("https://music.example/a/list.m3u8").unwrap();
        let out = playlist(
            "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\n../seg.ts",
            &u,
        );
        assert!(out.contains(&library::encode("https://music.example/a/key")));
        assert!(out.contains(&library::encode("https://music.example/seg.ts")));
    }
    #[tokio::test]
    async fn relay_ranges_and_cover_cache() {
        let response = axum::http::Response::builder()
            .status(206)
            .header(header::CONTENT_RANGE, "bytes 3-5/10")
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_TYPE, "audio/mpeg")
            .body("345")
            .unwrap();
        let out = relay(response.into(), false).await.unwrap();
        assert_eq!(out.status(), 206);
        assert_eq!(out.headers()[header::CONTENT_RANGE], "bytes 3-5/10");
        assert_eq!(
            axum::body::to_bytes(out.into_body(), 3).await.unwrap(),
            "345"
        );
        let image = axum::http::Response::builder()
            .header(header::CONTENT_TYPE, "image/png")
            .body("data")
            .unwrap();
        let out = relay(image.into(), true).await.unwrap();
        assert_eq!(
            out.headers()[header::CACHE_CONTROL],
            "public, max-age=86400"
        );
        assert!(relay(axum::http::Response::new("html").into(), true)
            .await
            .is_err());
    }
    #[test]
    fn private_hosts() {
        for s in [
            "127.0.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "169.254.169.254",
            "10.0.0.1",
        ] {
            assert!(!public(s.parse().unwrap()))
        }
    }
}
