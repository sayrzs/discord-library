use cordforge::{
    Result,
    bot::{Bot, Context},
    command,
    components::*,
    event,
};
#[command("Open a small interactive card")]
async fn greet(ctx: Context) -> Result<()> {
    ctx.card(
        vec![
            text("## Hello!"),
            row(vec![button("wave", "Wave back", Style::Primary)]),
        ],
        true,
    )
    .await
}
#[event("component:wave")]
async fn wave(ctx: Context) -> Result<()> {
    ctx.private("👋").await
}
#[tokio::main]
async fn main() -> Result<()> {
    Bot::from_env()?.register(greet).register(wave).run().await
}
