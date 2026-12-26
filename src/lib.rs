//! Discord bot HTTP, Gateway and Components V2.
#![forbid(unsafe_code)]
#[cfg(feature = "models")]
pub mod models;
pub const API_VERSION: u8 = 10;
pub use cordforge_macros::{command, event};
pub mod bot;
#[cfg(feature = "redis")]
pub mod cache;
pub mod collectors;
pub mod commands;
pub mod components;
pub mod gateway;
pub mod interactions;
/// Standalone media parsing and decoding, independent of the voice driver.
#[cfg(feature = "media")]
pub use symphonia as media;
mod limits;
pub mod managers;
pub mod oauth;
mod routes;
#[cfg(feature = "voice")]
pub mod voice;
#[cfg(feature = "webhooks")]
pub mod webhooks;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::{
    Method,
    multipart::{Form, Part},
};
pub use routes::ROUTES;
pub use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::Mutex,
    time::{Instant, sleep_until},
};

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[cfg(feature = "redis")]
    #[error("Redis request failed")]
    Redis(#[from] redis::RedisError),
    #[cfg(feature = "voice")]
    #[error("voice operation failed")]
    Voice(#[from] songbird::error::JoinError),
    #[error("invalid input: {0}")]
    Invalid(&'static str),
    #[error("HTTP transport: {0}")]
    Http(reqwest::Error),
    #[error("Discord HTTP {status}, code {code}")]
    Api { status: u16, code: i64, body: Value },
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("gateway closed: {0}")]
    Gateway(u16),
    #[error("gateway connection interrupted")]
    Disconnected,
}
impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self::Http(e.without_url())
    }
}
fn segment(v: &str) -> impl std::fmt::Display + '_ {
    utf8_percent_encode(v, NON_ALPHANUMERIC)
}
#[derive(Clone, Copy, PartialEq)]
enum Auth {
    None,
    Bot,
    Bearer,
}
#[derive(Clone)]
pub struct Http(Arc<Inner>);
struct Inner {
    collectors: collectors::Registry,
    client: reqwest::Client,
    token: Arc<str>,
    kind: Auth,
    base: Arc<str>,
    gate: Mutex<limits::Limits>,
    #[cfg(feature = "redis")]
    shared: std::sync::OnceLock<cache::Cache>,
    header: reqwest::header::HeaderValue,
}
impl Http {
    /// Enable a shared global request budget. Use one Redis namespace per bot.
    #[cfg(feature = "redis")]
    pub fn share_limits(&self, cache: cache::Cache) -> Result<()> {
        self.0
            .shared
            .set(cache)
            .map_err(|_| Error::Invalid("limits already shared"))
    }

    pub fn bot(token: &str) -> Result<Self> {
        Self::new(token, Auth::Bot)
    }
    pub fn bearer(token: &str) -> Result<Self> {
        Self::new(token, Auth::Bearer)
    }
    fn new(token: &str, kind: Auth) -> Result<Self> {
        if token.trim().is_empty() || token.chars().any(char::is_whitespace) {
            return Err(Error::Invalid("token"));
        }
        #[cfg(feature = "voice")]
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let scheme = if kind == Auth::Bot { "Bot" } else { "Bearer" };
        let mut header = reqwest::header::HeaderValue::from_str(&format!("{scheme} {token}"))
            .map_err(|_| Error::Invalid("token"))?;
        header.set_sensitive(true);
        Ok(Self(Arc::new(Inner {
            collectors: Default::default(),
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(30))
                .user_agent(concat!(
                    "DiscordBot (https://github.com/sayrzs/discord-library, ",
                    env!("CARGO_PKG_VERSION"),
                    ")"
                ))
                .build()?,
            token: token.into(),
            kind,
            base: format!("https://discord.com/api/v{API_VERSION}").into(),
            gate: Mutex::default(),
            #[cfg(feature = "redis")]
            shared: std::sync::OnceLock::new(),
            header,
        })))
    }
    fn request(&self, method: Method, path: String, auth: Auth, route: &'static str) -> Request {
        Request {
            http: self.clone(),
            route,
            method,
            path,
            auth,
            query: vec![],
            body: None,
            files: vec![],
            reason: None,
            form: None,
        }
    }
    /// Relative v10 route for endpoints missing from the preview specification.
    pub fn raw(&self, verb: &str, path: &str) -> Result<Request> {
        if !path.starts_with('/') || path.contains(['?', '#', '\\']) {
            return Err(Error::Invalid("relative path"));
        }
        Ok(self.request(
            Method::from_bytes(verb.as_bytes()).map_err(|_| Error::Invalid("verb"))?,
            path.into(),
            self.0.kind,
            "raw",
        ))
    }
}
#[must_use = "call send().await to issue the request"]
pub struct Request {
    http: Http,
    route: &'static str,
    method: Method,
    path: String,
    auth: Auth,
    query: Vec<(String, String)>,
    body: Option<Value>,
    files: Vec<(String, bytes::Bytes)>,
    reason: Option<String>,
    form: Option<Value>,
}
impl Request {
    pub fn query(mut self, key: &str, value: impl ToString) -> Self {
        self.query.push((key.into(), value.to_string()));
        self
    }
    pub fn json(mut self, value: Value) -> Self {
        self.body = Some(value);
        self
    }
    pub fn form(mut self, value: Value) -> Self {
        self.form = Some(value);
        self
    }
    pub fn file(mut self, name: &str, data: impl Into<Vec<u8>>) -> Self {
        self.files
            .push((name.into(), bytes::Bytes::from(data.into())));
        self
    }
    pub fn reason(mut self, reason: &str) -> Self {
        self.reason = Some(segment(reason).to_string());
        self
    }
    pub fn anonymous(mut self) -> Self {
        self.auth = Auth::None;
        self
    }
    pub async fn decode<T: serde::de::DeserializeOwned>(self) -> Result<T> {
        self.execute().await
    }
    pub async fn send(self) -> Result<Value> {
        self.execute().await
    }
    pub async fn discard(self) -> Result<()> {
        self.execute::<serde::de::IgnoredAny>().await.map(|_| ())
    }
    async fn execute<T: serde::de::DeserializeOwned>(self) -> Result<T> {
        let h = &self.http.0;
        if self.auth == Auth::Bearer && h.kind != Auth::Bearer {
            return Err(Error::Invalid("OAuth2 bearer required"));
        }
        if self.path.split('/').any(|p| {
            matches!(p, "." | "..")
                || p.eq_ignore_ascii_case("%2e")
                || p.eq_ignore_ascii_case("%2e%2e")
                || p.eq_ignore_ascii_case(".%2e")
                || p.eq_ignore_ascii_case("%2e.")
        }) || self.path.contains("//")
        {
            return Err(Error::Invalid("path segment"));
        }
        if self.form.is_some() && (self.body.is_some() || !self.files.is_empty()) {
            return Err(Error::Invalid("conflicting bodies"));
        }
        let route = limits::Route::new(self.route, &self.path);
        for attempt in 0..=4 {
            let mut req = h
                .client
                .request(self.method.clone(), format!("{}{}", h.base, self.path))
                .query(&self.query);
            if self.auth != Auth::None {
                req = req.header("Authorization", h.header.clone());
            }
            if let Some(reason) = &self.reason {
                req = req.header("X-Audit-Log-Reason", reason)
            }
            if !self.files.is_empty() {
                let mut f = Form::new().text(
                    "payload_json",
                    self.body
                        .as_ref()
                        .map_or_else(|| "{}".into(), Value::to_string),
                );
                for (i, (name, data)) in self.files.iter().enumerate() {
                    f = f.part(
                        format!("files[{i}]"),
                        Part::stream_with_length(data.clone(), data.len() as u64)
                            .file_name(name.clone()),
                    )
                }
                req = req.multipart(f);
            } else if let Some(body) = &self.body {
                req = req.json(body)
            } else if let Some(form) = &self.form {
                req = req.form(form)
            }
            loop {
                let wait = h.gate.lock().await.reserve(route, Instant::now());
                match wait {
                    Some(t) => sleep_until(t).await,
                    None => break,
                }
            }
            #[cfg(feature = "redis")]
            if let Some(cache) = h.shared.get() {
                cache.reserve_http().await?;
            }
            let res = req.send().await?;
            let status = res.status();
            if status.as_u16() != 429 {
                h.gate
                    .lock()
                    .await
                    .observe(route, res.headers(), None, false, Instant::now());
            }
            let headers = (status.as_u16() == 429).then(|| res.headers().clone());
            let bytes = res.bytes().await?;
            if status.is_success() {
                return Ok(serde_json::from_slice(if bytes.is_empty() {
                    b"null"
                } else {
                    &bytes
                })?);
            }
            let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            if let Some(headers) = headers {
                let delay = body["retry_after"]
                    .as_f64()
                    .or_else(|| headers.get("retry-after")?.to_str().ok()?.parse().ok())
                    .unwrap_or(1.);
                h.gate.lock().await.observe(
                    route,
                    &headers,
                    Some(delay),
                    body["global"] == true,
                    Instant::now(),
                );
                #[cfg(feature = "redis")]
                if let Some(cache) = h.shared.get()
                    && (0.0..=86400.).contains(&delay)
                    && (body["global"] == true
                        || headers
                            .get("x-ratelimit-global")
                            .is_some_and(|s| s == "true")
                        || headers
                            .get("x-ratelimit-scope")
                            .is_some_and(|s| s == "global"))
                {
                    cache
                        .pause_http(Duration::from_secs_f64(delay) + Duration::from_millis(10))
                        .await?;
                }
                if attempt < 4 && (0.0..=3600.).contains(&delay) {
                    continue;
                }
            }
            return Err(Error::Api {
                status: status.as_u16(),
                code: body["code"].as_i64().unwrap_or(0),
                body,
            });
        }
        unreachable!()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    #[test]
    fn paths_and_auth() {
        let h = Http::bot("fake").unwrap();
        assert_eq!(
            h.add_my_message_reaction("123", "456", "a:b/c").path,
            "/channels/123/messages/456/reactions/a%3Ab%2Fc/@me"
        );
        assert!(h.create_interaction_response("id", "token").auth == Auth::None);
        assert!(h.get_my_user().auth == Auth::Bot);
        assert!(h.raw("GET", "https://example.com").is_err());
    }
    #[tokio::test]
    async fn simulated_rest() {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut h = Http::bot("fake").unwrap();
        Arc::get_mut(&mut h.0).unwrap().base =
            format!("http://{}", server.local_addr().unwrap()).into();
        let task = tokio::spawn(async move {
            for (status, body) in [
                (
                    "429 Too Many Requests",
                    r#"{"retry_after":0.01,"global":true}"#,
                ),
                ("200 OK", r#"{"id":"123"}"#),
                ("204 No Content", ""),
                ("403 Forbidden", r#"{"code":50013}"#),
            ] {
                let (mut stream, _) = server.accept().await.unwrap();
                let mut data = vec![];
                let mut buf = [0; 4096];
                loop {
                    let n = stream.read(&mut buf).await.unwrap();
                    assert!(n > 0);
                    data.extend_from_slice(&buf[..n]);
                    if data.windows(4).any(|x| x == b"\r\n\r\n") {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&data).to_lowercase();
                if status.starts_with("204") {
                    assert!(!request.contains("authorization:"))
                } else {
                    assert!(request.contains("authorization: bot fake"))
                }
                stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
            }
        });
        assert_eq!(h.get_my_user().send().await.unwrap()["id"], "123");
        assert!(
            h.create_interaction_response("123", "secret")
                .json(json!({"type":1}))
                .send()
                .await
                .unwrap()
                .is_null()
        );
        assert!(matches!(
            h.get_my_user().send().await,
            Err(Error::Api {
                status: 403,
                code: 50013,
                ..
            })
        ));
        task.await.unwrap();
    }
}
