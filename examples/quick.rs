use cordforge::bot::Bot;
#[tokio::main]
async fn main() -> cordforge::Result<()> {
    Bot::from_env()?
        .ping()
        .command("hello", "Say hello", |ctx| async move {
            ctx.private("Hey! 👋").await
        })
        .run()
        .await
}
