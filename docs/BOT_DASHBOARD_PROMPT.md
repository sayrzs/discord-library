# Build a custom Discord bot and dashboard with Cordforge

Copy the block below into a coding agent that has read access to [Cordforge](https://github.com/sayrzs/discord-library) and write access to your application project. Replace the first two lines if you already have a name or feature in mind. The default project gives members a server guide that admins can edit from Discord or the web.

```text
Project name: use the existing application name, or Guild Guide for a new project.
First feature: a per-server guide with a title, Markdown body, accent color and optional support channel.

Build the working Discord bot and web dashboard in the application repo. Keep Cordforge as a dependency. Inspect existing code and instructions first, preserve unrelated work and keep existing environment variable names. For an empty project, create a Rust 2024 workspace with bot, dashboard and shared crates. Deliver the implementation, tests and a runnable handoff. Make reversible decisions and document them. Use a separate development application for live tests. Leave production credentials, global registration and deployment untouched.

Read these sources before writing Discord code. If the private repo is unavailable, ask for read access or a local checkout. Never put credentials into a Git URL.
- https://github.com/sayrzs/discord-library/blob/main/docs/DASHBOARD.md
- https://github.com/sayrzs/discord-library/blob/main/docs/COMPONENTS.md
- https://github.com/sayrzs/discord-library/blob/main/docs/FEATURES.md
- https://github.com/sayrzs/discord-library/blob/73486e75c7c63a8e9eac8350e97b558b982eef0b/examples/dashboard.rs
- https://github.com/sayrzs/discord-library/blob/73486e75c7c63a8e9eac8350e97b558b982eef0b/examples/setup.rs
- https://github.com/sayrzs/discord-library/blob/73486e75c7c63a8e9eac8350e97b558b982eef0b/src/oauth.rs
- https://github.com/sayrzs/discord-library/blob/73486e75c7c63a8e9eac8350e97b558b982eef0b/src/bot.rs
- https://github.com/sayrzs/discord-library/blob/73486e75c7c63a8e9eac8350e97b558b982eef0b/src/routes.rs

Use this exact Cordforge 0.4.0 Cargo dependency, or the equivalent local checkout if the project vendors its dependencies.

cordforge = { git = "https://github.com/sayrzs/discord-library.git", rev = "73486e75c7c63a8e9eac8350e97b558b982eef0b", default-features = false }

Pin the same version across bot and dashboard. Commit the application lockfile. Use cordforge as the only Discord SDK. Verify method signatures at the pinned revision. For missing routes, check the official Discord docs and use a fixed, reviewed Http::raw path only if necessary. Keep Discord requests on the server. Use Tokio, Axum and PostgreSQL unless the project already has equivalent infrastructure. Add only dependencies needed for storage, the web app, testing and operations. Keep voice, media, webhooks and Redis off unless a real requirement calls for them.

Build one feature end to end first
1. The admin signs in with Discord, chooses a server they manage, edits a guide, sees a preview and saves. The next /guide in that server reflects the saved revision without restarting. Another server stays unchanged. After a restart the settings persist.
2. Share one validation, authorization policy and settings service between the bot and web handlers. Store guild IDs as decimal strings at the web boundary. Key all queries by guild ID. Provide migrations for settings with revision, updated_by and updated_at, plus an audit table. Perform a version-checked write and its audit insert in one transaction. Reject stale edits with 409 and preserve drafts. Handle the first concurrent insert safely. Use sane field limits and validate support channel membership, visibility and permissions.
3. Default to reading PostgreSQL directly. If caching is justified, use a short TTL, versioned invalidation after commit and database fallback. Keep durable data out of pub/sub. Document consistency and outage behavior.

Bot
- Use Gateway interactions and Bot::from_env(). Define /ping, /guide, /dashboard and /setup. Adapt /guide and its fields to the selected feature. /ping replies promptly with the shard ID. Label any measured latency precisely. /guide renders the current settings privately, with a helpful empty state. /dashboard links to the configured HTTPS origin at /guilds/{guild_id}. The URL conveys no authority. /setup shows a private settings card to authorized managers only. Handle DMs and permission failures gracefully.
- Build with cordforge::components and Context. For /setup use a section with an Edit button and a channel select. Open a modal as the button's first response with labeled text inputs and a color picker. Handle submissions, preserve RGB zero, validate lengths and use the same revision check as the dashboard. Bind edits to the guild, user and revision, expire them and reject replay. Recheck permissions on every write. Use stable registered custom IDs for persistent controls. Collectors are suitable for short-lived interactions only.
- Use ctx.card(blocks, true) or defer privately within three seconds and edit the original with components::message. Acknowledge each interaction once. Disable automatic mentions. Avoid logging interaction bodies. Keep the Guilds intent unless a feature needs more. Never request Administrator just for convenience.
- Implement a separate register-guild command and a read-only check command. Discover the application ID from the bot token. Upsert the declared commands for GUILD_ID and fetch them back. Compare expected type and name plus relevant options. Refuse registration if a configured APPLICATION_ID differs from the discovered ID. Report missing or mismatched commands and exit nonzero. Preserve unrelated commands. Normal startup must never sync commands. Keep any global deployment command explicit and separate.
- Run one automatic Gateway shard group initially. Use Discord's recommended count. Do not start a copy of every shard per web replica. Reuse cloned HTTP clients, bound concurrent work, deduplicate side effects and handle Discord 429s without an extra blind retry loop.

Dashboard
- Serve a responsive web app with sign-in, server picker, guide editor, live preview, revision history and sign-out. Prefer the existing design system or simple server-rendered pages with progressive enhancement. On desktop, place the guide fields beside the live Discord card. On mobile, give the preview its own tab and keep Save within reach. Give each screen one clear primary action. Add keyboard navigation, visible focus, contrast and mobile layouts. Preview user content safely. Include loading, empty, forbidden, disconnected, validation, save conflict, retry and unsaved change states. Use real server data. Keep fixtures in tests or explicitly labeled development mode.
- Use OAuth::authorize_pkce with identify and guilds. Store Pending in a short-lived server-side session bound to the browser. Consume it once on callback with exchange. Protect session cookies, rotate after login, validate CSRF and origin on writes, refresh tokens server-side and revoke on logout. Never expose a bot token, client secret, OAuth token or raw session ID in frontend data, URLs or logs.
- With Token::http fetch the identity and guilds. Require ownership, Administrator or Manage Guild, and confirm the bot is installed. Enforce access on the backend for each protected route and revalidate on writes. Deny when Discord permissions cannot be established. Treat client-supplied IDs, redirects, roles and permission bits as untrusted. Keep the bot token in the bot process if using separate services. Provide a narrow authenticated internal interface for installation and channel checks.
- Use GET /auth/discord, GET /auth/discord/callback, POST /logout, GET /guilds, GET /guilds/{id}, GET and PUT /api/guilds/{id}/guide, and GET /api/guilds/{id}/history or the project's equivalents. Return only required fields. Rate limit login and writes. Include health and readiness endpoints that reveal no secrets.

Verify before handing off
- Add unit tests for validation, permission bits, modal responses and V2 payloads. Integration-test migrations, two isolated guilds, stale writes, duplicate interactions, permission loss, missing bot, OAuth state mismatch and replay. Mock Discord for CI. Browser-test login with a test provider, save, reload, rejected writes and the narrow mobile layout. Demonstrate a dashboard edit changing the bot response and the reverse.
- Run formatting, Clippy with warnings denied, tests, production builds and browser checks. Add GitHub Actions for repeatable checks. Provide a secret-free .env.example, migration commands, Discord portal settings, install scopes, local startup, guild verification, release build and rollback instructions. Build once for the target host and run the binary on restarts.
- Return the changed files, command list, screenshots from the actual UI, test results and any unverified live steps. If credentials are unavailable, finish all local and mocked checks and state exactly what remains. Never claim a live test, production scale or deployment without evidence.
```

For installation, API examples and troubleshooting see the [Cordforge dashboard guide](DASHBOARD.md).
