//! Server-side OAuth authorization-code flow. Keep each Pending value in the initiating session.
use crate::{API_VERSION, Error, Http, Result};
use reqwest::{Client, Url};
pub struct OAuth {
    client: Client,
    id: String,
    secret: String,
    redirect: String,
}
pub struct Pending {
    state: String,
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
        (url, Pending { state })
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
    pub async fn exchange(&self, pending: Pending, state: &str, code: &str) -> Result<Token> {
        if state != pending.state || code.is_empty() {
            return Err(Error::Invalid("OAuth callback"));
        }
        Ok(self
            .post(
                "token",
                &[
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("redirect_uri", &self.redirect),
                ],
            )
            .await?
            .json()
            .await?)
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
    #[tokio::test]
    async fn rejects_wrong_session() {
        let client = OAuth::new("12", "hidden", "https://example.org/cb").unwrap();
        let (url, pending) = client.authorize(&["identify", "guilds"]);
        assert!(!url.as_str().contains("hidden"));
        assert!(client.exchange(pending, "wrong", "code").await.is_err());
    }
}
