use tidewire::bot::Bot;
#[tokio::main]
async fn main() -> tidewire::Result<()> {
    Bot::from_env()?
        .ping()
        .command("hello", "Say hello", |ctx| async move {
            ctx.private("Hey! 👋").await
        })
        .run()
        .await
}
