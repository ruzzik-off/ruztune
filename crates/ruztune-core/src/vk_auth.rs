//! Native VK Music / VK Android authentication:
//! 1. Official QR-code / VK app confirmation (`auth.getAnonymToken` -> `auth.getAuthCode` -> `auth.checkAuthCode`)
//!    with instant post-code confirmation (`auth.validateAuthCode` + immediate token polling).
//! 2. Automatic offline `exchange_token` renewal (`auth.getExchangeToken` + `auth.refreshTokens`) so sessions
//!    stay signed in smoothly without repeated logins or suspicious-login warnings.

use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub const VK_CLIENT_ID: &str = "2274003";
pub const VK_CLIENT_SECRET: &str = "hHbZxrka2uZ6jB1inYsH";
pub const VK_API_BASE: &str = "https://api.vk.ru/method/";
pub const VK_OAUTH_TOKEN_URL: &str = "https://oauth.vk.ru/token";
pub const MOBILE_UA: &str =
    "VKAndroidApp/8.190-70000 (Android 15; SDK 35; arm64-v8a; VK; ru)";
pub const LEGACY_UA: &str =
    "KateMobileAndroid/56 lite-460 (Android 4.4.2; SDK 19; x86; unknown Android SDK built for x86; en)";
const AUTH_API_V: &str = "5.199";
const QR_API_V: &str = "5.126";
const MAX_QR_LIFETIME: u64 = 360;
const MIN_QR_LIFETIME: u64 = 240;
const MAX_TOKEN_LEN: usize = 4096;

#[derive(Clone)]
pub struct QrSession {
    pub anonymous_token: String,
    pub auth_hash: String,
    pub auth_url: String,
    pub expires_at: Instant,
}

pub fn valid_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= MAX_TOKEN_LEN
        && token.bytes().all(|b| b.is_ascii_graphic())
}

pub fn valid_vk_url(value: &str) -> bool {
    if value.len() > 4096 {
        return false;
    }
    Url::parse(value).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.port_or_known_default() == Some(443)
            && u.host_str().is_some_and(|h| {
                matches!(
                    h,
                    "qr.vk.ru" | "id.vk.ru" | "vk.ru" | "qr.vk.com" | "id.vk.com" | "vk.com"
                )
            })
    })
}

pub fn valid_auth_url(value: &str) -> bool {
    if valid_vk_url(value) {
        return true;
    }
    if value.len() > 4096 {
        return false;
    }
    Url::parse(value).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.port_or_known_default() == Some(443)
            && u.host_str().is_some_and(|h| {
                matches!(
                    h,
                    "ya.ru"
                        | "oauth.yandex.ru"
                        | "passport.yandex.ru"
                        | "id.yandex.ru"
                        | "music.yandex.ru"
                        | "accounts.spotify.com"
                        | "soundcloud.com"
                        | "secure.soundcloud.com"
                        | "music.youtube.com"
                        | "youtube.com"
                        | "accounts.google.com"
                        | "ruzzik-off.github.io"
                        | "github.com"
                )
            })
    })
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn qr_lifetime(expires: u64, now: u64) -> u64 {
    // VK's `expires_in` is a Unix timestamp relative to VK's server clock.
    // Never let local device clock skew expire a valid QR code early:
    // keep a generous local floor (MIN_QR_LIFETIME) and trust VK's `status == 4` response.
    let secs = if expires > now {
        expires - now
    } else if expires <= MAX_QR_LIFETIME {
        expires
    } else {
        MIN_QR_LIFETIME
    };
    secs.clamp(MIN_QR_LIFETIME, MAX_QR_LIFETIME)
}

pub fn normalize_code(raw: &str, min_len: usize, max_len: usize) -> Option<String> {
    if raw.len() > 64 {
        return None;
    }
    let clean: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    ((min_len..=max_len).contains(&clean.len()) && clean.bytes().all(|b| b.is_ascii_digit()))
        .then_some(clean)
}

async fn ensure_device_id(a: &App) -> String {
    let existing = {
        let s = a.state.lock().await;
        s["vkDeviceId"].as_str().unwrap_or("").trim().to_owned()
    };
    if existing.len() >= 12 && existing.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return existing;
    }
    let id = uuid::Uuid::new_v4().simple().to_string()[..16].to_owned();
    let _ = a.update(|s| s["vkDeviceId"] = json!(id)).await;
    id
}

async fn post_vk_api(
    a: &App,
    method: &str,
    version: &str,
    form: &[(&str, &str)],
) -> Api<Value> {
    let res = a
        .client
        .post(format!("{VK_API_BASE}{method}"))
        .query(&[("v", version), ("client_id", VK_CLIENT_ID)])
        .header(header::USER_AGENT, MOBILE_UA)
        .form(form)
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    if let Some(err) = res.get("error") {
        let code = err["error_code"].as_i64().unwrap_or(0);
        let msg = err["error_msg"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("Ошибка VK ID");
        return Err(bad(&format!("{msg} (код {code})")));
    }
    res.get("response")
        .cloned()
        .ok_or_else(|| bad("Некорректный ответ сервера VK"))
}

pub fn parse_exchange_token(response: &Value, owner_id: i64) -> Option<String> {
    let direct = response.get("exchange_token").and_then(Value::as_str);
    let by_owner = response
        .get("users_exchange_tokens")
        .and_then(Value::as_object)
        .and_then(|map| {
            map.get(&owner_id.to_string())
                .or_else(|| map.values().next())
                .and_then(Value::as_str)
        });
    direct
        .or(by_owner)
        .filter(|t| valid_token(t))
        .map(str::to_owned)
}

pub async fn fetch_exchange_token(a: &App, access_token: &str, owner_id: i64) -> Option<String> {
    if owner_id <= 0 || !valid_token(access_token) {
        return None;
    }
    let response = post_vk_api(
        a,
        "auth.getExchangeToken",
        AUTH_API_V,
        &[("access_token", access_token)],
    )
    .await
    .ok()?;
    parse_exchange_token(&response, owner_id)
}

pub fn parse_refresh_response(
    response: &Value,
    expected_owner: i64,
    prev_exchange: &str,
) -> Option<(String, String)> {
    let entry = response
        .get("success")
        .and_then(Value::as_array)?
        .iter()
        .find(|item| {
            item.get("user_id")
                .and_then(|id| id.as_i64().or_else(|| id.as_str()?.parse().ok()))
                == Some(expected_owner)
        })?;
    let access_token = entry
        .pointer("/access_token/token")
        .or_else(|| entry.get("access_token"))
        .and_then(Value::as_str)
        .filter(|t| valid_token(t))?
        .to_owned();
    let next_exchange = entry
        .get("exchange_token")
        .and_then(Value::as_str)
        .filter(|t| valid_token(t))
        .unwrap_or(prev_exchange)
        .to_owned();
    Some((access_token, next_exchange))
}

/// Silently renews an expired VK Mobile `access_token` using saved `vkExchangeToken`.
pub async fn refresh_session(a: &App) -> Option<String> {
    let (exchange, owner_id) = {
        let s = a.state.lock().await;
        (
            s["vkExchangeToken"].as_str().unwrap_or("").to_owned(),
            s["vkUserId"].as_i64().unwrap_or(0),
        )
    };
    if owner_id <= 0 || !valid_token(&exchange) {
        return None;
    }
    let response = post_vk_api(
        a,
        "auth.refreshTokens",
        AUTH_API_V,
        &[
            ("client_id", VK_CLIENT_ID),
            ("client_secret", VK_CLIENT_SECRET),
            ("exchange_tokens", &exchange),
            ("scope", "all"),
            ("initiator", "expired_token"),
        ],
    )
    .await
    .ok()?;
    let (new_access, new_exchange) = parse_refresh_response(&response, owner_id, &exchange)?;
    let _ = a
        .update(|s| {
            s["vkToken"] = json!(new_access);
            s["vkExchangeToken"] = json!(new_exchange);
            s["vkAuthKind"] = json!("mobile");
        })
        .await;
    Some(new_access)
}

async fn save_mobile_session(a: &App, token: &str, user_id: i64) -> bool {
    let exchange = fetch_exchange_token(a, token, user_id).await;
    let has_exchange = exchange.is_some();
    let _ = a
        .update(|s| {
            s["vkToken"] = json!(token);
            s["vkUserId"] = json!(user_id);
            s["vkAuthKind"] = json!("mobile");
            if let Some(ref ex) = exchange {
                s["vkExchangeToken"] = json!(ex);
            }
        })
        .await;
    has_exchange
}

// ===== 1. Native QR / Official VK App Confirmation Flow =====

pub async fn qr_start(State(a): State<Shared>) -> Api {
    let anon = post_vk_api(
        &a,
        "auth.getAnonymToken",
        AUTH_API_V,
        &[
            ("client_id", VK_CLIENT_ID),
            ("client_secret", VK_CLIENT_SECRET),
        ],
    )
    .await?;
    let anonymous_token = anon["token"]
        .as_str()
        .filter(|t| valid_token(t))
        .ok_or_else(|| bad("VK не выдал временную сессию авторизации"))?
        .to_owned();

    let qr = post_vk_api(
        &a,
        "auth.getAuthCode",
        QR_API_V,
        &[
            ("device_name", "RuzTune"),
            ("auth_code_flow", "0"),
            ("force_regenerate", "1"),
            ("anonymous_token", &anonymous_token),
        ],
    )
    .await?;

    let auth_url = qr["auth_url"]
        .as_str()
        .filter(|u| valid_vk_url(u))
        .ok_or_else(|| bad("VK вернул некорректную ссылку QR-входа"))?
        .to_owned();
    let auth_hash = qr["auth_hash"]
        .as_str()
        .filter(|h| !h.is_empty() && h.len() <= 512)
        .ok_or_else(|| bad("VK не вернул идентификатор QR-сессии"))?
        .to_owned();
    let expires_raw = qr["expires_in"].as_u64().unwrap_or(MIN_QR_LIFETIME);
    let expires_in = qr_lifetime(expires_raw, now_unix());

    *a.qr_auth.lock().await = Some(QrSession {
        anonymous_token,
        auth_hash,
        auth_url: auth_url.clone(),
        expires_at: Instant::now() + Duration::from_secs(expires_in),
    });

    Ok(Json(json!({
        "ok": true,
        "authUrl": auth_url,
        "expiresIn": expires_in
    })))
}

pub async fn qr_open_window(State(a): State<Shared>) -> Api {
    let url = {
        a.qr_auth
            .lock()
            .await
            .as_ref()
            .map(|s| s.auth_url.clone())
    };
    let Some(auth_url) = url.filter(|u| valid_vk_url(u)) else {
        return Err(bad("Сначала обновите QR-код ВКонтакте"));
    };
    a.bridge.open_provider_login("vk-qr", &auth_url);
    Ok(Json(json!({ "ok": true, "authUrl": auth_url })))
}

pub async fn qr_poll(State(a): State<Shared>) -> Api {
    let session = { a.qr_auth.lock().await.clone() };
    let Some(session) = session else {
        return Ok(Json(json!({
            "status": "expired",
            "message": "QR-код истёк. Нажмите «Обновить QR»."
        })));
    };
    if Instant::now() >= session.expires_at {
        *a.qr_auth.lock().await = None;
        return Ok(Json(json!({
            "status": "expired",
            "message": "QR-код истёк. Нажмите «Обновить QR»."
        })));
    }

    let response = post_vk_api(
        &a,
        "auth.checkAuthCode",
        QR_API_V,
        &[
            ("auth_hash", &session.auth_hash),
            ("web_auth", "0"),
            ("anonymous_token", &session.anonymous_token),
        ],
    )
    .await?;

    match response.get("status").and_then(Value::as_i64) {
        Some(0) => Ok(Json(json!({ "status": "waiting" }))),
        Some(1) => Ok(Json(json!({ "status": "scanned" }))),
        Some(5) => Ok(Json(json!({ "status": "need_code" }))),
        Some(3) => {
            *a.qr_auth.lock().await = None;
            Ok(Json(json!({
                "status": "declined",
                "message": "Вход отклонён на телефоне."
            })))
        }
        Some(4) => {
            *a.qr_auth.lock().await = None;
            Ok(Json(json!({
                "status": "expired",
                "message": "QR-код истёк. Нажмите «Обновить QR»."
            })))
        }
        Some(2) => {
            *a.qr_auth.lock().await = None;
            if response.get("need_password").and_then(Value::as_bool) == Some(true)
                || response.get("is_partial").and_then(Value::as_bool) == Some(true)
            {
                return Ok(Json(json!({
                    "status": "error",
                    "message": "ВКонтакте запросил дополнительную проверку аккаунта. Подтвердите вход в официальном приложении ВК и повторите попытку."
                })));
            }
            let user_id = response
                .get("user_id")
                .and_then(|id| id.as_i64().or_else(|| id.as_str()?.parse().ok()))
                .filter(|id| *id > 0)
                .ok_or_else(|| bad("VK подтвердил вход, но не передал ID аккаунта"))?;
            let access_token = response
                .get("access_token")
                .and_then(Value::as_str)
                .filter(|t| valid_token(t))
                .ok_or_else(|| bad("VK подтвердил вход, но не выдал токен сессии"))?
                .to_owned();
            let has_exchange = save_mobile_session(&a, &access_token, user_id).await;
            a.bridge.close_provider_login("vk-qr");
            Ok(Json(json!({
                "status": "authorized",
                "token": access_token,
                "userId": user_id,
                "hasExchangeToken": has_exchange
            })))
        }
        _ => Ok(Json(json!({
            "status": "error",
            "message": "Неожиданный ответ VK при проверке QR-кода"
        }))),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrCodeInput {
    code: String,
}

pub async fn qr_submit_code(State(a): State<Shared>, Json(req): Json<QrCodeInput>) -> Api {
    let Some(code) = normalize_code(&req.code, 6, 6) else {
        return Ok(Json(json!({
            "status": "incorrect_code",
            "message": "Введите 6-значный код подтверждения с экрана телефона."
        })));
    };
    let session = { a.qr_auth.lock().await.clone() };
    let Some(session) = session else {
        return Ok(Json(json!({
            "status": "expired",
            "message": "Сессия QR-входа истекла. Обновите QR-код."
        })));
    };
    let response = post_vk_api(
        &a,
        "auth.validateAuthCode",
        QR_API_V,
        &[
            ("access_token", &session.anonymous_token),
            ("auth_hash", &session.auth_hash),
            ("validation_code", &code),
        ],
    )
    .await?;
    match response.get("status").and_then(Value::as_u64) {
        Some(0) => {
            // Immediately poll checkAuthCode right after code acceptance so login finishes in one round-trip
            // without waiting on slow client intervals or regressing back to the QR screen.
            for _ in 0..24 {
                tokio::time::sleep(Duration::from_millis(450)).await;
                let still_alive = { a.qr_auth.lock().await.is_some() };
                if !still_alive {
                    break;
                }
                if let Ok(check) = post_vk_api(
                    &a,
                    "auth.checkAuthCode",
                    QR_API_V,
                    &[
                        ("auth_hash", &session.auth_hash),
                        ("web_auth", "0"),
                        ("anonymous_token", &session.anonymous_token),
                    ],
                )
                .await
                {
                    match check.get("status").and_then(Value::as_i64) {
                        Some(2) => {
                            *a.qr_auth.lock().await = None;
                            if check.get("need_password").and_then(Value::as_bool) == Some(true)
                                || check.get("is_partial").and_then(Value::as_bool) == Some(true)
                            {
                                return Ok(Json(json!({
                                    "status": "error",
                                    "message": "ВКонтакте запросил дополнительную проверку в официальном приложении ВК. Подтвердите вход и попробуйте снова."
                                })));
                            }
                            if let (Some(user_id), Some(access_token)) = (
                                check
                                    .get("user_id")
                                    .and_then(|id| id.as_i64().or_else(|| id.as_str()?.parse().ok()))
                                    .filter(|id| *id > 0),
                                check
                                    .get("access_token")
                                    .and_then(Value::as_str)
                                    .filter(|t| valid_token(t))
                                    .map(str::to_owned),
                            ) {
                                let has_exchange =
                                    save_mobile_session(&a, &access_token, user_id).await;
                                a.bridge.close_provider_login("vk-qr");
                                return Ok(Json(json!({
                                    "status": "authorized",
                                    "token": access_token,
                                    "userId": user_id,
                                    "hasExchangeToken": has_exchange
                                })));
                            }
                        }
                        Some(3) => {
                            *a.qr_auth.lock().await = None;
                            return Ok(Json(json!({
                                "status": "declined",
                                "message": "Вход отклонён на телефоне."
                            })));
                        }
                        Some(4) => {
                            *a.qr_auth.lock().await = None;
                            return Ok(Json(json!({
                                "status": "expired",
                                "message": "QR-сессия истекла. Обновите QR-код."
                            })));
                        }
                        _ => {}
                    }
                }
            }
            Ok(Json(json!({ "status": "confirming" })))
        }
        Some(1) => Ok(Json(json!({
            "status": "incorrect_code",
            "message": "Код не подошёл. Проверьте 6 цифр в приложении ВК и попробуйте снова."
        }))),
        Some(2) => {
            *a.qr_auth.lock().await = None;
            Ok(Json(json!({
                "status": "expired",
                "message": "QR-сессия истекла. Создайте новый QR-код."
            })))
        }
        _ => Ok(Json(json!({
            "status": "error",
            "message": "Не удалось проверить код подтверждения."
        }))),
    }
}

pub async fn qr_cancel(State(a): State<Shared>) -> Api {
    *a.qr_auth.lock().await = None;
    a.bridge.close_provider_login("vk-qr");
    Ok(ok())
}

// ===== 2. Native HTTP/2 Login + Password + 2FA Flow =====

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordLoginReq {
    login: String,
    password: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    force_sms: bool,
}

fn parse_validation_method(raw: &str) -> &'static str {
    match raw {
        "2fa_app" | "codegen" => "app",
        "2fa_sms" | "sms" => "sms",
        "2fa_callreset" | "callreset" => "call",
        "2fa_push" | "push" => "push",
        "2fa_email" | "email" => "email",
        _ => "other",
    }
}

pub fn parse_password_oauth_json(status: u16, value: &Value, code_submitted: bool) -> Value {
    if let Some(access_token) = value.get("access_token").and_then(Value::as_str) {
        let user_id = value
            .get("user_id")
            .and_then(|id| id.as_i64().or_else(|| id.as_str()?.parse().ok()))
            .filter(|id| *id > 0);
        if let Some(user_id) = user_id {
            if valid_token(access_token) {
                return json!({
                    "status": "authorized",
                    "token": access_token,
                    "userId": user_id
                });
            }
        }
        return json!({
            "status": "error",
            "code": "finish",
            "message": "Вход выполнен, но VK не выдал корректный токен."
        });
    }

    let err = value.get("error").and_then(Value::as_str).unwrap_or("");
    let err_type = value
        .get("error_type")
        .and_then(Value::as_str)
        .unwrap_or("");
    let desc = value
        .get("error_description")
        .and_then(Value::as_str)
        .unwrap_or("");

    if err == "need_captcha" {
        return json!({
            "status": "need_captcha",
            "code": "captcha",
            "message": "ВКонтакте запросил проверку безопасности для входа по паролю. Переключитесь на вкладку «Через приложение ВК / QR» — там вход проходит за секунду без пароля и капчи."
        });
    }

    if err == "need_validation" {
        if code_submitted {
            return json!({
                "status": "invalid_code",
                "code": "invalid_code",
                "message": "Неверный код подтверждения. Проверьте код и попробуйте ещё раз."
            });
        }
        let vtype = value
            .get("validation_type")
            .and_then(Value::as_str)
            .unwrap_or("");
        let method = parse_validation_method(vtype);
        if method == "other" {
            return json!({
                "status": "error",
                "code": "phone_verification",
                "message": "ВКонтакте требует подтвердить вход в официальном приложении ВК. Используйте вкладку «Через приложение ВК / QR» — она безопаснее и не вызывает проверок."
            });
        }
        let mask = value
            .get("phone_mask")
            .or_else(|| value.get("email_mask"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let sid = value
            .get("validation_sid")
            .and_then(Value::as_str)
            .unwrap_or("");
        return json!({
            "status": "need_2fa",
            "method": method,
            "mask": mask,
            "sid": sid,
            "canRequestSms": matches!(method, "app" | "push" | "call" | "sms")
        });
    }

    if err_type == "wrong_otp"
        || (code_submitted && matches!(err, "invalid_request" | "invalid_grant"))
    {
        return json!({
            "status": "invalid_code",
            "code": "invalid_code",
            "message": "Неверный код 2FA. Проверьте код из приложения ВК или SMS."
        });
    }

    if err == "invalid_client" || err_type == "username_or_password_is_incorrect" {
        return json!({
            "status": "error",
            "code": "invalid_credentials",
            "message": "Неверный логин (телефон/почта) или пароль ВКонтакте."
        });
    }

    if status == 429
        || err.starts_with("9;")
        || err_type == "password_bruteforce_attempt"
        || err_type == "too_many_attempts"
    {
        return json!({
            "status": "error",
            "code": "too_many_attempts",
            "message": "ВКонтакте временно ограничил вход по паролю. Используйте вкладку «Через приложение ВК / QR» — вход подтверждается напрямую в официальном приложении ВК без ограничений."
        });
    }

    let message = if !desc.is_empty() {
        desc.to_owned()
    } else if !err.is_empty() {
        format!("Ошибка авторизации VK: {err}")
    } else {
        format!("Не удалось войти в VK (HTTP {status})")
    };
    json!({
        "status": "error",
        "code": "vk_error",
        "message": message
    })
}

pub async fn password_login(State(a): State<Shared>, Json(req): Json<PasswordLoginReq>) -> Api {
    let login = req.login.trim();
    if login.is_empty() || req.password.is_empty() {
        return Err(bad("Введите телефон или почту и пароль ВКонтакте"));
    }
    let clean_code = if req.code.trim().is_empty() {
        None
    } else {
        match normalize_code(&req.code, 4, 8) {
            Some(c) => Some(c),
            None => {
                return Ok(Json(json!({
                    "status": "invalid_code",
                    "message": "Код подтверждения должен содержать от 4 до 8 цифр."
                })));
            }
        }
    };

    let device_id = ensure_device_id(&a).await;
    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "password"),
        ("client_id", VK_CLIENT_ID),
        ("client_secret", VK_CLIENT_SECRET),
        ("username", login),
        ("password", &req.password),
        ("device_id", &device_id),
        ("2fa_supported", "1"),
        ("lang", "ru"),
        ("v", AUTH_API_V),
    ];
    if req.force_sms {
        form.push(("force_sms", "1"));
    }
    if let Some(ref c) = clean_code {
        form.push(("code", c.as_str()));
    }

    let res = a
        .client
        .post(VK_OAUTH_TOKEN_URL)
        .header(header::USER_AGENT, MOBILE_UA)
        .form(&form)
        .send()
        .await?;
    let status = res.status().as_u16();
    let body = res.text().await?;
    let parsed: Value = serde_json::from_str(&body)
        .unwrap_or_else(|_| json!({ "error": format!("http_{status}") }));

    let mut outcome = parse_password_oauth_json(status, &parsed, clean_code.is_some());
    if outcome["status"] == "authorized" {
        if let (Some(tok), Some(uid)) = (
            outcome["token"].as_str().map(str::to_owned),
            outcome["userId"].as_i64(),
        ) {
            let has_exchange = save_mobile_session(&a, &tok, uid).await;
            outcome["hasExchangeToken"] = json!(has_exchange);
        }
    }
    Ok(Json(outcome))
}

#[derive(Deserialize)]
pub struct OpenUrlReq {
    url: String,
}

pub async fn open_url(State(a): State<Shared>, Json(req): Json<OpenUrlReq>) -> Api {
    let url = req.url.trim();
    if !valid_auth_url(url) {
        return Err(bad("Недопустимая ссылка авторизации"));
    }
    let opened = a.bridge.open_external_url(url);
    Ok(Json(json!({ "ok": true, "opened": opened })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_vk_urls_and_codes() {
        assert!(valid_vk_url("https://qr.vk.ru/ca?q=abc123"));
        assert!(valid_vk_url("https://id.vk.ru/auth"));
        assert!(!valid_vk_url("https://qr.vk.ru.evil.com/ca"));
        assert!(!valid_vk_url("http://qr.vk.ru/ca"));
        assert!(!valid_vk_url("javascript:alert(1)"));

        assert_eq!(normalize_code(" 012 345 ", 6, 6).as_deref(), Some("012345"));
        assert_eq!(normalize_code("12-34-56", 4, 8).as_deref(), Some("123456"));
        assert!(normalize_code("123", 4, 8).is_none());
        assert!(normalize_code("12ab56", 4, 8).is_none());

        // Clock skew ahead of VK server must NEVER expire a fresh QR in 1 second!
        assert_eq!(qr_lifetime(1_798_473_930, 1_798_473_929), MIN_QR_LIFETIME);
        assert_eq!(qr_lifetime(1_798_473_900, 1_798_473_929), MIN_QR_LIFETIME);
        assert_eq!(qr_lifetime(1_798_474_229, 1_798_473_929), 300);
    }

    #[test]
    fn parses_password_oauth_outcomes() {
        let ok = parse_password_oauth_json(
            200,
            &json!({"access_token":"vk1.a.test_123","user_id":42}),
            false,
        );
        assert_eq!(ok["status"], "authorized");
        assert_eq!(ok["userId"], 42);

        let tfa = parse_password_oauth_json(
            401,
            &json!({"error":"need_validation","validation_type":"2fa_app","phone_mask":"+7 *** 12","validation_sid":"sid1"}),
            false,
        );
        assert_eq!(tfa["status"], "need_2fa");
        assert_eq!(tfa["method"], "app");
        assert_eq!(tfa["canRequestSms"], true);

        let bad_code = parse_password_oauth_json(
            401,
            &json!({"error":"need_validation","validation_type":"2fa_app"}),
            true,
        );
        assert_eq!(bad_code["status"], "invalid_code");

        let bad_cred = parse_password_oauth_json(
            401,
            &json!({"error":"invalid_client","error_type":"username_or_password_is_incorrect"}),
            false,
        );
        assert_eq!(bad_cred["status"], "error");
        assert_eq!(bad_cred["code"], "invalid_credentials");
    }

    #[test]
    fn parses_exchange_and_refresh_shapes() {
        assert_eq!(
            parse_exchange_token(&json!({"users_exchange_tokens":{"42":"ex_42"}}), 42).as_deref(),
            Some("ex_42")
        );
        assert_eq!(
            parse_exchange_token(&json!({"exchange_token":"ex_direct"}), 42).as_deref(),
            Some("ex_direct")
        );
        let refreshed = parse_refresh_response(
            &json!({"success":[{"user_id":42,"access_token":{"token":"new_tok"}}]}),
            42,
            "old_ex",
        )
        .unwrap();
        assert_eq!(refreshed, ("new_tok".into(), "old_ex".into()));
        assert!(parse_refresh_response(
            &json!({"success":[{"user_id":99,"access_token":"other"}]}),
            42,
            "old_ex"
        )
        .is_none());
    }
}
