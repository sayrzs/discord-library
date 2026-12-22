use cordforge::{Result, bot::Bot, cache::Cache};
use std::time::Duration;
#[tokio::main]
async fn main() -> Result<()> {
    let cache = Cache::connect(
        &std::env::var("REDIS_URL").expect("missing REDIS_URL"),
        "hello",
    )
    .await?;
    let bot = Bot::from_env()?;
    bot.http().share_limits(cache.clone())?;
    bot.command("hello", "Try a shared cooldown", move |ctx| {
        let cache = cache.clone();
        async move {
            let allowed = cache
                .acquire(ctx.user_id().unwrap_or("guest"), Duration::from_secs(5))
                .await?;
            ctx.private(if allowed {
                "Hello!"
            } else {
                "Try again in five seconds."
            })
            .await
        }
    })
    .run()
    .await
}
