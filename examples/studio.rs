use cordforge::{bot::Bot, components::*, interactions::submitted, json};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bot = Bot::new(&std::env::var("DISCORD_TOKEN")?)?
        .on("READY", |ctx| async move {
            println!("Connected on shard {}", ctx.event.shard);
            Ok(())
        })
        .command("studio", "Design a color card", |ctx| async move {
            let card = message(vec![container(
                vec![
                    text("## Color studio\nChoose a color for your card."),
                    separator(false),
                    row(vec![
                        button("choose", "Choose color", Style::Primary),
                        overflow(vec![group(vec![action("help", "How does this work?")])]),
                    ]),
                    collapsible(vec![fold(
                        "Privacy",
                        vec![text("Only you can see the result.")],
                    )]),
                ],
                Some(0x5865f2),
            )])?;
            ctx.reply(card, true).await
        })
        .on("component:help", |ctx| async move {
            ctx.reply(
                json!({"content":"Click Choose color, pick a shade and submit."}),
                true,
            )
            .await
        })
        .on("component:choose", |ctx| async move {
            ctx.respond(modal(
                "palette",
                "Color studio",
                vec![label("Card accent", color_picker("accent"))],
            )?)
            .await
        })
        .on("modal:palette", |ctx| async move {
            let c = submitted(&ctx.event.data["data"], "accent")
                .and_then(|v| v["value"].as_u64())
                .filter(|v| *v <= 0xffffff)
                .unwrap_or(0x5865f2) as u32;
            ctx.reply(
                message(vec![container(
                    vec![text(&format!("## Your color\n`#{c:06X}`"))],
                    Some(c),
                )])?,
                true,
            )
            .await
        });
    if std::env::args().any(|arg| arg == "--register") {
        bot.register_guild(
            &std::env::var("APPLICATION_ID")?,
            &std::env::var("GUILD_ID")?,
        )
        .await?;
        println!("Registered /studio");
        return Ok(());
    }
    bot.start().await?;
    Ok(())
}
