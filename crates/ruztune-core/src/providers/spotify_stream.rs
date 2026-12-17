use super::super::*;
use librespot_audio::{AudioDecrypt, AudioFile};
use librespot_core::{
    authentication::Credentials, config::SessionConfig, session::Session, SpotifyUri,
};
use librespot_metadata::{audio::AudioFileFormat, Metadata, Track as SpMetaTrack};
use std::io::{self, Read, Seek, SeekFrom};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::DecoderOptions,
    errors::Error as SymError,
    formats::FormatOptions,
    io::{MediaSourceStream, ReadOnlySource},
    meta::MetadataOptions,
    probe::Hint,
};

struct SyncReader<R>(std::sync::Mutex<R>);

impl<R: Read> Read for SyncReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0
            .lock()
            .map_err(|_| io::Error::other("lock poisoned"))?
            .read(buf)
    }
}

fn wav_header_streaming(sample_rate: u32, channels: u16) -> [u8; 44] {
    let byte_rate = sample_rate * (channels as u32) * 2;
    let block_align = channels * 2;
    let data_size: u32 = 0x7FFF_F000;
    let riff_size: u32 = data_size + 36;
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&riff_size.to_le_bytes());
    h[8..12].copy_from_slice(b"WAVE");
    h[12..16].copy_from_slice(b"fmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&channels.to_le_bytes());
    h[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    h[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    h[32..34].copy_from_slice(&block_align.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes()); // 16-bit
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_size.to_le_bytes());
    h
}

pub(crate) async fn get_or_connect_session(a: &App, access_token: &str) -> Result<Session, String> {
    let mut guard = a.sp_session.lock().await;
    if let Some(existing) = guard.as_ref() {
        if !existing.is_invalid() {
            return Ok(existing.clone());
        }
    }
    let session = Session::new(SessionConfig::default(), None);
    session
        .connect(Credentials::with_access_token(access_token), false)
        .await
        .map_err(|e| format!("Spotify session error: {e}"))?;
    *guard = Some(session.clone());
    Ok(session)
}

async fn open_premium_decrypted(
    a: &App,
    access_token: &str,
    track_id: &str,
) -> Result<AudioDecrypt<AudioFile>, String> {
    let session = get_or_connect_session(a, access_token).await?;
    let uri = SpotifyUri::from_uri(&format!("spotify:track:{track_id}"))
        .map_err(|e| format!("Invalid Spotify URI: {e}"))?;
    let mut meta = SpMetaTrack::get(&session, &uri)
        .await
        .map_err(|e| format!("Spotify metadata error: {e}"))?;

    let preferred = [
        AudioFileFormat::OGG_VORBIS_320,
        AudioFileFormat::OGG_VORBIS_160,
        AudioFileFormat::OGG_VORBIS_96,
    ];
    let pick_file = |t: &SpMetaTrack| {
        preferred
            .iter()
            .find_map(|fmt| t.files.get(fmt).copied())
    };

    let mut chosen = pick_file(&meta);
    let mut chosen_uri = meta.id.clone();
    if chosen.is_none() {
        for alt_uri in meta.alternatives.iter().take(4) {
            if let Ok(alt) = SpMetaTrack::get(&session, alt_uri).await {
                if let Some(fid) = pick_file(&alt) {
                    chosen = Some(fid);
                    chosen_uri = alt.id.clone();
                    meta = alt;
                    break;
                }
            }
        }
    }
    let _ = &meta;
    let file_id = chosen.ok_or_else(|| "No playable Ogg Vorbis file in Spotify".to_owned())?;
    let SpotifyUri::Track { id: sp_id } = chosen_uri else {
        return Err("Not a Spotify track URI".into());
    };
    let key = session
        .audio_key()
        .request(sp_id, file_id)
        .await
        .map_err(|e| format!("Spotify audio key error: {e}"))?;
    let encrypted = AudioFile::open(&session, file_id, 40 * 1024)
        .await
        .map_err(|e| format!("Spotify audio open error: {e}"))?;
    let mut decrypted = AudioDecrypt::new(Some(key), encrypted);
    // Spotify Vorbis files start with a 167-byte (0xA7) custom Spotify header before "OggS".
    let _ = decrypted.seek(SeekFrom::Start(0xA7));
    Ok(decrypted)
}

fn stream_premium_ogg(mut decrypted: AudioDecrypt<AudioFile>) -> Response {
    let (tx, rx) = mpsc::channel::<Result<axum::body::Bytes, io::Error>>(16);
    tokio::task::spawn_blocking(move || {
        let mut buf = vec![0u8; 32 * 1024];
        loop {
            match decrypted.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let chunk = axum::body::Bytes::copy_from_slice(&buf[..n]);
                    if tx.blocking_send(Ok(chunk)).is_err() {
                        break;
                    }
                }
                Err(e) => {
                    let _ = tx.blocking_send(Err(e));
                    break;
                }
            }
        }
    });
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "audio/ogg")
        .header("x-content-type-options", "nosniff")
        .header("x-ruztune-playback-via", "spotify")
        .body(Body::from_stream(stream))
        .unwrap()
}

fn stream_premium_wav(decrypted: AudioDecrypt<AudioFile>) -> Response {
    let (tx, rx) = mpsc::channel::<Result<axum::body::Bytes, io::Error>>(16);
    tokio::task::spawn_blocking(move || {
        let src = ReadOnlySource::new(SyncReader(std::sync::Mutex::new(decrypted)));
        let mss = MediaSourceStream::new(Box::new(src), Default::default());
        let mut hint = Hint::new();
        hint.with_extension("ogg");
        let Ok(probed) = symphonia::default::get_probe().format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        ) else {
            return;
        };
        let mut format = probed.format;
        let Some(track) = format.default_track() else {
            return;
        };
        let track_id = track.id;
        let Ok(mut decoder) =
            symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())
        else {
            return;
        };
        let mut header_sent = false;
        let mut sample_buf: Option<SampleBuffer<i16>> = None;
        loop {
            let packet = match format.next_packet() {
                Ok(p) => p,
                Err(SymError::IoError(_)) => break,
                Err(SymError::ResetRequired) => break,
                Err(_) => continue,
            };
            if packet.track_id() != track_id {
                continue;
            }
            let Ok(decoded) = decoder.decode(&packet) else {
                continue;
            };
            if !header_sent {
                let spec = *decoded.spec();
                let ch = spec.channels.count().clamp(1, 2) as u16;
                let hdr = wav_header_streaming(spec.rate, ch);
                if tx
                    .blocking_send(Ok(axum::body::Bytes::copy_from_slice(&hdr)))
                    .is_err()
                {
                    break;
                }
                header_sent = true;
            }
            let sb = sample_buf.get_or_insert_with(|| {
                SampleBuffer::<i16>::new(decoded.capacity() as u64, *decoded.spec())
            });
            sb.copy_interleaved_ref(decoded);
            let samples = sb.samples();
            let mut pcm = Vec::with_capacity(samples.len() * 2);
            for &s in samples {
                pcm.extend_from_slice(&s.to_le_bytes());
            }
            if tx.blocking_send(Ok(axum::body::Bytes::from(pcm))).is_err() {
                break;
            }
        }
    });
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "audio/wav")
        .header("x-content-type-options", "nosniff")
        .header("x-ruztune-playback-via", "spotify")
        .body(Body::from_stream(stream))
        .unwrap()
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct SpStreamQuery {
    pub id: String,
    pub artist: String,
    pub title: String,
    pub duration: u64,
    pub preview: String,
    pub fmt: String,
}

pub async fn stream(
    State(a): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<SpStreamQuery>,
) -> Api<Response> {
    // 1. Direct native Spotify streaming for Premium accounts
    if let Ok((tok, product)) = super::spotify::get_valid_access_token(&a).await {
        if product == "premium" && !q.id.trim().is_empty() {
            // Answer Apple CoreMedia's `Range: bytes=0-1` probe on WAV streams immediately
            if q.fmt == "wav" {
                if let Some(r) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
                    if r.trim() == "bytes=0-1" {
                        return Ok(Response::builder()
                            .status(StatusCode::PARTIAL_CONTENT)
                            .header(header::CONTENT_TYPE, "audio/wav")
                            .header(header::CONTENT_LENGTH, 2)
                            .header(header::CONTENT_RANGE, "bytes 0-1/2147479595")
                            .header(header::ACCEPT_RANGES, "bytes")
                            .header("x-ruztune-playback-via", "spotify")
                            .body(Body::from(&b"RI"[..]))
                            .unwrap());
                    }
                }
            }
            if let Ok(decrypted) = open_premium_decrypted(&a, &tok, q.id.trim()).await {
                return Ok(if q.fmt == "wav" {
                    stream_premium_wav(decrypted)
                } else {
                    stream_premium_ogg(decrypted)
                });
            }
        }
    }

    // 2. Smart Mode for Spotify Free (or fallback): transparently play full track from VK / Yandex / SoundCloud!
    if let Some((via, matched)) =
        super::resolve_cross_source(&a, &q.artist, &q.title, q.duration, "spotify").await
    {
        let mut resp = match via.as_str() {
            "vk" => {
                let raw = matched["rawUrl"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| matched["url"].as_str())
                    .unwrap_or("");
                media::proxy_url(raw, &headers, false).await?
            }
            "yandex" => {
                let tid = matched["nativeId"].as_str().unwrap_or("").to_owned();
                super::yandex::stream(
                    State(a.clone()),
                    headers.clone(),
                    Query(super::yandex::YandexStreamQuery { id: tid }),
                )
                .await?
            }
            "soundcloud" => {
                let tid = matched["nativeId"].as_str().unwrap_or("").to_owned();
                super::soundcloud::stream(
                    State(a.clone()),
                    headers.clone(),
                    Query(super::soundcloud::ScStreamQuery { id: tid }),
                )
                .await?
            }
            _ => return Err(bad("Не удалось подобрать источник для трека Spotify")),
        };
        if let Ok(hv) = via.parse() {
            resp.headers_mut().insert("x-ruztune-playback-via", hv);
        }
        return Ok(resp);
    }

    // 3. Final fallback: official 30-second Spotify preview if available
    if q.preview.starts_with("https://") {
        let mut resp = media::proxy_url(&q.preview, &headers, false).await?;
        resp.headers_mut()
            .insert("x-ruztune-playback-via", "spotify-preview".parse().unwrap());
        return Ok(resp);
    }

    Err(bad(
        "Для воспроизведения этого трека нужен Spotify Premium или подключённый VK / Яндекс / SoundCloud",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_wav_header() {
        let h = wav_header_streaming(44100, 2);
        assert_eq!(&h[0..4], b"RIFF");
        assert_eq!(&h[8..12], b"WAVE");
        assert_eq!(&h[12..16], b"fmt ");
        assert_eq!(&h[36..40], b"data");
    }
}
