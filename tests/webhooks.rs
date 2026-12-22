#![cfg(feature = "webhooks")]
use cordforge::{
    Value, json,
    webhooks::{Verifier, serve},
};
use ed25519_dalek::{Signer, SigningKey};
#[tokio::test]
async fn ping_and_invalid_signature() {
    let key = SigningKey::from_bytes(&[8; 32]);
    let verifier = Verifier::new(&hex::encode(key.verifying_key().to_bytes())).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/interactions", listener.local_addr().unwrap());
    let task = tokio::spawn(serve(listener, verifier, |_| async { json!({"type":5}) }));
    let client = reqwest::Client::new();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string();
    let raw = r#"{"type":1}"#;
    let sig = hex::encode(key.sign(format!("{ts}{raw}").as_bytes()).to_bytes());
    let post = || {
        client
            .post(&url)
            .header("x-signature-timestamp", &ts)
            .header("x-signature-ed25519", &sig)
    };
    assert_eq!(
        post()
            .body(raw)
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap(),
        json!({"type":1})
    );
    assert_eq!(post().body("{}").send().await.unwrap().status(), 401);
    task.abort()
}
