![Cordforge](docs/cordforge.png)

# Cordforge 0.4.0

A Rust library for Discord bots. Write commands with async functions, build Components V2 cards, play audio and share cooldowns across bot processes. The core client uses Tokio and reqwest. Voice, Redis and incoming HTTP interactions are optional.

**Building your own bot with a dashboard?** [Copy the coding prompt](docs/BOT_DASHBOARD_PROMPT.md) or [follow the integration guide](docs/DASHBOARD.md). The [37-command application plan](docs/DASHBOARD.md#planned-commands) covers private tickets, moderation, appeals, AutoMod, anti-nuke alerts, onboarding, rank cards, badges and giveaways. The runnable dashboard example only registers /ping and /dashboard. The guide maps the planned features to Cordforge methods, OAuth, permissions, storage and sharding.

[Components V2](docs/COMPONENTS.md) · [Feature guide](docs/FEATURES.md) · [Code examples](examples) · [Performance](BENCHMARKS.md) · [CI](https://github.com/sayrzs/discord-library/actions)

```rust
use cordforge::{bot::{Bot, Context}, command, Result};

#[command("Say hello")]
async fn hello(ctx: Context) -> Result<()> {
    ctx.private("Hello!").await
}

#[tokio::main]
async fn main() -> Result<()> {
    Bot::from_env()?.register(hello).run().await
}
```

| Example | What to try | Cargo feature |
| --- | --- | --- |
| [Dashboard](examples/dashboard.rs) | /ping and /dashboard with guild registration verification | Default |
| [Check](examples/check.rs) | Read-only bot and guild checks | Default |
| [Choices](examples/choices.rs) | /preview, a 30-second button collector and two Inspect menus | Default |
| [Quick](examples/quick.rs) | /ping and /hello | Default |
| [Macros](examples/macros.rs) | /greet and an interactive button | Default |
| [Setup](examples/setup.rs) | /ticket-setup and /antinuke private previews | Default |
| [Studio](examples/studio.rs) | Color picker, collapsible and overflow menu | Default |
| [Voice](examples/voice.rs) | /play and /leave | voice |
| [Redis](examples/redis.rs) | Shared cooldown and global request budget | redis |
| [Webhook](examples/webhook.rs) | Signed HTTP interactions | webhooks |

## Quick start

Install your development bot as described below, then set DISCORD_TOKEN and GUILD_ID in your local shell. The quick example detects the application ID. Run these commands separately.

```bash
cargo run --locked --example quick -- --register
cargo run --locked --example quick
```

Try /ping and /hello. Registration is explicit to avoid writing commands each time you restart. The minimal bot looks like this:

```rust
use cordforge::bot::Bot;

#[tokio::main]
async fn main() -> cordforge::Result<()> {
    Bot::from_env()?.ping().run().await
}
```

Use `ctx.private("Hello").await` for ephemeral text, `ctx.card(vec![text("Hi")], true).await` for a private V2 card with the components import, and `ctx.defer(true).await?` followed by `ctx.edit_reply(data).await` for slow interactions. The helpers `ctx.user_id()`, `ctx.option("name")` and `ctx.field("id")` borrow data from the event. The last helper returns the submitted component object including its value or values.

See [local benchmarks](BENCHMARKS.md) for measurements and reproduction steps.

## Check a bot and try a collector

Set DISCORD_TOKEN locally. Run `cargo run --example check` to check the bot account, application and Gateway discovery. With GUILD_ID set, the same command checks guild access and counts registered guild commands. It sends only GET requests.

With a development guild configured, run these separately.

```sh
cargo run --example choices -- --register
cargo run --example choices
```

Try /preview with Support. Confirm the private card, then run it again and wait 30 seconds to see the expired state. Neither action opens a ticket. The user and message context menus both have an Inspect action that returns the selected ID privately.

## Try the studio bot

Use current stable Rust with Cargo. The TLS build may require a C compiler and CMake. From this directory run:

```sh
cargo test --locked --all-targets
cargo doc --locked --no-deps --open
```

Create a bot in the [Discord Developer Portal](https://discord.com/developers/applications) and install it in a development guild with the bot and applications.commands scopes. Allow it to view the test channel and send messages. Leave the interactions endpoint URL empty to receive interactions over the Gateway. No privileged intents are needed for this example.

In Bash, enter your bot token at the hidden prompt. Keep it local. Substitute your numeric IDs.

```bash
read -rsp 'Discord bot token: ' DISCORD_TOKEN
export DISCORD_TOKEN
export APPLICATION_ID=YOUR_APPLICATION_ID GUILD_ID=YOUR_TEST_GUILD_ID
cargo run --locked --example studio -- --register
cargo run --locked --example studio
```

Registration creates or updates the guild command named /studio. Other command names are left alone. Register once, then use the second command on future runs. Try /studio, expand Privacy, open the overflow help item, then click Choose color and submit the modal. Check that the returned private card has the chosen accent. Stop with Ctrl+C and run `unset DISCORD_TOKEN`.

## Use in another project

For a pinned Git dependency see [Add Cordforge to another repository](docs/DASHBOARD.md#add-cordforge-to-another-repository). For a local checkout, add the following to your bot's Cargo.toml, adjusting the local path.

```toml
[dependencies]
cordforge = { path = "../cordforge" } # add features = ["full"] for all integrations
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

```rust
use cordforge::bot::Bot;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bot = Bot::new(&std::env::var("DISCORD_TOKEN")?)?
        .command("ping", "Check the bot", |ctx| async move {
            ctx.say("Pong!").await
        });
    if std::env::args().any(|a| a == "--register") {
        bot.register_guild(&std::env::var("APPLICATION_ID")?,
                           &std::env::var("GUILD_ID")?).await?;
    } else {
        bot.start().await?;
    }
    Ok(())
}
```

### Event routing

Specific handlers take priority over the raw dispatch name, then the wildcard. Use one handler per key. The last registration replaces prior registrations. The bot skips unhandled dispatch bodies while keeping the resume sequence current. Wildcard handlers and the low-level Gateway receive all dispatches. The event contains the full dispatch data, shard and sequence. Treat interaction tokens and private message content as secrets.

| Handler key | Invoked for |
| --- | --- |
| slash:ping | Slash command named ping |
| user:Inspect | Inspect a user |
| message:Inspect | Inspect a message |
| component:open | Button, menu action or select with custom ID open |
| autocomplete:search | Autocomplete event for search |
| modal:settings | Submitted modal with custom ID settings |
| prefix:ping | !ping from a human with the default prefix |
| MESSAGE_CREATE | Message with no more specific handler |
| * | Otherwise unmatched events |

Prefix commands in guilds generally require Guild Messages and Message Content intents. Enable Message Content in the portal and configure `.intents(1 | (1 << 9) | (1 << 15))`. The default is Guilds only. Use `.on("prefix:ping", |ctx| async move { ctx.say("Pong!").await })`.

### REST and components

```rust
use cordforge::{Http, Result, components::*, models::UserResponse};
async fn send(http: &Http, channel: &str) -> Result<()> {
    let me: UserResponse = http.get_my_user().decode().await?;
    let data = message(vec![
        text(&format!("Hello from {}", me.username.as_deref().unwrap_or("your bot"))),
        file("report.txt"),
    ])?;
    http.create_message(channel).json(data)
        .file("report.txt", b"Ready".to_vec()).send().await?;
    Ok(())
}
```

Use `Http::bot` with the raw token, or `Http::bearer` with an existing OAuth access token. Clone one client to share pacing. Path arguments should be unencoded. Requests support query pairs, JSON, form data, message multipart files, audit reasons, anonymous requests, typed decode, and JSON results. `Http::raw` covers extra relative API paths. Do not pass user-supplied routes to privileged clients. Some specialized uploads use other body formats.

Builders return JSON so you can add fields such as `button["disabled"] = json!(true)`. The message builder sets the V2 flag and disables automatic mention parsing. The modal builder returns a complete interaction callback. Use `ctx.respond(modal(...)?)` for modals. For slow interactions respond with `interactions::defer(true)`, then call `update_original_webhook_message(application_id, interaction_token)` with a JSON body.

## Measurements

![Local construction benchmarks](docs/timings.svg)

The timings cover request and card construction only. See [the benchmark method](BENCHMARKS.md) for all runs.

## Coverage and limits

- The [official preview schema](https://github.com/discord/discord-api-spec) supplied 250 named operations and 552 schema definitions (453 structs and 99 aliases). Some routes require special access. Query parameters and bodies are supplied by the caller. Optional fields and JSON unions are permissive. Missing and null fields can deserialize identically. Use raw JSON for explicit null updates. Disable default features to omit generated models.
- Builders cover the 24 types in the [component reference](https://docs.discord.com/developers/components/reference). Validation checks placement, common limits, IDs and colors. Discord still validates optional fields, account access and media.
- The HTTP and Gateway protocol version is isolated in API_VERSION. Discord currently documents version 10 as the newest [available HTTP version](https://docs.discord.com/developers/reference). The library has independent versioning.
- Gateway supports JSON dispatches, heartbeats, reconnect, in-memory resume, manual or recommended shard count and a shared conservative Identify schedule within run_all. Automatic sharding runs inside one process. There is no persistent Gateway session storage or distributed Identify budget. Handler concurrency is capped at 128. A full event queue triggers a reconnect and attempted replay. Make handlers idempotent.
- HTTP shares a rolling 45-request budget per second among clones and tracks remaining requests and reset times using Discord bucket IDs and major resources. It retains up to 4096 bucket entries and retries up to four times on 429. Concurrent cold requests may hit a limit before headers arrive. For a shared global HTTP budget across processes, enable the Redis integration. Raw routes share a fallback group. No automatic retry for ambiguous network failures. See the feature guide for optional voice, Redis and incoming HTTP integrations.
- Tests are local, including mock REST and WebSocket servers. Live bot behavior, production scale, server-specific permissions and every endpoint have not been verified.

## Development

```sh
cargo fmt --all --check
cargo test --locked --workspace --all-targets --all-features
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo doc --locked --all-features --no-deps
cargo bench --locked --no-default-features --bench speed
```

For isolated Redis integration tests, set REDIS_URL for a test instance, then run `cargo test --locked --all-features --test redis -- --ignored`. CI starts its own Redis service. Benchmark results are included in the run summary. To upload docs, timings and the source ZIP, manually run the workflow with upload_artifacts enabled. Uploads require available GitHub artifact storage. Never commit secrets, including .env files.

## Updating

Run `python3 tools/generate.py` to fetch the latest Discord preview or pass a local schema path. Review changes to generated files and rerun the checks. The included GitHub workflow checks generated changes weekly once enabled on a repository. It never merges changes. Review Discord's [changelog](https://docs.discord.com/developers/change-log) for unmodeled changes. Dependabot configuration is included.

Source schema SHA-256 at generation time: `d3938cef47ef63a4593999ebf181713acd4686936ea8c103a7c73d2e369f5ded`.

MIT license. Generated schema material is covered by DISCORD-LICENSE. This is an independent project.
