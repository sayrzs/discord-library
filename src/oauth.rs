//! Server-side OAuth authorization-code flow. Keep each Pending value in the initiating session.
//!
//! ```no_run
//! use cordforge::{Result, Value, oauth::{OAuth, Pending, Token}};
//!
//! fn start(oauth: &OAuth) -> Result<(String, Pending)> {
//!     let (url, pending) = oauth.authorize_pkce(&["identify", "guilds"])?;
//!     Ok((url.to_string(), pending))
//! }
//!
//! // Consume Pending from the same short-lived session on the callback.
//! async fn callback(oauth: &OAuth, pending: Pending, state: &str, code: &str)
//!     -> Result<(Token, Value, Value)>
//! {
//!     let token = oauth.exchange(pending, state, code).await?;
//!     let user = token.http()?;
//!     let identity = user.get_my_user().send().await?;
//!     let guilds = user.list_my_guilds().send().await?;
//!     Ok((token, identity, guilds)) // Keep the token on the server.
//! }
//! ```
use crate::{API_VERSION, Error, Http, Result};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, Url};
use sha2::{Digest, Sha256};
pub struct OAuth {
    client: Client,
    id: String,
    secret: String,
    redirect: String,
}
pub struct Pending {
    state: String,
    verifier: Option<String>,
}
fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}
#[derive(serde::Deserialize)]
pub struct Token {
    pub access_token: String,
    pub expires_in: u64,
    pub refresh_token: Option<String>,
    pub scope: String,
    pub token_type: String,
}
impl Token {
    pub fn http(&self) -> Result<Http> {
        Http::bearer(&self.access_token)
    }
}
impl OAuth {
    pub fn new(id: &str, secret: &str, redirect: &str) -> Result<Self> {
        let url = Url::parse(redirect).map_err(|_| Error::Invalid("redirect URI"))?;
        if !(url.scheme() == "https"
            || (url.scheme() == "http"
                && matches!(url.host_str(), Some("localhost" | "127.0.0.1"))))
            || id.is_empty()
            || secret.is_empty()
        {
            return Err(Error::Invalid("OAuth configuration"));
        }
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        Ok(Self {
            client,
            id: id.into(),
            secret: secret.into(),
            redirect: redirect.into(),
        })
    }
    pub fn authorize(&self, scopes: &[&str]) -> (Url, Pending) {
        let state = format!("{:032x}", rand::random::<u128>());
        let mut url = Url::parse("https://discord.com/oauth2/authorize").unwrap();
        url.query_pairs_mut()
            .append_pair("client_id", &self.id)
            .append_pair("response_type", "code")
            .append_pair("scope", &scopes.join(" "))
            .append_pair("redirect_uri", &self.redirect)
            .append_pair("state", &state);
        let pending = Pending {
            state,
            verifier: None,
        };
        (url, pending)
    }
    /// Begin a server-side authorization code flow with S256 PKCE.
    /// Keep Pending in the initiating session until exchange. Discord excludes
    /// the role_connections.write scope from PKCE.
    pub fn authorize_pkce(&self, scopes: &[&str]) -> Result<(Url, Pending)> {
        if scopes
            .iter()
            .flat_map(|s| s.split_ascii_whitespace())
            .any(|s| s == "role_connections.write")
        {
            return Err(Error::Invalid("role_connections.write excludes PKCE"));
        }
        let (mut url, mut pending) = self.authorize(scopes);
        let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        url.query_pairs_mut()
            .append_pair("code_challenge", &challenge(&verifier))
            .append_pair("code_challenge_method", "S256");
        pending.verifier = Some(verifier);
        Ok((url, pending))
    }
    async fn post(&self, path: &str, data: &[(&str, &str)]) -> Result<reqwest::Response> {
        Ok(self
            .client
            .post(format!(
                "https://discord.com/api/v{API_VERSION}/oauth2/{path}"
            ))
            .basic_auth(&self.id, Some(&self.secret))
            .form(data)
            .send()
            .await?
            .error_for_status()?)
    }
    fn exchange_form<'a>(
        &'a self,
        pending: &'a Pending,
        state: &str,
        code: &'a str,
    ) -> Result<Vec<(&'static str, &'a str)>> {
        if state != pending.state || code.is_empty() {
            return Err(Error::Invalid("OAuth callback"));
        }
        let mut fields = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", self.redirect.as_str()),
        ];
        if let Some(verifier) = pending.verifier.as_deref() {
            fields.push(("code_verifier", verifier));
        }
        Ok(fields)
    }
    /// Consume the login attempt, check state and include its verifier when present.
    pub async fn exchange(&self, pending: Pending, state: &str, code: &str) -> Result<Token> {
        let form = self.exchange_form(&pending, state, code)?;
        Ok(self.post("token", &form).await?.json().await?)
    }
    pub async fn refresh(&self, token: &str) -> Result<Token> {
        Ok(self
            .post(
                "token",
                &[("grant_type", "refresh_token"), ("refresh_token", token)],
            )
            .await?
            .json()
            .await?)
    }
    pub async fn revoke(&self, token: &str) -> Result<()> {
        self.post("token/revoke", &[("token", token)]).await?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn s256_matches_rfc_7636_appendix_b() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[tokio::test]
    async fn pkce_binds_the_callback_to_one_login() {
        let client = OAuth::new("12", "hidden", "https://example.org/cb").unwrap();
        let scopes = &["identify", "guilds"];
        let (url, pending) = client.authorize_pkce(scopes).unwrap();
        let (_, other) = client.authorize_pkce(scopes).unwrap();
        let verifier = pending.verifier.as_deref().unwrap();
        assert_eq!(verifier.len(), 43);
        assert_ne!(pending.verifier, other.verifier);
        assert!(!url.as_str().contains(verifier));
        let params = url
            .query_pairs()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(params["code_challenge_method"], "S256");
        assert_eq!(params["code_challenge"], challenge(verifier));
        assert_eq!(params["state"], pending.state);
        let form = client
            .exchange_form(&pending, &pending.state, "ok")
            .unwrap();
        assert!(form.contains(&("code_verifier", verifier)));
        assert!(client.exchange_form(&pending, &other.state, "ok").is_err());
        assert!(client.exchange_form(&pending, &pending.state, "").is_err());
        let (_, plain) = client.authorize(scopes);
        let form = client.exchange_form(&plain, &plain.state, "ok").unwrap();
        assert!(!form.iter().any(|(key, _)| *key == "code_verifier"));
        assert!(client.authorize_pkce(&["role_connections.write"]).is_err());
    }

    #[tokio::test]
    async fn rejects_wrong_session() {
        let client = OAuth::new("12", "hidden", "https://example.org/cb").unwrap();
        let (url, pending) = client.authorize(&["identify", "guilds"]);
        assert!(!url.as_str().contains("hidden"));
        assert!(client.exchange(pending, "wrong", "code").await.is_err());
    }
}
