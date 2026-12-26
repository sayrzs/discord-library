# Guide

How events reach your handlers, how to call the REST API, and what the library does and does not cover. Optional integrations are in the [feature guide](FEATURES.md).

## Event routing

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

## REST and components

```rust
use tidewire::{Http, Result, components::*, models::UserResponse};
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

## Coverage and limits

- The [official preview schema](https://github.com/discord/discord-api-spec) supplied 250 named operations and 552 schema definitions (453 structs and 99 aliases). Some routes require special access. Query parameters and bodies are supplied by the caller. Optional fields and JSON unions are permissive. Missing and null fields can deserialize identically. Use raw JSON for explicit null updates. Disable default features to omit generated models.
- Builders cover the 24 types in the [component reference](https://docs.discord.com/developers/components/reference). Validation checks placement, common limits, IDs and colors. Discord still validates optional fields, account access and media.
- The HTTP and Gateway protocol version is isolated in API_VERSION. Discord currently documents version 10 as the newest [available HTTP version](https://docs.discord.com/developers/reference). The library has independent versioning.
- Gateway supports JSON dispatches, heartbeats, reconnect, in-memory resume, manual or recommended shard count and a shared conservative Identify schedule within run_all. Automatic sharding runs inside one process. There is no persistent Gateway session storage or distributed Identify budget. Handler concurrency is capped at 128. A full event queue triggers a reconnect and attempted replay. Make handlers idempotent.
- HTTP shares a rolling 45-request budget per second among clones and tracks remaining requests and reset times using Discord bucket IDs and major resources. It retains up to 4096 bucket entries and retries up to four times on 429. Concurrent cold requests may hit a limit before headers arrive. For a shared global HTTP budget across processes, enable the Redis integration. Raw routes share a fallback group. No automatic retry for ambiguous network failures. See the feature guide for optional voice, Redis and incoming HTTP integrations.
- Tests are local, including mock REST and WebSocket servers. Live bot behavior, production scale, server-specific permissions and every endpoint have not been verified.

## Updating

Run `python3 tools/generate.py` to fetch the latest Discord preview or pass a local schema path. Review changes to generated files and rerun the checks. The included GitHub workflow checks generated changes weekly once enabled on a repository. It never merges changes. Review Discord's [changelog](https://docs.discord.com/developers/change-log) for unmodeled changes.

Source schema SHA-256 at generation time: `d3938cef47ef63a4593999ebf181713acd4686936ea8c103a7c73d2e369f5ded`.
