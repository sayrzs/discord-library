# Feature guide

Enable only what you use. Rust 2024 edition and a current stable compiler are recommended. For voice builds on Debian or Ubuntu install build-essential, cmake, pkg-config and libopus-dev. The workflow tests all features together.

| Feature | What it enables |
| --- | --- |
| default | Generated model structs, REST, Gateway, command macros, OAuth and components |
| voice | Songbird 0.6 driver, DAVE support, playback, track controls, queues and receive events |
| media | Standalone Symphonia 0.6 parsing and decoding through `cordforge::media` |
| redis | JSON cache, expiring keys, atomic cooldowns, pub/sub and opt-in global HTTP pacing |
| webhooks | Incoming interaction verification and an Axum POST endpoint |
| full | All of the above |

### Command macros

The [macros example](../examples/macros.rs) uses a function name as its slash command name. Install each decorated handler with `.register(function_name)`. Use lowercase names and a valid Discord description. For nested groups, subcommands, required options, choices and autocomplete, use `commands::{Command, Argument, Kind}` with `Bot::application`. See [choices](../examples/choices.rs). The builder orders required arguments first and rejects invalid combinations such as a choice list plus autocomplete. Inspect the payloads with `bot.definitions()`. Use `register_guild` for testing or explicitly call `register_global` to publish globally. Both update one command at a time, so an error can leave a partially updated set. The examples keep --register guild-only.

Read inputs with `ctx.subcommand()`, `ctx.option("name")`, `ctx.focused()` and `ctx.target_id()`. After acknowledging an interaction, use `original_reply`, `edit_reply`, `delete_reply` or `follow_up(data, private)` on the same context.

### One-shot Gateway collectors

Call `ctx.collect_component(timeout)?` before sending a button or select. Use the returned collector's `id()` as the custom ID and await `wait()` for the next matching context. For a modal, use `collect_modal` and put the ID on the modal itself. Acknowledge the resulting interaction separately. Only a matching user, guild, channel, type and ID can consume the wait. Other events continue through normal routing. The deadline starts at creation. A timeout returns None and dropping the collector cancels it. Up to 4096 waits share one HTTP client across clones. Restarts lose pending waits. These collectors use Gateway events and do not receive incoming HTTP webhook submissions.

### Fetching Discord resources

Create a manager once and clone it across handlers. This example reads a guild, then fetches up to 50 messages in descending ID order.

```rust
use cordforge::{Http, Result, managers::Resource};
use std::time::Duration;

async fn inspect(http: &Http, guild: u64, channel: &str) -> Result<()> {
    let resources = http.resources(512, Duration::from_secs(30));
    let info = resources.fetch(Resource::Guild(guild)).await?;
    let mut history = http.history(channel);
    if let Some(page) = history.next_page(50).await? {
        println!("{} returned {} messages", info["name"], page.len());
    }
    Ok(())
}
```

Repeated calls to `next_page` advance toward older messages until None. Page size must be 1–100. Managers also support users, channels, channel lists, members, roles and messages. Concurrent fetches for a resident key share one request. Capacity uses FIFO eviction. Zero capacity or zero TTL disables caching. This cache is local and does not track Gateway changes. Use `invalidate(&key)` after writes or `clear()` to drop all entries.

### Voice

Songbird 0.6 uses Symphonia 0.5 internally. The `voice` feature enables its codecs on that version. The independent `media` feature exposes Symphonia 0.6. Use `full` for both. Do not remove the `songbird-codecs` alias until Songbird supports the same version.

Run the [voice example](../examples/voice.rs) in a private test guild. Export DISCORD_TOKEN, GUILD_ID and VOICE_CHANNEL_ID. Give the bot Connect and Speak permissions in that channel. Only use this example where members are allowed to control the shared bot.

```sh
cargo run --features voice --example voice -- --register
cargo run --features voice --example voice
```

Join the selected channel, run /play, listen for the bundled 350 ms chime, then run /leave. The example uses a fixed local file. Avoid passing user-provided paths or URLs to a player.

Attach a shared `Voice::default()` using `.voice(voice.clone())`. This adds the voice state intent and forwards server updates and bot voice states to the corresponding guild call. The handle returned by `voice.join(guild_id, channel_id).await?` exposes Songbird's queue, track controls, volume, mute and event APIs. Use `voice.leave(guild_id).await?` to stop and remove the call. Keep call lock scopes short and release the lock before awaiting unrelated work. Audio capture requires appropriate consent.

### Redis

Set REDIS_URL for a dedicated Redis instance and use a unique namespace per bot. The [example](../examples/redis.rs) demonstrates a five-second shared command cooldown. Use a protected endpoint with TLS in production. `Cache::put` and `get` serialize JSON. `acquire` uses atomic SET NX PX. Pub/sub delivers to active listeners only.

Call `bot.http().share_limits(cache.clone())?` once before starting to enable a shared global HTTP budget using Lua and Redis server time. This adds a network round trip to each request and fails closed during Redis outages. The local bucket scheduler still handles route limits per process. Use a standalone server supporting EVAL, TIME, sorted sets, SET and expiry. The library does not assign shards between processes. Coordinate shard ownership externally when using manual shard mode.

### Signed HTTP interactions

This is an alternative delivery path to Gateway interactions. Set DISCORD_PUBLIC_KEY, run `cargo run --features webhooks --example webhook` and forward a public HTTPS endpoint to the local POST /interactions route on port 8080. Register the HTTPS URL in the Developer Portal. Signatures are checked against raw bytes and timestamps must be within five minutes. Deduplicate interaction IDs in your application for side effects. Keep handlers quick or return a deferred callback and finish via REST. The example returns a private acknowledgement. It does not expose a public server by itself.

### OAuth

Follow the [dashboard sign-in example](DASHBOARD.md#sign-in-with-discord). Create an `oauth::OAuth` with the app ID, secret and registered redirect URL. Use `authorize_pkce(&["identify", "guilds"])?` for S256 and store the single-use Pending value in the initiating server-side session with a short expiry. The original `authorize` flow remains available for scopes such as `role_connections.write` that exclude PKCE. Send the browser to the returned URL. At the callback consume Pending and call exchange with the returned state and code. Use Token::http for bearer requests, refresh for renewed tokens and revoke for sign-out. Keep secrets and token storage on the server. Your application provides session management and callback routes.

### Verification boundaries

Local tests simulate HTTP 429s, Gateway heartbeat and resume, voice signaling, and signed requests. Redis tests use two real clients. No live Discord account or production guild was used. Actual audio negotiation, Discord command acceptance, live OAuth, every REST permission combination, multi-process failover and large-scale load remain unverified. Cordforge does not implement every discord.js convenience class, manager or collector.
