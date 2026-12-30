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

static DNS_CACHE: std::sync::OnceLock<
    std::sync::Mutex<HashMap<(String, u16), (SocketAddr, Instant)>>,
> = std::sync::OnceLock::new();
const DNS_TTL: Duration = Duration::from_secs(300);

struct CachedEntry {
    content_type: String,
    bytes: Vec<u8>,
    expires_at: Instant,
    last_used: Instant,
}

struct PrefetchStore {
    entries: HashMap<String, CachedEntry>,
    total_bytes: usize,
}

static PREFETCH_CACHE: std::sync::OnceLock<std::sync::Mutex<PrefetchStore>> =
    std::sync::OnceLock::new();
static PREFETCH_INFLIGHT: std::sync::OnceLock<std::sync::Mutex<HashMap<String, Instant>>> =
    std::sync::OnceLock::new();
const PREFETCH_MAX_BYTES: usize = 16 * 1024 * 1024;
const PREFETCH_MAX_ENTRY: usize = 4 * 1024 * 1024;
const PREFETCH_MEDIA_TTL: Duration = Duration::from_secs(90);
const PREFETCH_COVER_TTL: Duration = Duration::from_secs(600);

fn prefetch_store() -> &'static std::sync::Mutex<PrefetchStore> {
    PREFETCH_CACHE.get_or_init(|| {
        std::sync::Mutex::new(PrefetchStore {
            entries: HashMap::new(),
            total_bytes: 0,
        })
    })
}

fn prefetch_get(key: &str) -> Option<(String, Vec<u8>)> {
    let now = Instant::now();
    let mut store = prefetch_store().lock().ok()?;
    let expired = store
        .entries
        .get(key)
        .map(|e| now >= e.expires_at)
        .unwrap_or(false);
    if expired {
        if let Some(old) = store.entries.remove(key) {
            store.total_bytes = store.total_bytes.saturating_sub(old.bytes.len());
        }
        return None;
    }
    let entry = store.entries.get_mut(key)?;
    entry.last_used = now;
    Some((entry.content_type.clone(), entry.bytes.clone()))
}

fn prefetch_put(key: String, content_type: String, bytes: Vec<u8>, ttl: Duration) {
    if bytes.is_empty() || bytes.len() > PREFETCH_MAX_ENTRY {
        return;
    }
    let now = Instant::now();
    let Ok(mut store) = prefetch_store().lock() else {
        return;
    };
    let expired_keys: Vec<String> = store
        .entries
        .iter()
        .filter(|(_, e)| now >= e.expires_at)
        .map(|(k, _)| k.clone())
        .collect();
    for k in expired_keys {
        if let Some(old) = store.entries.remove(&k) {
            store.total_bytes = store.total_bytes.saturating_sub(old.bytes.len());
        }
    }
    if let Some(old) = store.entries.remove(&key) {
        store.total_bytes = store.total_bytes.saturating_sub(old.bytes.len());
    }
    while store.total_bytes + bytes.len() > PREFETCH_MAX_BYTES {
        let Some(oldest_key) = store
            .entries
            .iter()
            .min_by_key(|(_, e)| e.last_used)
            .map(|(k, _)| k.clone())
        else {
            break;
        };
        if let Some(old) = store.entries.remove(&oldest_key) {
            store.total_bytes = store.total_bytes.saturating_sub(old.bytes.len());
        }
    }
    store.total_bytes += bytes.len();
    store.entries.insert(
        key,
        CachedEntry {
            content_type,
            bytes,
            expires_at: now + ttl,
            last_used: now,
        },
    );
}

fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("image/jpeg");
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && (&bytes[8..12] == b"avif" || &bytes[8..12] == b"avis")
    {
        return Some("image/avif");
    }
    None
}

async fn resolve_public(host: &str, port: u16) -> Api<SocketAddr> {
    let clean_host = host.trim_matches(['[', ']']);
    let key = (clean_host.to_ascii_lowercase(), port);
    let now = Instant::now();
    let cache = DNS_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    if let Ok(map) = cache.lock() {
        if let Some((addr, ts)) = map.get(&key) {
            if now.duration_since(*ts) < DNS_TTL && public(addr.ip()) {
                return Ok(*addr);
            }
        }
    }
    let addr = tokio::net::lookup_host((clean_host, port))
        .await?
        .find(|v| public(v.ip()))
        .ok_or_else(|| bad("Invalid stream URL"))?;
    if let Ok(mut map) = cache.lock() {
        if map.len() >= 64 {
            map.retain(|_, (_, ts)| now.duration_since(*ts) < DNS_TTL);
            if map.len() >= 64 {
                map.clear();
            }
        }
        map.insert(key, (addr, now));
    }
    Ok(addr)
}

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
        .pool_max_idle_per_host(12)
        .tcp_nodelay(true)
        .build()?;
    if let Ok(mut map) = lock.lock() {
        if map.len() >= 48 {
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
        let port = url.port_or_known_default().unwrap();
        let addr = resolve_public(host, port).await?;
        let client = pinned_client(host, addr)?;
        let ua_val = h
            .get("x-ruztune-ua")
            .and_then(|v| v.to_str().ok())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(vk::UA);
        let mut req = client.get(url.clone()).header(header::USER_AGENT, ua_val);
        if let Some(range) = h.get(header::RANGE) {
            req = req.header(header::RANGE, range)
        }
        if let Some(ref_val) = h.get("x-ruztune-referer") {
            req = req.header(header::REFERER, ref_val);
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
    let inner = raw
        .strip_prefix("/api/vk/stream?")
        .or_else(|| raw.strip_prefix("/api/cover-proxy?"))
        .and_then(|q| {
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

fn parse_byte_range(h: &HeaderMap, total: u64) -> Option<(u64, u64)> {
    let raw = h.get(header::RANGE)?.to_str().ok()?.trim();
    let spec = raw.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (start_s, end_s) = spec.split_once('-')?;
    if total == 0 {
        return None;
    }
    if start_s.is_empty() {
        let suffix: u64 = end_s.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }
    let start: u64 = start_s.trim().parse().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_s.trim().is_empty() {
        total - 1
    } else {
        end_s.trim().parse::<u64>().ok()?.min(total - 1)
    };
    (start <= end).then_some((start, end))
}

fn parse_requested_range_bounds(h: &HeaderMap) -> Option<(u64, Option<u64>)> {
    let raw = h.get(header::RANGE)?.to_str().ok()?.trim();
    let spec = raw.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (start_s, end_s) = spec.split_once('-')?;
    let start: u64 = start_s.trim().parse().ok()?;
    let end = if end_s.trim().is_empty() {
        None
    } else {
        Some(end_s.trim().parse::<u64>().ok()?)
    };
    Some((start, end))
}

pub(crate) fn detect_audio_mime(
    url: &Url,
    upstream_mime: &str,
    hint: Option<&str>,
    first_bytes: &[u8],
) -> String {
    let up = upstream_mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if let Some(h) = hint.map(str::trim).filter(|s| !s.is_empty()) {
        if h.starts_with("audio/") || h.starts_with("video/") || h.contains("mpegurl") {
            return h.to_owned();
        }
    }
    if up.contains("mpegurl") {
        return "application/vnd.apple.mpegurl".into();
    }
    if up == "audio/mp3" || up == "audio/x-mp3" {
        return "audio/mpeg".into();
    }
    if up == "audio/x-m4a" || up == "audio/m4a" {
        return "audio/mp4".into();
    }
    if up.starts_with("audio/") || up.starts_with("video/") {
        return up;
    }
    // Sniff magic bytes (critical for Apple WebKit/AVFoundation when CDN returns application/octet-stream!)
    if first_bytes.starts_with(b"#EXTM3U") {
        return "application/vnd.apple.mpegurl".into();
    }
    if first_bytes.starts_with(b"ID3")
        || (first_bytes.len() >= 2 && first_bytes[0] == 0xFF && (first_bytes[1] & 0xE6) == 0xE2)
    {
        return "audio/mpeg".into();
    }
    if first_bytes.len() >= 8 && &first_bytes[4..8] == b"ftyp" {
        return "audio/mp4".into();
    }
    if first_bytes.len() >= 2 && first_bytes[0] == 0xFF && (first_bytes[1] & 0xF6) == 0xF0 {
        return "audio/aac".into();
    }
    if first_bytes.starts_with(b"OggS") {
        return "audio/ogg".into();
    }
    if first_bytes.starts_with(b"fLaC") {
        return "audio/flac".into();
    }
    if first_bytes.len() >= 12 && &first_bytes[0..4] == b"RIFF" && &first_bytes[8..12] == b"WAVE" {
        return "audio/wav".into();
    }
    let path_low = url.path().to_lowercase();
    if (first_bytes.len() >= 189 && first_bytes[0] == 0x47 && first_bytes[188] == 0x47)
        || (first_bytes.len() >= 4 && first_bytes[0] == 0x47 && path_low.ends_with(".ts"))
    {
        return "video/mp2t".into();
    }
    if path_low.ends_with(".m3u8") {
        return "application/vnd.apple.mpegurl".into();
    }
    if path_low.ends_with(".ts") {
        return "video/mp2t".into();
    }
    if path_low.ends_with(".m4a") || path_low.ends_with(".mp4") || path_low.ends_with(".m4s") {
        return "audio/mp4".into();
    }
    if path_low.ends_with(".aac") {
        return "audio/aac".into();
    }
    if path_low.ends_with(".mp3") {
        return "audio/mpeg".into();
    }
    if path_low.ends_with(".ogg") {
        return "audio/ogg".into();
    }
    if path_low.ends_with(".wav") {
        return "audio/wav".into();
    }
    if path_low.ends_with(".key") || first_bytes.len() == 16 {
        return "application/octet-stream".into();
    }
    "audio/mpeg".into()
}

fn cached_response(content_type: String, bytes: Vec<u8>, image: bool, h: &HeaderMap) -> Response {
    if !image {
        if let Some((start, end)) = parse_byte_range(h, bytes.len() as u64) {
            let slice = bytes[start as usize..=end as usize].to_vec();
            return Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_TYPE, content_type)
                .header(header::CONTENT_LENGTH, slice.len())
                .header(
                    header::CONTENT_RANGE,
                    format!("bytes {start}-{end}/{}", bytes.len()),
                )
                .header(header::ACCEPT_RANGES, "bytes")
                .body(Body::from(slice))
                .unwrap();
        }
    }
    let mut out = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_LENGTH, bytes.len())
        .header(header::CONTENT_TYPE, content_type);
    if image {
        out = out
            .header("x-content-type-options", "nosniff")
            .header(header::CACHE_CONTROL, "public, max-age=86400");
    } else {
        out = out.header(header::ACCEPT_RANGES, "bytes");
    }
    out.body(Body::from(bytes)).unwrap()
}

async fn proxy_with_mime(
    raw: &str,
    h: &HeaderMap,
    image: bool,
    mime_hint: Option<&str>,
) -> Api<Response> {
    let parsed = parse(raw)?;
    let cache_key = format!(
        "{}:{}",
        if image { "cover" } else { "media" },
        parsed.as_str()
    );
    if !cache_key.is_empty() {
        if let Some((ct, bytes)) = prefetch_get(&cache_key) {
            return Ok(cached_response(ct, bytes, image, h));
        }
    }
    let res = remote(parsed.clone(), h).await?;
    if image {
        let mime = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        let status = res.status();
        if !status.is_success() {
            return Err(bad("Not an image"));
        }
        let bytes = bounded_limit(res, PREFETCH_MAX_ENTRY).await?;
        let final_mime = if mime.starts_with("image/") && !mime.contains("svg") {
            mime
        } else if let Some(detected) = detect_image_mime(&bytes) {
            detected.to_owned()
        } else {
            return Err(bad("Not an image"));
        };
        prefetch_put(cache_key, final_mime.clone(), bytes.clone(), PREFETCH_COVER_TTL);
        return Ok(cached_response(final_mime, bytes, true, h));
    }
    let mime = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if mime.contains("mpegurl")
        || res.url().path().ends_with(".m3u8")
        || mime_hint.is_some_and(|m| m.contains("mpegurl"))
    {
        let base = res.url().clone();
        let body = bounded(res).await?;
        let text = String::from_utf8_lossy(&body);
        if text.trim_start().starts_with("#EXTM3U") {
            let rewritten = playlist(&text, &base);
            let ct = "application/vnd.apple.mpegurl".to_owned();
            prefetch_put(
                cache_key,
                ct.clone(),
                rewritten.as_bytes().to_vec(),
                PREFETCH_MEDIA_TTL,
            );
            return Ok(cached_response(ct, rewritten.into_bytes(), false, h));
        }
        let detected = detect_audio_mime(&base, &mime, mime_hint, &body);
        return Ok(cached_response(detected, body, false, h));
    }
    relay(res, false, h, mime_hint).await
}

async fn relay(
    res: reqwest::Response,
    image: bool,
    req_headers: &HeaderMap,
    mime_hint: Option<&str>,
) -> Api<Response> {
    let final_url = res.url().clone();
    let status = res.status();
    if !status.is_success() {
        return Err(Error(
            if status.is_client_error() {
                status
            } else {
                StatusCode::BAD_GATEWAY
            },
            format!("Upstream stream error ({})", status.as_u16()),
        ));
    }
    let upstream_mime = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if !image
        && !upstream_mime.contains("mpegurl")
        && (upstream_mime.starts_with("text/html") || upstream_mime.starts_with("application/json"))
    {
        return Err(bad("Upstream returned non-audio content"));
    }
    if image && (!upstream_mime.starts_with("image/") || upstream_mime.contains("svg")) {
        let bytes = bounded_limit(res, PREFETCH_MAX_ENTRY).await?;
        if let Some(detected) = detect_image_mime(&bytes) {
            return Ok(cached_response(detected.to_owned(), bytes, true, req_headers));
        }
        return Err(bad("Not an image"));
    }
    if !image && (upstream_mime.contains("mpegurl") || final_url.path().ends_with(".m3u8")) {
        let body = bounded(res).await?;
        return Ok((
            [(header::CONTENT_TYPE, "application/vnd.apple.mpegurl")],
            playlist(&String::from_utf8_lossy(&body), &final_url),
        )
            .into_response());
    }

    let content_len = res
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());
    let content_range = res.headers().get(header::CONTENT_RANGE).cloned();
    let accept_ranges = res.headers().get(header::ACCEPT_RANGES).cloned();

    // Peek first chunk to sniff exact audio MIME & handle Apple CoreMedia's 2-byte Range probe cleanly!
    let mut byte_stream = res.bytes_stream();
    let first_chunk = match byte_stream.next().await {
        Some(Ok(b)) => b,
        Some(Err(e)) => return Err(e.into()),
        None => axum::body::Bytes::new(),
    };
    if !image && first_chunk.is_empty() {
        return Err(bad("Empty audio stream"));
    }
    if !image
        && (first_chunk.starts_with(b"<!DOCTYPE")
            || first_chunk.starts_with(b"<html")
            || first_chunk.starts_with(b"<HTML"))
    {
        return Err(bad("Upstream returned HTML instead of audio"));
    }

    // If first chunk reveals an HLS playlist served without .m3u8 extension (e.g. SoundCloud), rewrite it!
    if !image && first_chunk.starts_with(b"#EXTM3U") {
        let mut full = first_chunk.to_vec();
        while let Some(chunk) = byte_stream.next().await {
            let chunk = chunk?;
            if full.len() + chunk.len() > 2 * 1024 * 1024 {
                break;
            }
            full.extend_from_slice(&chunk);
        }
        let rewritten = playlist(&String::from_utf8_lossy(&full), &final_url);
        return Ok(cached_response(
            "application/vnd.apple.mpegurl".into(),
            rewritten.into_bytes(),
            false,
            req_headers,
        ));
    }

    let resolved_mime = if image {
        upstream_mime
    } else {
        detect_audio_mime(&final_url, &upstream_mime, mime_hint, &first_chunk)
    };

    // Apple iOS/macOS CoreMedia sends `Range: bytes=0-1` first. If upstream ignored Range and sent 200 OK
    // with a known Content-Length, synthesize a clean 206 Partial Content for bytes 0..=end!
    if !image && status == StatusCode::OK && content_len.is_some() {
        if let Some((0, Some(req_end))) = parse_requested_range_bounds(req_headers) {
            if req_end <= 65535 && !first_chunk.is_empty() {
                let mut probe = first_chunk.to_vec();
                let need = (req_end as usize) + 1;
                while probe.len() < need {
                    match byte_stream.next().await {
                        Some(Ok(c)) => probe.extend_from_slice(&c),
                        _ => break,
                    }
                }
                let take = probe.len().min(need);
                probe.truncate(take);
                let end_idx = probe.len().saturating_sub(1) as u64;
                let total_str = content_len
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "*".to_owned());
                return Ok(Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_TYPE, resolved_mime)
                    .header(header::CONTENT_LENGTH, probe.len())
                    .header(
                        header::CONTENT_RANGE,
                        format!("bytes 0-{end_idx}/{total_str}"),
                    )
                    .header(header::ACCEPT_RANGES, "bytes")
                    .body(Body::from(probe))
                    .unwrap());
            }
        }
    }

    let mut out = Response::builder().status(status);
    if image {
        out = out
            .header("x-content-type-options", "nosniff")
            .header(header::CACHE_CONTROL, "public, max-age=86400");
    } else if resolved_mime != "application/vnd.apple.mpegurl" {
        out = out.header(
            header::ACCEPT_RANGES,
            accept_ranges
                .as_ref()
                .and_then(|v| v.to_str().ok())
                .unwrap_or("bytes"),
        );
    }
    if let Some(cl) = content_len {
        out = out.header(header::CONTENT_LENGTH, cl);
    }
    if let Some(cr) = content_range {
        out = out.header(header::CONTENT_RANGE, cr);
    }
    let chained = futures_util::stream::once(async move { Ok::<_, reqwest::Error>(first_chunk) })
        .chain(byte_stream);
    Ok(out
        .header(header::CONTENT_TYPE, resolved_mime)
        .body(Body::from_stream(chained))
        .unwrap())
}

pub(crate) async fn proxy_url(raw: &str, h: &HeaderMap, image: bool) -> Api<Response> {
    proxy_with_mime(raw, h, image, None).await
}

pub(crate) async fn proxy_url_with_mime(
    raw: &str,
    h: &HeaderMap,
    image: bool,
    mime_hint: Option<&str>,
) -> Api<Response> {
    proxy_with_mime(raw, h, image, mime_hint).await
}

pub(crate) async fn fetch_remote_url(raw: &str, h: &HeaderMap) -> Api<reqwest::Response> {
    remote(parse(raw)?, h).await
}

pub(crate) async fn read_bounded(res: reqwest::Response) -> Api<Vec<u8>> {
    bounded(res).await
}

pub(crate) async fn fetch_download_url(raw: &str) -> Api<Vec<u8>> {
    fetch_download_bytes(raw).await
}

pub async fn stream(uri: Uri, headers: HeaderMap, Query(src): Query<Source>) -> Api<Response> {
    proxy_with_mime(&src.url, &headers, uri.path() == "/api/cover-proxy", None).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefetchReq {
    #[serde(default)]
    url: String,
    #[serde(default)]
    cover: String,
}

async fn prefetch_cover_once(raw: String) {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || (trimmed.starts_with('/') && !trimmed.starts_with("/api/cover-proxy?"))
    {
        return;
    }
    let Ok(parsed) = parse(trimmed) else { return };
    let key = format!("cover:{}", parsed.as_str());
    if prefetch_get(&key).is_some() {
        return;
    }
    let Ok(res) = remote(parsed, &HeaderMap::new()).await else {
        return;
    };
    if !res.status().is_success() {
        return;
    }
    let mime = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    let Ok(bytes) = bounded_limit(res, 2 * 1024 * 1024).await else {
        return;
    };
    let final_mime = if mime.starts_with("image/") && !mime.contains("svg") {
        mime
    } else if let Some(detected) = detect_image_mime(&bytes) {
        detected.to_owned()
    } else {
        return;
    };
    prefetch_put(key, final_mime, bytes, PREFETCH_COVER_TTL);
}

async fn prefetch_one_media_url(url: Url, max_bytes: usize) {
    let key = format!("media:{}", url.as_str());
    if prefetch_get(&key).is_some() {
        return;
    }
    let Ok(res) = remote(url, &HeaderMap::new()).await else {
        return;
    };
    if !res.status().is_success() {
        return;
    }
    let final_url = res.url().clone();
    let mime = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if let Ok(bytes) = bounded_limit(res, max_bytes).await {
        let ct = detect_audio_mime(&final_url, &mime, None, &bytes);
        prefetch_put(key, ct, bytes, PREFETCH_MEDIA_TTL);
    }
}

async fn prefetch_audio_once(raw: String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with("/music/") {
        return;
    }
    let Ok(parsed) = parse(trimmed) else { return };
    let key = format!("media:{}", parsed.as_str());
    if prefetch_get(&key).is_some() {
        return;
    }
    let is_likely_hls = parsed.path().ends_with(".m3u8");
    let mut headers = HeaderMap::new();
    if !is_likely_hls {
        headers.insert(header::RANGE, "bytes=0-131071".parse().unwrap());
    }
    let Ok(res) = remote(parsed.clone(), &headers).await else {
        return;
    };
    if !res.status().is_success() {
        return;
    }
    let mime = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    let final_url = res.url().clone();
    if !(mime.contains("mpegurl") || final_url.path().ends_with(".m3u8")) {
        // Consume tiny initial range to keep TLS/TCP connection pooled & DNS warm.
        let _ = bounded_limit(res, 256 * 1024).await;
        return;
    }
    let Ok(raw_body) = bounded_limit(res, 512 * 1024).await else {
        return;
    };
    let text = String::from_utf8_lossy(&raw_body).into_owned();
    let rewritten = playlist(&text, &final_url);
    let m3u8_ct = "application/vnd.apple.mpegurl".to_owned();
    prefetch_put(key, m3u8_ct.clone(), rewritten.as_bytes().to_vec(), PREFETCH_MEDIA_TTL);
    if final_url.as_str() != parsed.as_str() {
        prefetch_put(
            format!("media:{}", final_url.as_str()),
            m3u8_ct.clone(),
            rewritten.as_bytes().to_vec(),
            PREFETCH_MEDIA_TTL,
        );
    }

    // If master playlist, follow the best variant playlist and cache it too.
    let mut active_text = text;
    let mut active_base = final_url;
    let mut variants: Vec<(u64, Url)> = Vec::new();
    let mut pending_bw: Option<u64> = None;
    for raw_line in active_text.lines() {
        let line = raw_line.trim();
        if line.starts_with("#EXT-X-STREAM-INF:") {
            let attrs = parse_m3u8_attrs(line);
            pending_bw = Some(attrs.get("BANDWIDTH").and_then(|v| v.parse().ok()).unwrap_or(0));
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(bw) = pending_bw.take() {
            if let Ok(u) = active_base.join(line) {
                variants.push((bw, u));
            }
        }
    }
    if let Some((_, best_url)) = variants.into_iter().max_by_key(|(bw, _)| *bw) {
        if let Ok(vres) = remote(best_url.clone(), &HeaderMap::new()).await {
            if vres.status().is_success() {
                let vbase = vres.url().clone();
                if let Ok(vbytes) = bounded_limit(vres, 512 * 1024).await {
                    let vtext = String::from_utf8_lossy(&vbytes).into_owned();
                    let vrewritten = playlist(&vtext, &vbase);
                    prefetch_put(
                        format!("media:{}", best_url.as_str()),
                        m3u8_ct,
                        vrewritten.as_bytes().to_vec(),
                        PREFETCH_MEDIA_TTL,
                    );
                    active_text = vtext;
                    active_base = vbase;
                }
            }
        }
    }

    // Extract AES-128 key URI + first 2 audio segments and warm them in parallel!
    let mut key_url: Option<Url> = None;
    let mut seg_urls: Vec<Url> = Vec::new();
    for raw_line in active_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if key_url.is_none() && line.starts_with("#EXT-X-KEY:") {
            let attrs = parse_m3u8_attrs(line);
            if let Some(uri) = attrs.get("URI") {
                if let Ok(u) = active_base.join(uri) {
                    key_url = Some(u);
                }
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Ok(u) = active_base.join(line) {
            seg_urls.push(u);
            if seg_urls.len() >= 2 {
                break;
            }
        }
    }
    let key_fut = async {
        if let Some(ku) = key_url {
            prefetch_one_media_url(ku, 4096).await;
        }
    };
    let seg0_fut = async {
        if let Some(u) = seg_urls.first().cloned() {
            prefetch_one_media_url(u, 1_500_000).await;
        }
    };
    let seg1_fut = async {
        if let Some(u) = seg_urls.get(1).cloned() {
            prefetch_one_media_url(u, 1_500_000).await;
        }
    };
    tokio::join!(key_fut, seg0_fut, seg1_fut);
}

pub async fn prefetch(Json(req): Json<PrefetchReq>) -> Api {
    let dedup_key = format!("{}|{}", req.url.trim(), req.cover.trim());
    if dedup_key == "|" {
        return Ok(Json(json!({ "ok": true })));
    }
    let inflight = PREFETCH_INFLIGHT.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let now = Instant::now();
    let should_spawn = if let Ok(mut map) = inflight.lock() {
        map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(12));
        if map.contains_key(&dedup_key) {
            false
        } else {
            map.insert(dedup_key, now);
            true
        }
    } else {
        true
    };
    if should_spawn {
        tokio::spawn(async move {
            tokio::join!(
                prefetch_audio_once(req.url),
                prefetch_cover_once(req.cover)
            );
        });
    }
    Ok(Json(json!({ "ok": true })))
}

async fn bounded_limit(res: reqwest::Response, max_bytes: usize) -> Api<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut stream = res.error_for_status()?.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        if bytes.len() + chunk.len() > max_bytes {
            return Err(bad("Недопустимый размер файла"));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

async fn bounded(res: reqwest::Response) -> Api<Vec<u8>> {
    bounded_limit(res, library::MAX).await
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

fn extract_query_param(raw: &str, prefix: &str, param: &str) -> Option<String> {
    let q = raw.strip_prefix(prefix)?;
    url::form_urlencoded::parse(q.as_bytes())
        .find(|(k, _)| k == param)
        .map(|(_, v)| v.into_owned())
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
    } else if let Some(ym_id) = extract_query_param(&src.url, "/api/yandex/stream?", "id") {
        let artist = extract_query_param(&src.url, "/api/yandex/stream?", "artist").unwrap_or_default();
        let title = extract_query_param(&src.url, "/api/yandex/stream?", "title").unwrap_or_default();
        let dur: u64 = extract_query_param(&src.url, "/api/yandex/stream?", "duration")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let bytes =
            providers::yandex::fetch_download_bytes(&a, &ym_id, &artist, &title, dur).await?;
        let ct = if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
            "audio/mp4"
        } else {
            "audio/mpeg"
        };
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, ct)
            .header(header::CONTENT_LENGTH, bytes.len())
            .header("x-content-type-options", "nosniff")
            .body(Body::from(bytes))
            .unwrap()
    } else if let Some(sc_id) = extract_query_param(&src.url, "/api/soundcloud/stream?", "id") {
        let artist = extract_query_param(&src.url, "/api/soundcloud/stream?", "artist").unwrap_or_default();
        let title = extract_query_param(&src.url, "/api/soundcloud/stream?", "title").unwrap_or_default();
        let dur: u64 = extract_query_param(&src.url, "/api/soundcloud/stream?", "duration")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let bytes = providers::soundcloud::fetch_download_bytes(&a, &sc_id, &artist, &title, dur).await?;
        let ct = if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
            "audio/mp4"
        } else {
            "audio/mpeg"
        };
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, ct)
            .header(header::CONTENT_LENGTH, bytes.len())
            .header("x-content-type-options", "nosniff")
            .body(Body::from(bytes))
            .unwrap()
    } else if let Some(yt_id) = extract_query_param(&src.url, "/api/youtube/stream?", "id") {
        let artist = extract_query_param(&src.url, "/api/youtube/stream?", "artist").unwrap_or_default();
        let title = extract_query_param(&src.url, "/api/youtube/stream?", "title").unwrap_or_default();
        let dur: u64 = extract_query_param(&src.url, "/api/youtube/stream?", "duration")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let (bytes, ct) =
            providers::youtube::fetch_download_bytes(&a, &yt_id, &artist, &title, dur).await?;
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, ct)
            .header(header::CONTENT_LENGTH, bytes.len())
            .header("x-content-type-options", "nosniff")
            .body(Body::from(bytes))
            .unwrap()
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
                relay(res, false, &HeaderMap::new(), None).await?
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
    } else if let Some(ym_id) = extract_query_param(&src.url, "/api/yandex/stream?", "id") {
        let artist = extract_query_param(&src.url, "/api/yandex/stream?", "artist").unwrap_or_default();
        let title = extract_query_param(&src.url, "/api/yandex/stream?", "title").unwrap_or_default();
        let dur: u64 = extract_query_param(&src.url, "/api/yandex/stream?", "duration")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        providers::yandex::fetch_download_bytes(&a, &ym_id, &artist, &title, dur).await?
    } else if let Some(sc_id) = extract_query_param(&src.url, "/api/soundcloud/stream?", "id") {
        let artist = extract_query_param(&src.url, "/api/soundcloud/stream?", "artist").unwrap_or_default();
        let title = extract_query_param(&src.url, "/api/soundcloud/stream?", "title").unwrap_or_default();
        let dur: u64 = extract_query_param(&src.url, "/api/soundcloud/stream?", "duration")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        providers::soundcloud::fetch_download_bytes(&a, &sc_id, &artist, &title, dur).await?
    } else if let Some(yt_id) = extract_query_param(&src.url, "/api/youtube/stream?", "id") {
        let artist = extract_query_param(&src.url, "/api/youtube/stream?", "artist").unwrap_or_default();
        let title = extract_query_param(&src.url, "/api/youtube/stream?", "title").unwrap_or_default();
        let dur: u64 = extract_query_param(&src.url, "/api/youtube/stream?", "duration")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        providers::youtube::fetch_download_bytes(&a, &yt_id, &artist, &title, dur)
            .await?
            .0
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
        let empty = HeaderMap::new();
        let response = axum::http::Response::builder()
            .status(206)
            .header(header::CONTENT_RANGE, "bytes 3-5/10")
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_TYPE, "audio/mpeg")
            .body("345")
            .unwrap();
        let out = relay(response.into(), false, &empty, None).await.unwrap();
        assert_eq!(out.status(), 206);
        assert_eq!(out.headers()[header::CONTENT_RANGE], "bytes 3-5/10");
        assert_eq!(
            axum::body::to_bytes(out.into_body(), 3).await.unwrap(),
            "345"
        );
        // Apple CoreMedia Range: bytes=0-1 probe on upstream 200 OK octet-stream MP3 -> 206 + audio/mpeg!
        let mut range_hdr = HeaderMap::new();
        range_hdr.insert(header::RANGE, "bytes=0-1".parse().unwrap());
        let mp3_200 = axum::http::Response::builder()
            .status(200)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::CONTENT_LENGTH, "10")
            .body("ID3xxxxxxx")
            .unwrap();
        let probed = relay(mp3_200.into(), false, &range_hdr, None).await.unwrap();
        assert_eq!(probed.status(), 206);
        assert_eq!(probed.headers()[header::CONTENT_TYPE], "audio/mpeg");
        assert_eq!(probed.headers()[header::CONTENT_RANGE], "bytes 0-1/10");
        assert_eq!(probed.headers()[header::ACCEPT_RANGES], "bytes");
        assert_eq!(
            axum::body::to_bytes(probed.into_body(), 4).await.unwrap(),
            "ID"
        );

        let image = axum::http::Response::builder()
            .header(header::CONTENT_TYPE, "image/png")
            .body("data")
            .unwrap();
        let out = relay(image.into(), true, &empty, None).await.unwrap();
        assert_eq!(
            out.headers()[header::CACHE_CONTROL],
            "public, max-age=86400"
        );
        assert!(relay(axum::http::Response::new("html").into(), true, &empty, None)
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

    #[test]
    fn image_magic_and_prefetch_cache() {
        assert_eq!(detect_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(
            detect_image_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            Some("image/png")
        );
        assert_eq!(detect_image_mime(b"RIFF1234WEBP"), Some("image/webp"));
        assert_eq!(detect_image_mime(b"<html>nope</html>"), None);

        prefetch_put(
            "test:key".into(),
            "image/jpeg".into(),
            vec![0xFF, 0xD8, 0xFF, 0xE0],
            Duration::from_secs(30),
        );
        let hit = prefetch_get("test:key").unwrap();
        assert_eq!(hit.0, "image/jpeg");
        assert_eq!(hit.1, vec![0xFF, 0xD8, 0xFF, 0xE0]);
    }
}
