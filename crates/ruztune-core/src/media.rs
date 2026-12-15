use super::*;
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use axum::http::Uri;
use futures_util::StreamExt;
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;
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

fn parse_m3u8_attrs(line: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some((_, mut rest)) = line.split_once(':') else {
        return out;
    };
    while !rest.is_empty() {
        rest = rest.trim_start_matches([',', ' ']);
        let Some((k, after_eq)) = rest.split_once('=') else {
            break;
        };
        let key = k.trim().to_ascii_uppercase();
        if let Some(quoted) = after_eq.strip_prefix('"') {
            if let Some((val, tail)) = quoted.split_once('"') {
                out.insert(key, val.to_owned());
                rest = tail;
            } else {
                break;
            }
        } else if let Some((val, tail)) = after_eq.split_once(',') {
            out.insert(key, val.trim().to_owned());
            rest = tail;
        } else {
            out.insert(key, after_eq.trim().to_owned());
            break;
        }
    }
    out
}

fn parse_hex_iv(raw: &str) -> Option<[u8; 16]> {
    let hex = raw
        .trim()
        .strip_prefix("0x")
        .or_else(|| raw.trim().strip_prefix("0X"))
        .unwrap_or(raw.trim());
    if hex.is_empty() || hex.len() > 32 {
        return None;
    }
    let padded = format!("{hex:0>32}");
    let mut iv = [0u8; 16];
    for (i, slot) in iv.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&padded[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(iv)
}

fn decrypt_aes128_cbc(data: &[u8], key: &[u8; 16], iv: &[u8; 16]) -> Api<Vec<u8>> {
    if data.is_empty() || data.len() % 16 != 0 {
        return Err(bad("Некорректный зашифрованный аудиосегмент"));
    }
    let mut buf = data.to_vec();
    let plain_len = Aes128CbcDec::new(key.into(), iv.into())
        .decrypt_padded_mut::<Pkcs7>(&mut buf)
        .map_err(|_| bad("Ошибка расшифровки HLS-сегмента"))?
        .len();
    buf.truncate(plain_len);
    Ok(buf)
}

fn demux_mpegts_audio(data: &[u8], audio_pid: &mut Option<u16>, out: &mut Vec<u8>) -> bool {
    if data.len() < 188 {
        return false;
    }
    let Some(start) = data
        .windows(189)
        .position(|w| w[0] == 0x47 && w[188] == 0x47)
        .or_else(|| (data[0] == 0x47 && data.len() == 188).then_some(0))
    else {
        return false;
    };
    let mut found_ts = false;
    let mut pos = start;
    while pos + 188 <= data.len() {
        let pkt = &data[pos..pos + 188];
        if pkt[0] != 0x47 {
            pos += 1;
            continue;
        }
        found_ts = true;
        pos += 188;
        let pusi = (pkt[1] & 0x40) != 0;
        let pid = (((pkt[1] & 0x1F) as u16) << 8) | (pkt[2] as u16);
        let afc = (pkt[3] >> 4) & 0x03;
        if (afc & 0x01) == 0 || pid == 0 || pid == 0x1FFF {
            continue;
        }
        let mut idx = 4usize;
        if (afc & 0x02) != 0 {
            let af_len = pkt[4] as usize;
            idx = 5 + af_len;
            if idx >= 188 {
                continue;
            }
        }
        let payload = &pkt[idx..188];
        if pusi && payload.len() >= 9 && payload[0] == 0 && payload[1] == 0 && payload[2] == 1 {
            let stream_id = payload[3];
            if (stream_id & 0xE0) == 0xC0 {
                *audio_pid = Some(pid);
                let hdr_len = 9 + (payload[8] as usize);
                if hdr_len < payload.len() {
                    out.extend_from_slice(&payload[hdr_len..]);
                }
            }
        } else if Some(pid) == *audio_pid {
            out.extend_from_slice(payload);
        }
    }
    found_ts
}

struct HlsSegment {
    url: Url,
    byte_range: Option<(u64, u64)>,
    key_url: Option<Url>,
    iv: Option<[u8; 16]>,
}

async fn resolve_hls_segments(
    initial_body: &str,
    initial_base: &Url,
) -> Api<Vec<HlsSegment>> {
    let mut current_body = initial_body.to_owned();
    let mut current_base = initial_base.clone();
    let mut visited = HashSet::new();

    for _ in 0..4 {
        if !visited.insert(current_base.as_str().to_owned()) {
            return Err(bad("Циклический HLS-плейлист"));
        }
        let mut variants: Vec<(u64, Url)> = Vec::new();
        let mut segments: Vec<HlsSegment> = Vec::new();
        let mut pending_bw: Option<u64> = None;
        let mut media_seq: u64 = 0;
        let mut key_url: Option<Url> = None;
        let mut key_iv: Option<[u8; 16]> = None;
        let mut pending_range: Option<(u64, u64)> = None;
        let mut range_offsets: HashMap<String, u64> = HashMap::new();
        let mut init_map: Option<HlsSegment> = None;
        let mut added_init = false;

        for raw_line in current_body.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with("#EXT-X-MEDIA-SEQUENCE:") {
                if let Some(v) = line.split_once(':').and_then(|(_, n)| n.trim().parse().ok()) {
                    media_seq = v;
                }
                continue;
            }
            if line.starts_with("#EXT-X-KEY:") {
                let attrs = parse_m3u8_attrs(line);
                let method = attrs
                    .get("METHOD")
                    .map(|s| s.to_ascii_uppercase())
                    .unwrap_or_else(|| "NONE".into());
                if method == "NONE" {
                    key_url = None;
                    key_iv = None;
                } else if method == "AES-128" {
                    let uri = attrs
                        .get("URI")
                        .ok_or_else(|| bad("Отсутствует ключ шифрования HLS"))?;
                    key_url = Some(
                        current_base
                            .join(uri)
                            .map_err(|_| bad("Некорректный адрес ключа HLS"))?,
                    );
                    key_iv = attrs.get("IV").and_then(|v| parse_hex_iv(v));
                }
                continue;
            }
            if line.starts_with("#EXT-X-STREAM-INF:") {
                let attrs = parse_m3u8_attrs(line);
                pending_bw = Some(
                    attrs
                        .get("BANDWIDTH")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0),
                );
                continue;
            }
            if line.starts_with("#EXT-X-BYTERANGE:") {
                if let Some((_, spec)) = line.split_once(':') {
                    let (len_s, off_s) = spec.trim().split_once('@').map_or((spec.trim(), None), |(a, b)| (a, Some(b)));
                    if let Ok(len) = len_s.parse::<u64>() {
                        pending_range = Some((len, off_s.and_then(|o| o.parse().ok()).unwrap_or(u64::MAX)));
                    }
                }
                continue;
            }
            if line.starts_with("#EXT-X-MAP:") {
                let attrs = parse_m3u8_attrs(line);
                if let Some(uri) = attrs.get("URI") {
                    if let Ok(u) = current_base.join(uri) {
                        init_map = Some(HlsSegment {
                            url: u,
                            byte_range: None,
                            key_url: key_url.clone(),
                            iv: key_iv,
                        });
                        added_init = false;
                    }
                }
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            let target = current_base
                .join(line)
                .map_err(|_| bad("Некорректный сегмент HLS"))?;
            if let Some(bw) = pending_bw.take() {
                variants.push((bw, target));
                continue;
            }
            if let Some(map_seg) = init_map.take() {
                if !added_init {
                    segments.push(map_seg);
                    added_init = true;
                }
            }
            let byte_range = pending_range.take().map(|(len, off_raw)| {
                let key_s = target.as_str().to_owned();
                let start = if off_raw == u64::MAX {
                    *range_offsets.get(&key_s).unwrap_or(&0)
                } else {
                    off_raw
                };
                range_offsets.insert(key_s, start + len);
                (start, start + len.saturating_sub(1))
            });
            let iv = key_url
                .as_ref()
                .map(|_| key_iv.unwrap_or_else(|| (media_seq as u128).to_be_bytes()));
            segments.push(HlsSegment {
                url: target,
                byte_range,
                key_url: key_url.clone(),
                iv,
            });
            media_seq += 1;
        }

        if let Some((_, best_url)) = variants.into_iter().max_by_key(|(bw, _)| *bw) {
            let res = remote(best_url.clone(), &HeaderMap::new()).await?;
            current_base = res.url().clone();
            let bytes = bounded(res).await?;
            current_body = String::from_utf8_lossy(&bytes).into_owned();
            continue;
        }
        return Ok(segments);
    }
    Err(bad("Слишком глубокий HLS-плейлист"))
}

async fn assemble_hls_audio(body: &str, base: &Url) -> Api<Vec<u8>> {
    let segments = resolve_hls_segments(body, base).await?;
    if segments.is_empty() {
        return Err(bad("Пустой аудиопоток HLS"));
    }
    let mut keys: HashMap<String, [u8; 16]> = HashMap::new();
    let mut demuxed = Vec::new();
    let mut raw_fallback = Vec::new();
    let mut audio_pid: Option<u16> = None;
    let mut saw_ts = false;

    for seg in segments {
        let mut h = HeaderMap::new();
        if let Some((start, end)) = seg.byte_range {
            if let Ok(v) = format!("bytes={start}-{end}").parse() {
                h.insert(header::RANGE, v);
            }
        }
        let res = remote(seg.url, &h).await?;
        let mut bytes = bounded(res).await?;
        if let Some(kurl) = seg.key_url {
            let ks = kurl.as_str().to_owned();
            let key = if let Some(cached) = keys.get(&ks) {
                *cached
            } else {
                let kres = remote(kurl, &HeaderMap::new()).await?;
                let kb = bounded(kres).await?;
                let arr: [u8; 16] = kb
                    .try_into()
                    .map_err(|_| bad("Некорректный ключ шифрования HLS"))?;
                keys.insert(ks, arr);
                arr
            };
            let iv = seg.iv.ok_or_else(|| bad("Отсутствует IV для HLS"))?;
            bytes = decrypt_aes128_cbc(&bytes, &key, &iv)?;
        }
        if demuxed.len() + bytes.len() > library::MAX
            || raw_fallback.len() + bytes.len() > library::MAX
        {
            return Err(bad("Недопустимый размер файла"));
        }
        if demux_mpegts_audio(&bytes, &mut audio_pid, &mut demuxed) {
            saw_ts = true;
        } else {
            raw_fallback.extend_from_slice(&bytes);
        }
    }

    if saw_ts && !demuxed.is_empty() {
        Ok(demuxed)
    } else if !raw_fallback.is_empty() {
        Ok(raw_fallback)
    } else {
        Err(bad("Не удалось извлечь аудио из HLS-потока"))
    }
}

async fn fetch_download_bytes(raw_url: &str) -> Api<Vec<u8>> {
    let res = remote(parse(raw_url)?, &HeaderMap::new()).await?;
    let mime = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    let final_url = res.url().clone();
    let bytes = bounded(res).await?;
    let looks_hls = mime.contains("mpegurl")
        || final_url.path().ends_with(".m3u8")
        || bytes.starts_with(b"#EXTM3U");
    if looks_hls {
        let text = String::from_utf8_lossy(&bytes);
        assemble_hls_audio(&text, &final_url).await
    } else {
        Ok(bytes)
    }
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
        let parsed = parse(&src.url)?;
        if parsed.path().ends_with(".m3u8") {
            let bytes = fetch_download_bytes(&src.url).await?;
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "audio/mpeg")
                .header(header::CONTENT_LENGTH, bytes.len())
                .header("x-content-type-options", "nosniff")
                .body(Body::from(bytes))
                .unwrap()
        } else {
            let res = remote(parsed, req.headers()).await?;
            let mime = res
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_lowercase();
            if mime.contains("mpegurl") || res.url().path().ends_with(".m3u8") {
                let base = res.url().clone();
                let raw = bounded(res).await?;
                let bytes = assemble_hls_audio(&String::from_utf8_lossy(&raw), &base).await?;
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "audio/mpeg")
                    .header(header::CONTENT_LENGTH, bytes.len())
                    .header("x-content-type-options", "nosniff")
                    .body(Body::from(bytes))
                    .unwrap()
            } else {
                relay(res, false).await?
            }
        }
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
        fetch_download_bytes(&src.url).await?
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

    #[test]
    fn hls_aes128_and_ts_demux() {
        use aes::cipher::BlockEncryptMut;
        type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;
        let key = [0x11u8; 16];
        let iv = parse_hex_iv("0x00000000000000000000000000000005").unwrap();
        assert_eq!(iv[15], 5);
        let msg = b"hello-vk-audio-segment";
        let mut buf = vec![0u8; 32];
        buf[..msg.len()].copy_from_slice(msg);
        let ct = Aes128CbcEnc::new((&key).into(), (&iv).into())
            .encrypt_padded_mut::<Pkcs7>(&mut buf, msg.len())
            .unwrap()
            .to_vec();
        assert_eq!(decrypt_aes128_cbc(&ct, &key, &iv).unwrap(), msg);

        // Build one valid 188-byte MPEG-TS audio PES packet on PID 0x0101
        let mut pkt = [0u8; 188];
        pkt[0] = 0x47;
        pkt[1] = 0x41; // PUSI=1, PID high=1
        pkt[2] = 0x01; // PID low=1 -> PID 0x0101
        pkt[3] = 0x10; // payload only
        pkt[4..13].copy_from_slice(&[0x00, 0x00, 0x01, 0xC0, 0x00, 0x10, 0x80, 0x00, 0x00]);
        pkt[13..17].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x64]);
        let mut pid = None;
        let mut out = Vec::new();
        assert!(demux_mpegts_audio(&pkt, &mut pid, &mut out));
        assert_eq!(pid, Some(0x0101));
        assert_eq!(&out[..4], &[0xFF, 0xFB, 0x90, 0x64]);
    }
}
