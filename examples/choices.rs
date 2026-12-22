//! Register with --register in a development guild, then run without arguments.
use cordforge::{
    Result,
    bot::{Bot, Context},
    commands::{Argument, Command, Kind},
    components::*,
};
use std::time::Duration;
#[tokio::main]
async fn main() -> Result<()> {
    let command = Command::slash("preview", "Preview a ticket type privately").option(
        Argument::new(Kind::String, "category", "Ticket type")
            .choice("Support", "support")
            .choice("Billing", "billing")
            .required(),
    );
    Bot::from_env()?
        .application(command, preview)?
        .application(Command::user("Inspect"), |ctx| async move {
            let id = ctx.target_id().unwrap_or("unknown");
            ctx.private(&format!("User ID {id}")).await
        })?
        .application(Command::message("Inspect"), |ctx| async move {
            let id = ctx.target_id().unwrap_or("unknown");
            ctx.private(&format!("Message ID {id}")).await
        })?
        .run()
        .await
}

async fn preview(ctx: Context) -> Result<()> {
    let category = ctx
        .option("category")
        .and_then(|v| v.as_str())
        .unwrap_or("support");
    let pending = ctx.collect_component(Duration::from_secs(30))?;
    let intro = format!(
        "## Preview {category} ticket\nConfirm within 30 seconds. No ticket will be created."
    );
    let confirm = button(pending.id(), "Confirm", Style::Primary);
    ctx.card(vec![text(&intro), row(vec![confirm])], true)
        .await?;
    if let Some(click) = pending.wait().await {
        let result = format!("Confirmed **{category}** preview.");
        click.update_card(vec![text(&result)]).await
    } else {
        ctx.edit_reply(message(vec![text("Preview expired. Run /preview again.")])?)
            .await
    }
}
