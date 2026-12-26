![Tidewire](docs/tidewire.svg)

# Tidewire

A Rust library for Discord bots: slash commands as async functions, Components V2 builders with validation, the full REST API and a resuming Gateway client. Voice, Redis and signed HTTP interactions are optional features.

```rust
use tidewire::{bot::{Bot, Context}, command, Result};

#[command("Say hello")]
async fn hello(ctx: Context) -> Result<()> {
    ctx.private("Hello!").await
}

#[tokio::main]
async fn main() -> Result<()> {
    Bot::from_env()?.register(hello).run().await
}
```

## Install

Tidewire is not on crates.io yet. Add it from Git, and pin a revision in production.

```toml
[dependencies]
tidewire = { git = "https://github.com/sayrzs/discord-library" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

It needs current stable Rust. The TLS build may also need a C compiler and CMake.

| Feature | Adds |
| --- | --- |
| `models` (default) | Typed response structs |
| `voice` | Playback, queues and receive events through Songbird |
| `media` | Audio parsing and decoding |
| `redis` | Shared cache, cooldowns and HTTP pacing across processes |
| `webhooks` | Signed HTTP interactions with an Axum endpoint |
| `full` | All of the above |

## Run your first bot

1. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications) and copy its bot token.
2. Install it in a test server with the `bot` and `applications.commands` scopes. Leave the interactions endpoint URL empty.
3. Register the commands once, then start the bot:

```bash
export DISCORD_TOKEN=... GUILD_ID=...
cargo run --example quick -- --register
cargo run --example quick
```

Try `/ping` and `/hello`. Starting the bot never changes registered commands.

## Examples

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

## Documentation

- [Guide](docs/GUIDE.md): event routing, REST requests, coverage and limits
- [Components V2](docs/COMPONENTS.md): cards, menus, modals and previews
- [Features](docs/FEATURES.md): macros, collectors, managers, voice, Redis, webhooks and OAuth
- [Dashboards](docs/DASHBOARD.md): Discord sign-in and server permissions for a web app
- [Benchmarks](BENCHMARKS.md) and [changes](CHANGELOG.md)
- API reference: `cargo doc --all-features --no-deps --open`

[code-tech-bot](https://github.com/sayrzs/code-tech-bot) is a complete bot and dashboard built on Tidewire.

## Status

The API may change before 1.0. Tests run against local mock REST and WebSocket servers, not live Discord. See [coverage and limits](docs/GUIDE.md#coverage-and-limits).

## Development

```bash
cargo fmt --all --check
cargo test --locked --workspace --all-targets --all-features
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
```

Voice needs `cmake`, `pkg-config` and `libopus-dev` on Debian and Ubuntu. The Redis tests are ignored unless you set `REDIS_URL` and pass `-- --ignored`.

## License

[MIT](LICENSE). Models and routes are generated from Discord's API description, covered by [DISCORD-LICENSE](DISCORD-LICENSE). Tidewire is independent of Discord.
