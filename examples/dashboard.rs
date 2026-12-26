//! Guild-only registration with read-back. The linked site must authorize every request.
use cordforge::{
    Error, Result, Value,
    bot::Bot,
    components::{link, row, text},
};
use reqwest::Url;

fn origin(base: &str) -> Result<Url> {
    let invalid = || Error::Invalid("expected an HTTPS dashboard origin");
    let url = Url::parse(base).map_err(|_| invalid())?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid());
    }
    Ok(url)
}

fn dashboard_url(mut url: Url, guild: &str) -> Result<String> {
    let id = guild
        .parse::<std::num::NonZeroU64>()
        .map_err(|_| Error::Invalid("expected a numeric guild ID"))?;
    url.set_path(&format!("/guilds/{id}"));
    Ok(url.to_string())
}

fn verify(expected: &[Value], registered: &Value) -> Result<()> {
    let missing = Error::Invalid("command list");
    let commands = registered.as_array().ok_or(missing)?;
    for cmd in expected {
        let found = commands
            .iter()
            .any(|c| c["type"] == cmd["type"] && c["name"] == cmd["name"]);
        if !found {
            return Err(Error::Invalid("missing registered command"));
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let env = |name| std::env::var(name).map_err(|_| Error::Invalid(name));
    let base = env("DASHBOARD_URL")?;
    let base = origin(&base)?;
    let site = base.clone();
    let configured = Bot::from_env()?.ping();
    let handler = move |ctx: cordforge::bot::Context| {
        let site = site.clone();
        async move {
            let Some(guild) = ctx.event.data["guild_id"].as_str() else {
                return ctx.private("Run this in a server.").await;
            };
            let url = dashboard_url(site, guild)?;
            let open = link(&url, "Open dashboard");
            let title = text("## Server settings\nSign in with Discord to edit.");
            ctx.card(vec![title, row(vec![open])], true).await
        }
    };
    let bot = configured.command("dashboard", "Open settings", handler);
    if std::env::args_os().any(|arg| arg == "--register") {
        let guild = env("GUILD_ID")?;
        dashboard_url(base, &guild)?;
        let app = bot.http().get_my_application().send().await?;
        let missing = Error::Invalid("application ID");
        let id = app["id"].as_str().ok_or(missing)?;
        bot.register_guild(id, &guild).await?;
        let commands = bot
            .http()
            .list_guild_application_commands(id, &guild)
            .send()
            .await?;
        verify(bot.definitions(), &commands)?;
        println!("Verified /ping and /dashboard in guild {guild} for app {id}.");
        return Ok(());
    }
    bot.start().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use cordforge::json;

    #[test]
    fn only_a_guild_id_goes_in_the_link() {
        let base = origin("https://example.org").unwrap();
        let target = dashboard_url(base.clone(), "123").unwrap();
        assert_eq!(target, "https://example.org/guilds/123");
        assert!(dashboard_url(base, "../users").is_err());
        assert!(origin("http://example.org").is_err());
        assert!(origin("https://example.org/?token=x").is_err());
    }

    #[test]
    fn verification_checks_type_and_name() {
        let expected = [json!({"type":1,"name":"ping"})];
        assert!(verify(&expected, &json!([])).is_err());
        let menu = json!({"type":2,"name":"ping"});
        assert!(verify(&expected, &json!([menu])).is_err());
        assert!(verify(&expected, &json!([menu, expected[0]])).is_ok());
    }
}
