use cordforge::{
    interactions::reply,
    json,
    webhooks::{Verifier, serve},
};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    let verifier = Verifier::new(&std::env::var("DISCORD_PUBLIC_KEY")?)?;
    serve(listener, verifier, |_| async {
        reply(json!({"content":"Received!"}), true)
    })
    .await?;
    Ok(())
}
