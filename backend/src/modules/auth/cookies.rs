use axum::http::{header, HeaderMap, HeaderValue};
use cookie::time::Duration as CookieDuration;
use cookie::{Cookie, SameSite};

use crate::config::SessionSettings;
use crate::shared::{AppError, AppResult};

/// Build `Set-Cookie` headers for the HttpOnly session cookie and readable CSRF cookie.
pub fn build_session_cookies(
    settings: &SessionSettings,
    raw_session_token: &str,
    raw_csrf_token: &str,
) -> AppResult<[HeaderValue; 2]> {
    let max_age_secs = i64::try_from(settings.ttl_hours.saturating_mul(3600)).unwrap_or(86_400);
    let max_age = CookieDuration::seconds(max_age_secs);

    let session_cookie = build_cookie(
        &settings.cookie_name,
        raw_session_token,
        true,
        settings.cookie_secure,
        settings.cookie_domain.as_deref(),
        max_age,
    );

    let csrf_cookie = build_cookie(
        &settings.csrf_cookie_name,
        raw_csrf_token,
        false,
        settings.cookie_secure,
        settings.cookie_domain.as_deref(),
        max_age,
    );

    Ok([
        to_header_value(&session_cookie)?,
        to_header_value(&csrf_cookie)?,
    ])
}

/// Build expired `Set-Cookie` headers to immediately clear both session and CSRF cookies.
pub fn build_clear_session_cookies(settings: &SessionSettings) -> AppResult<[HeaderValue; 2]> {
    let zero = CookieDuration::seconds(0);

    let session_cookie = build_cookie(
        &settings.cookie_name,
        "",
        true,
        settings.cookie_secure,
        settings.cookie_domain.as_deref(),
        zero,
    );

    let csrf_cookie = build_cookie(
        &settings.csrf_cookie_name,
        "",
        false,
        settings.cookie_secure,
        settings.cookie_domain.as_deref(),
        zero,
    );

    Ok([
        to_header_value(&session_cookie)?,
        to_header_value(&csrf_cookie)?,
    ])
}

/// Extract a single cookie value by name from all `Cookie` request headers.
pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    for value in headers.get_all(header::COOKIE) {
        let Ok(raw_header) = value.to_str() else {
            continue;
        };
        for parsed in Cookie::split_parse(raw_header).flatten() {
            if parsed.name() == name {
                let val = parsed.value().trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn build_cookie<'a>(
    name: &'a str,
    value: &'a str,
    http_only: bool,
    secure: bool,
    domain: Option<&'a str>,
    max_age: CookieDuration,
) -> Cookie<'a> {
    let mut builder = Cookie::build((name, value))
        .path("/")
        .http_only(http_only)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(max_age);

    if let Some(domain) = domain.map(str::trim).filter(|d| !d.is_empty()) {
        builder = builder.domain(domain);
    }

    builder.build()
}

fn to_header_value(cookie: &Cookie<'_>) -> AppResult<HeaderValue> {
    HeaderValue::from_str(&cookie.to_string())
        .map_err(|err| AppError::internal(format!("failed to serialize Set-Cookie header: {err}")))
}
