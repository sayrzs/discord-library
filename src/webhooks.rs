//! Authenticate Discord HTTP interactions before parsing any user data.
use crate::{Error, Result, Value};
use ed25519_dalek::{Signature, VerifyingKey};
use std::time::{SystemTime, UNIX_EPOCH};
pub struct Verifier(VerifyingKey);
const INVALID: Error = Error::Invalid("interaction signature or timestamp");
impl Verifier {
    pub fn new(public_key: &str) -> Result<Self> {
        let mut key = [0; 32];
        hex::decode_to_slice(public_key, &mut key).map_err(|_| INVALID)?;
        Ok(Self(VerifyingKey::from_bytes(&key).map_err(|_| INVALID)?))
    }
    pub fn verify(&self, timestamp: &str, signature: &str, raw: &[u8]) -> Result<Value> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| INVALID)?
            .as_secs();
        if now.abs_diff(timestamp.parse().map_err(|_| INVALID)?) > 300 {
            return Err(INVALID);
        }
        let mut sig = [0; 64];
        hex::decode_to_slice(signature, &mut sig).map_err(|_| INVALID)?;
        self.0
            .verify_strict(
                &[timestamp.as_bytes(), raw].concat(),
                &Signature::from_bytes(&sig),
            )
            .map_err(|_| INVALID)?;
        Ok(serde_json::from_slice(raw)?)
    }
}
/// Serve POST /interactions behind your HTTPS reverse proxy. Invalid requests receive 401.
pub async fn serve<F, Fut>(
    listener: tokio::net::TcpListener,
    verifier: Verifier,
    handler: F,
) -> std::io::Result<()>
where
    F: Fn(Value) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = Value> + Send + 'static,
{
    use axum::{
        Json, Router,
        body::Bytes,
        extract::DefaultBodyLimit,
        http::{HeaderMap, StatusCode},
        routing::post,
    };
    let verifier = std::sync::Arc::new(verifier);
    let handler = std::sync::Arc::new(handler);
    let app = Router::new()
        .route(
            "/interactions",
            post(move |headers: HeaderMap, raw: Bytes| {
                let v = verifier.clone();
                let h = handler.clone();
                async move {
                    let head = |name: &str| {
                        headers
                            .get(name)
                            .and_then(|v| v.to_str().ok())
                            .ok_or(StatusCode::UNAUTHORIZED)
                    };
                    let event = v
                        .verify(
                            head("x-signature-timestamp")?,
                            head("x-signature-ed25519")?,
                            &raw,
                        )
                        .map_err(|_| StatusCode::UNAUTHORIZED)?;
                    let result = if event["type"] == 1 {
                        crate::json!({"type":1})
                    } else {
                        h(event).await
                    };
                    Ok::<_, StatusCode>(Json(result))
                }
            }),
        )
        .layer(DefaultBodyLimit::max(1024 * 1024));
    axum::serve(listener, app).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    fn authenticates_raw_body() {
        let k = SigningKey::from_bytes(&[9; 32]);
        let v = Verifier::new(&hex::encode(k.verifying_key().to_bytes())).unwrap();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .to_string();
        let body = br#"{"type":1}"#;
        let sig = hex::encode(k.sign(&[ts.as_bytes(), body].concat()).to_bytes());
        assert_eq!(v.verify(&ts, &sig, body).unwrap()["type"], 1);
        assert!(v.verify(&ts, &sig, b"{}").is_err());
        assert!(v.verify("0", &sig, body).is_err());
    }
}
