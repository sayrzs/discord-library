# Connect a Discord bot to a dashboard

[Copy the build prompt](BOT_DASHBOARD_PROMPT.md) · [Run the example](../examples/dashboard.rs) · [Components V2](COMPONENTS.md) · [Feature guide](FEATURES.md)

Cordforge 0.4.0 supplies the Discord client, command router, components and server-side OAuth helpers. Your application owns the web routes, browser sessions, access decisions, database and UI. The included example registers two guild commands and links to your site. It runs without a database, Redis or a live website.

## Planned commands

The [application prompt](BOT_DASHBOARD_PROMPT.md) calls for these **37 top-level slash commands**. Subcommands and buttons are grouped under their parent. The small example below registers only `/ping` and `/dashboard`. Running the example does not install the application described in the prompt.

| Module | Command names |
| --- | --- |
| Tickets | `/ticket-setup`, `/ticket` |
| Moderation | `/warn`, `/warnings`, `/unwarn`, `/timeout`, `/untimeout`, `/kick`, `/ban`, `/unban`, `/purge`, `/lock`, `/unlock`, `/slowmode`, `/case`, `/report`, `/appeal` |
| Protection | `/automod`, `/antinuke`, `/logs` |
| Onboarding | `/welcome`, `/verify`, `/roles` |
| Levels | `/rank`, `/levels`, `/leaderboard`, `/badges` |
| Community | `/giveaway`, `/suggest` |
| Utilities | `/help`, `/serverinfo`, `/userinfo`, `/avatar`, `/guide`, `/ping`, `/dashboard`, `/setup` |

Use `/ticket` with `open`, `claim`, `unclaim`, `transfer`, `add`, `remove`, `rename`, `close`, `reopen`, `transcript` and `delete`. Group giveaway actions under `/giveaway` with `create`, `end`, `cancel` and `reroll`. Define those groups with [Command and Argument](../src/commands.rs). Registration should verify the nested choices and argument types as well as the top-level names.

## Try the bot in one test server

1. Create a test application in the [Discord Developer Portal](https://discord.com/developers/applications). Install it in a development server with `bot` and `applications.commands`. Give the bot permission to view and send in the test channel. Leave the Interactions Endpoint URL empty for Gateway delivery. The website OAuth redirect belongs under OAuth2.
2. In the Cordforge checkout, use stable Rust and set the variables below. Use your actual numeric guild ID. The example expects an HTTPS origin without a path, credentials, query or fragment. Replace the sample origin with your own to test navigation. The example reads exported environment variables directly.
3. Run each command separately. The registration process exits after verification.

```bash
read -rsp 'Test bot token: ' DISCORD_TOKEN
export DISCORD_TOKEN
export GUILD_ID=YOUR_TEST_GUILD_ID
export DASHBOARD_URL=https://dashboard.example.org
cargo run --locked --example check
cargo run --locked --example dashboard -- --register
cargo run --locked --example dashboard
```

Try `/ping` and `/dashboard`. The latter returns a private link to `/guilds/{guild_id}`. Anyone can construct that URL, so enforce login and permissions on the server. After testing, stop the process and run `unset DISCORD_TOKEN`.

### If commands are missing

- Look for the verification line with your application and guild IDs. The example discovers the application from the token, upserts both names and checks the returned command types and names. A failed upsert can leave the set partially updated. Fix the error and rerun registration.
- If the IDs differ, check which test app is installed and which environment the host supplied. If verification succeeded, check command permissions for the user and channel. If commands appear but time out, check that the Gateway process is still running and the portal's Interactions Endpoint URL is empty.
- `Bot::run()` recognizes `--register` for guild upserts. `Bot::start()` only runs the Gateway. The example explicitly separates registration, verification and startup. Production global upserts use `register_global(app_id)` and read-back uses `list_application_commands(app_id)`. Both are separate from this demo. Avoid registering on each restart or shard.

## Add Cordforge to another repository

Use this Git revision for the API described here. The private repository requires read access for developers and CI. Configure a credential helper or deploy key outside the source tree. Commit the consuming project's Cargo.lock.

```toml
[dependencies]
cordforge = { git = "https://github.com/sayrzs/discord-library.git", rev = "73486e75c7c63a8e9eac8350e97b558b982eef0b", default-features = false }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

For a sibling checkout, replace the Cordforge line with `cordforge = { path = "../discord-library", default-features = false }`. The examples below use JSON. Enable `models` for typed responses, or `redis` for shared cooldowns, caching and global HTTP pacing. You can generate the full Rust API reference inside the library checkout with `cargo doc --locked --all-features --no-deps --open`.

### Configuration contract for the application

| Variable | Consumer | Purpose |
| --- | --- | --- |
| `DISCORD_TOKEN` | Bot | Bot token from the portal |
| `GUILD_ID` | Guild registration and check | Development server only |
| `DASHBOARD_URL` | Bot | Public HTTPS origin for links |
| `APPLICATION_ID` | Dashboard | Discord OAuth client ID for the same application |
| `DISCORD_CLIENT_SECRET` | Dashboard | Server-side OAuth client secret |
| `DISCORD_REDIRECT_URI` | Dashboard | Exact registered callback, e.g. `https://dashboard.example.org/auth/discord/callback` |
| `DATABASE_URL` | Settings service | PostgreSQL connection for durable settings and audit records |
| `SESSION_SECRET` | Dashboard | Secret for the application's session middleware |
| `REDIS_URL` | Optional shared cache | Separate namespaces per environment and application |

Only the first three variables apply to the demo. Cordforge does not load a dotenv file or configure a web framework. Keep secrets in the host's secret store and put only placeholder values in source control.

## Sign in with Discord

Register the exact callback under OAuth2 in the portal. Use the authorization code grant on a confidential backend. The following two functions run in different requests. The [OAuth module](../src/oauth.rs) includes a Rustdoc example for this flow.

```rust
use cordforge::{Result, Value, oauth::{OAuth, Pending, Token}};

fn login(oauth: &OAuth) -> Result<(String, Pending)> {
    let (url, pending) = oauth.authorize_pkce(&["identify", "guilds"])?;
    Ok((url.to_string(), pending))
}

async fn callback(
    oauth: &OAuth, pending: Pending, state: &str, code: &str,
) -> Result<(Token, Value, Value)> {
    let token = oauth.exchange(pending, state, code).await?;
    let user = token.http()?;
    let identity = user.get_my_user().send().await?;
    let guilds = user.list_my_guilds().send().await?;
    Ok((token, identity, guilds))
}
```

1. Construct `OAuth::new(client_id, client_secret, redirect_uri)?` at startup. At login, store the opaque `Pending` under the initiating browser's server-side session with a short expiry. Redirect to the returned URL. `Pending` contains state and the verifier. It has no serialization API. A simple deployment can use a bounded, expiring in-memory store and restart login if it is lost. For multiple replicas, route callbacks to the same session owner or implement a shared login service.
2. On callback, take and remove that pending entry atomically. Reject missing, expired or reused entries. Handle denial without exchanging a code. `exchange` verifies state and includes the verifier when PKCE was used. Keep the token server-side and return only sanitized data to the browser. Refresh with `oauth.refresh(refresh_token)` before expiry, persist any replacement token and revoke on sign-out. Destroy the local session even if revocation fails.
3. Use a rotated opaque session ID in a Secure, HttpOnly, SameSite=Lax cookie for the top-level callback. Protect state-changing requests with CSRF validation and origin checks. Redact auth headers, cookies, callback queries and Discord payloads from logs. Accept only validated local return paths.
4. Keep `authorize` for existing non-PKCE integrations. Discord excludes `role_connections.write` from PKCE. This helper uses client credentials on the server even with PKCE.

## Authorize the selected guild

For the server settings screen, read guilds using the signed-in user's bearer client. Filter by owner, Administrator or Manage Guild. Apply this check server-side to the requested guild, including on direct API calls. Discord sends permissions as a decimal string. Avoid floating-point parsing and JavaScript number coercion.

```rust
use cordforge::Value;

fn can_manage(guild: &Value, requested: &str) -> bool {
    const ADMINISTRATOR: u64 = 1 << 3;
    const MANAGE_GUILD: u64 = 1 << 5;
    let bits = guild["permissions"].as_str()
        .and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    guild["id"].as_str() == Some(requested)
        && (guild["owner"] == true || bits & (ADMINISTRATOR | MANAGE_GUILD) != 0)
}
```

Only pass entries from Discord's authenticated guild response into this function. Separately verify bot installation using the bot's `get_guild(id)` request or an authenticated service that tracks installation. Validate channels with `list_guild_channels(id)`, including channel-specific access before sending. Recheck on writes and deny access if checks fail. A cached server list is suitable for the picker. It cannot grant ongoing write access.

## Tickets and moderation

Use [setup.rs](../examples/setup.rs) as a UI reference. Its ticket and anti-nuke screens are previews. The application must supply the database, policy checks, Discord writes, background jobs and failure recovery. The [generated REST client](../src/routes.rs) exposes the following methods on `Http`. Run mutations with bot credentials after checking the requesting user independently.

| Operation | Cordforge methods | Check before writing |
| --- | --- | --- |
| Publish or refresh a panel | `send_card`, `update_message` | Check the destination and preserve the original panel message ID. |
| Create a ticket | `create_guild_channel`, `get_channel` | Validate the category, member and team. Include private overwrites on creation. Check Manage Channels and the permissions being granted or denied. |
| Change access or lock | `set_channel_permission_overwrite`, `delete_channel_permission_overwrite` | Check Manage Roles and the exact channel. Preserve unrelated allow and deny bits. |
| Close or reopen | `update_channel`, `set_channel_permission_overwrite` | Check team membership and ticket state. Keep deletion a separate confirmed action. |
| History and purge | `list_messages`, `bulk_delete_messages`, `delete_message` | Check visibility and message history. Require Manage Messages for staff purge. Bulk batches take 2–100 unique eligible IDs younger than two weeks. |
| Timeout or clear | `update_guild_member` | Require Moderate Members. Set `communication_disabled_until` to an ISO timestamp up to 28 days ahead or null to clear. Owners and administrators cannot be timed out. |
| Kick | `delete_guild_member` | Check Kick Members and both actor and bot hierarchy. |
| Ban or unban | `ban_user_from_guild`, `get_guild_ban`, `unban_user_from_guild` | Check Ban Members and target eligibility. Verify the current ban before lifting it. |
| AutoMod | `list_auto_moderation_rules`, `create_auto_moderation_rule`, `update_auto_moderation_rule`, `delete_auto_moderation_rule` | Require Manage Guild. Validate trigger and action combinations and any additional permissions. Only manage rules linked to this application. |
| Anti-nuke | `list_guild_audit_log_entries` and `GUILD_AUDIT_LOG_ENTRY_CREATE` | Check View Audit Log and the Guild Moderation intent for events. Attribute actions by audit entry ID, executor and target. |
| Self-roles and rewards | `add_guild_member_role`, `delete_guild_member_role` | Check Manage Roles, the bot's highest role and the server's approved role list. Reject managed and privileged roles. |

### Keep tickets private across restarts

1. Save each published panel under its guild, channel and message ID. Route a stable ID such as `component:ticket-open` with [Bot::on](../src/bot.rs). Read the selected type with `ctx.selected_values()` and resolve it against that panel. A selection does not authorize an action.
2. Open the intake modal as the first response. Bind the pending submission to the user, guild, panel, selected type and expiry. On submit, acknowledge privately, consume the pending record once and reserve a ticket in a short database transaction. Enforce the configured open-ticket limit inside the transaction.
3. Create the channel after committing the reservation. Use a non-sensitive ticket reference to reconcile an uncertain result. Verify visibility before posting form details. If the operation times out, reconcile first. Show staff any unresolved reservations.
4. Save the channel ID, status and revision. For claims, update only an open unassigned ticket at the expected revision. If another agent won, show the current assignee. Reauthorize close, reopen and transcript access independently. Keep ticket and moderation content out of general settings history.

### Separate authority from a dashboard login

Server configuration, ticket access, moderation and applicant access have different policies. A sign-in establishes identity. Require current team and channel authorization for ticket content and action-specific permissions for each sanction. On supported Discord mutations, use `.reason(...)` with a short case reference. Keep private evidence in the restricted case record. A warning is an application record. A Discord ban also requires a confirmed API result.

For a banned applicant, use a separate signed-in route that matches the Discord identity to the case target, even after guild membership ends. Return only the applicant's own submission and public decision. Keep other applicants, staff notes and server settings inaccessible. Require a separate authorized action to lift a sanction.

## Share one settings service

A useful first test is changing the guide title in the browser, running `/guide`, editing the title through `/setup` and reloading the browser. Store settings and audit entries by guild. Require the previous revision on every update. If two admins save at once, one write succeeds and the other gets a conflict with its draft intact.

| Task | Cordforge API | Working reference |
| --- | --- | --- |
| Commands and registration | `Bot::command`, `application`, `definitions`, `register_guild` | [Dashboard](../examples/dashboard.rs), [choices](../examples/choices.rs) |
| Route interactions | `on("component:edit", ...)`, `on("modal:guide", ...)` | [Router](../src/bot.rs), [setup](../examples/setup.rs) |
| Private cards and modals | `ctx.card`, `ctx.open_modal`, `ctx.answer`, `ctx.selected_values` | [Studio](../examples/studio.rs) |
| Slow work | `ctx.defer(true)` then `ctx.edit_reply(message(blocks)?)` | [Interaction helpers](../src/interactions.rs) |
| Discord resources | `Http::bot`, `Token::http`, `send`, `decode` | [REST methods](../src/routes.rs), [resource cache](../src/managers.rs) |
| Cache and limits | `Cache::connect`, `acquire`, `publish`, `Http::share_limits` | [Redis](../examples/redis.rs) |

Here is a private response handler for a guide. Call it with validated settings from your service. Use this direct reply only when the settings are immediately available.

```rust
use cordforge::{Result, bot::Context, components::{container, text}};

async fn guide(ctx: Context, title: &str, body: &str, accent: u32) -> Result<()> {
    let heading = text(&format!("## {title}"));
    let card = container(vec![heading, text(body)], Some(accent));
    ctx.card(vec![card], true).await
}
```

Acknowledge within three seconds. A modal must be the initial response to the interaction that opens it. Use a fresh acknowledgement for its submission. Persistent controls need registered handlers and durable state. One-shot collectors expire and are lost on restart.

`Bot::start` uses Discord's recommended shard count in one process. It does not read a `SHARD_COUNT` variable. The low-level `Gateway::shard(index, total)?.run(tx)` path needs your own coordination across processes. Shared Redis HTTP pacing does not coordinate Gateway Identify. Build release binaries in CI for the host's target and run them directly on restart.

## Sources

[Channel creation](https://docs.discord.com/developers/resources/guild#create-guild-channel) · [Member moderation](https://docs.discord.com/developers/resources/guild#modify-guild-member) · [Bulk deletion](https://docs.discord.com/developers/resources/message#bulk-delete-messages) · [AutoMod](https://docs.discord.com/developers/resources/auto-moderation) · [Audit log events](https://docs.discord.com/developers/events/gateway-events#guild-audit-log-entry-create)

[Discord OAuth2 and PKCE](https://docs.discord.com/developers/topics/oauth2) · [Current user guilds](https://docs.discord.com/developers/resources/user#get-current-user-guilds) · [Permissions](https://docs.discord.com/developers/topics/permissions) · [Application commands](https://docs.discord.com/developers/interactions/application-commands) · [Interactions](https://docs.discord.com/developers/interactions/receiving-and-responding) · [Gateway](https://docs.discord.com/developers/events/gateway) · [OWASP session management](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)
