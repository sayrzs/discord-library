# Components V2

The [Discord component reference](https://docs.discord.com/developers/components/reference) and [OpenAPI preview](https://github.com/discord/discord-api-spec) were checked on December 26, 2026. The table covers all 24 listed component types. Use `cordforge::components::*` to import the constructors, enums and chainable ComponentExt methods. Builders return serde_json values and move child arrays into their parent.

## Try the two setup screens

Use a test guild with the bot installed and set DISCORD_TOKEN and GUILD_ID in your shell. Optionally set DASHBOARD_URL to your HTTPS dashboard. The dashboard button stays hidden without a URL.

```bash
cargo run --example setup -- --register
cargo run --example setup
```

Registration upserts the two command names in the selected guild. Use a separate development bot if your existing bot already uses those names.

- **/ticket-setup** opens a private ticket card. Select an existing type or create one. The modal takes a name, category, team roles, log channel and color. The preview uses the submitted accent and shows the selected settings. Send a panel previews the member view privately.
- **/antinuke** opens a private settings demo. Try Quick start, Channels, Other numbers, Trusted users and the permission warning. Buttons and selects demonstrate interaction routing. Changes affect the preview only. No configuration is saved, and no real moderation, channel creation or permission changes occur.

See [setup.rs](../examples/setup.rs) for the event handlers. Also see [studio.rs](../examples/studio.rs) for overflow menus and collapsibles.

## Builder reference

| Type | Constructor | Useful options and placement |
| --- | --- | --- |
| 1 | row | Up to five buttons or overflow menus, or one select |
| 2 | button, emoji_button, link, premium | Style, emoji, custom_emoji, disabled |
| 3 | string_select, option | description, selected, placeholder, choices |
| 4 | input | prefill, length_range, placeholder, required |
| 5 | select with Select::User | defaults using DefaultValue::User |
| 6 | select with Select::Role | defaults using DefaultValue::Role |
| 7 | select with Select::Mentionable | User and role defaults |
| 8 | select with Select::Channel | channel_types and channel defaults |
| 9 | section | One to three text displays and an accessory |
| 10 | text | Markdown in messages and modals |
| 11 | thumbnail | thumbnail_size, description, spoiler |
| 12 | gallery, media | One to ten items with descriptions and spoilers |
| 13 | file | References a matching uploaded filename |
| 14 | separator | Small or large spacing, optional divider |
| 17 | container | Optional RGB accent and spoiler |
| 18 | label | Wrap one modal field and add description |
| 19 | upload | file_types, required, choices |
| 21 | radio | Two to ten options with up to one default |
| 22 | checkboxes | One to ten options with selection range |
| 23 | checkbox | Boolean default, no required flag |
| 24 | collapsible, fold | expanded and description per item |
| 25 | overflow, group | group_title and up to eight actions total |
| 26 | action, danger_action, action_link | description, disabled, emoji |
| 28 | color_picker | default_color and required |

## Send a card or open a modal

```rust
use cordforge::{bot::Context, components::*, Result};

async fn evidence(ctx: Context) -> Result<()> {
    ctx.open_modal("evidence", "Attach evidence", vec![
        label("Files", upload("proof").choices(1, 3)
            .file_types(&["image", "video", ".pdf"])),
        label("Accent", color_picker("color").default_color(0x6E8ADF)),
    ]).await
}
```

On submission, use `ctx.uploaded("proof")` for selected attachment metadata and `ctx.answer("color")` for the RGB integer. A null value, zero, false and a missing field are distinct. File type filters match extensions only. Validate the actual content before processing uploads.

Use `ctx.card(blocks, true)` for an ephemeral response or `ctx.update_card(blocks)` to edit the initiating message. Select handlers read `ctx.selected_values()`. For a regular channel, call `http.send_card(channel, blocks)?.file("report.csv", bytes).send().await?`. Use `http.webhook_card(id, token, blocks)?` for a webhook. Webhooks without application ownership support only non-interactive components.

A V2 message uses the 32768 flag, disables automatic mentions by default, and cannot mix legacy content, embeds, stickers or polls into the layout. The V2 flag cannot be removed once set. Expose attachments with a file or media component. Use unique custom IDs. A message supports 40 components total, including nested children. Text displays share a 4,000-character budget. A modal has one to five top-level children. Use labels for modal inputs. Disabled controls are invalid inside modals.

## Website previews

[Component embeds](https://docs.discord.com/developers/link-previews/component-embeds) are a separate display-only format. Use one container with text, sections, thumbnails, galleries, separators, collapsibles, link buttons and overflow menus. Each menu entry must use `action_link` (style 3). Regular actions with custom IDs are for bot messages. The same link and gallery limits apply inside folds. Keep media URLs public. Use `component_embed` for external JSON or generate an inline tag:

```rust
use cordforge::components::*;
let tag = embed_script(container(vec![
    text("## Release notes"),
    collapsible(vec![fold("Changes", vec![
        text("New dashboard sign-in and link menus."),
    ])]),
    row(vec![overflow(vec![group(vec![
        action_link("https://example.org/releases", "Read more"),
        action_link("https://example.org/docs", "Documentation"),
    ])])]),
], Some(0x5865F2)))?;
```

Place the tag in the server-rendered HTML head with Open Graph fallback tags. The helper escapes opening angle brackets and enforces 3,000 serialized bytes and ten gallery items across the whole preview. Discord determines remote media availability and final rendering.
