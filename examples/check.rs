//! Read-only bot connectivity check. Never prints response bodies or credentials.
use cordforge::{Error, Result, bot::Bot};
#[tokio::main]
async fn main() -> std::process::ExitCode {
    match check().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Check failed ‒ {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
async fn check() -> Result<()> {
    let bot = Bot::from_env()?;
    let http = bot.http();
    let (user, app, gateway) = tokio::try_join!(
        http.get_my_user().send(),
        http.get_my_application().send(),
        http.get_bot_gateway().send()
    )?;
    let id = app["id"]
        .as_str()
        .ok_or(Error::Invalid("missing application ID"))?;
    if user["bot"] != true || !gateway["url"].is_string() {
        return Err(Error::Invalid("unexpected bot or gateway response"));
    }
    println!("Bot, application and Gateway discovery passed.");
    if let Ok(guild) = std::env::var("GUILD_ID") {
        guild
            .parse::<u64>()
            .map_err(|_| Error::Invalid("invalid GUILD_ID"))?;
        let (_, commands) = tokio::try_join!(
            http.get_guild(&guild).send(),
            http.list_guild_application_commands(id, &guild).send()
        )?;
        let count = commands
            .as_array()
            .ok_or(Error::Invalid("missing commands"))?
            .len();
        println!("Guild accessible with {count} registered commands.");
    }
    Ok(())
}
