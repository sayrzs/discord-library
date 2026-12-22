//! Private Components V2 playground. No moderation, permission changes or public posts.
use cordforge::{
    Result, Value,
    bot::{Bot, Context},
    components::*,
};
const BRAND: u32 = 0x5865f2;

fn dashboard() -> Vec<Value> {
    std::env::var("DASHBOARD_URL")
        .ok()
        .filter(|url| url.starts_with("https://"))
        .map(|u| link(&u, "Dashboard"))
        .into_iter()
        .collect()
}
fn log_channel(id: &str) -> Value {
    select(id, Select::Channel)
        .channel_types(&[0, 5])
        .placeholder("Choose a log channel")
        .choices(0, 1)
}
fn ticket_card() -> Vec<Value> {
    let mut controls = vec![
        button("ticket-new", "New ticket type", Style::Secondary).emoji("➕"),
        button("ticket-panel", "Send a panel", Style::Primary),
    ];
    controls.extend(dashboard());
    vec![container(
        vec![
            text(
                "## 🎟️ Ticket setup\nCreate your ticket types, then preview the panel members use to open tickets.",
            ),
            separator(false),
            text("**3 ticket types** · 3 ready to use"),
            row(vec![
                string_select(
                    "ticket-pick",
                    vec![
                        option("Support", "Support"),
                        option("Billing", "Billing"),
                        option("Feedback", "Feedback"),
                    ],
                )
                .placeholder("Choose a ticket type to change it"),
            ]),
            row(controls),
            text("-# Private demo · settings are not saved"),
        ],
        Some(BRAND),
    )]
}
fn ticket_fields(name: &str) -> Vec<Value> {
    let mut title = input("name", false)
        .length_range(1, 60)
        .placeholder("For example: Support");
    if !name.is_empty() {
        title = title.prefill(name)
    }
    vec![
        label("Name", title),
        label(
            "Category",
            select("category", Select::Channel)
                .channel_types(&[4])
                .required(true),
        )
        .description("New tickets open in this category."),
        label(
            "Team roles",
            select("roles", Select::Role).choices(0, 10).required(false),
        )
        .description("They see tickets and answer them."),
        label("Log channel", log_channel("log").required(false))
            .description("Closed tickets are recorded here."),
        label(
            "Colour",
            color_picker("accent")
                .default_color(0x6e8adf)
                .required(false),
        )
        .description("The accent of the ticket message."),
    ]
}
fn ticket_summary(ctx: &Context) -> Vec<Value> {
    let name = ctx
        .answer("name")
        .and_then(Value::as_str)
        .unwrap_or("Support");
    let color = ctx
        .answer("accent")
        .and_then(Value::as_u64)
        .filter(|n| *n <= 0xffffff)
        .unwrap_or(0x6e8adf) as u32;
    let count = ctx
        .answer("roles")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let channel = |key| {
        ctx.answer(key)
            .and_then(|v| v[0].as_str())
            .map_or("None".into(), |id| format!("<#{id}>"))
    };
    vec![container(
        vec![
            text(&format!(
                "## 🎟️ {name}\nCategory · {}\nTeam roles · {count}\nLog channel · {}\nAccent · `#{color:06X}`",
                channel("category"),
                channel("log")
            )),
            text("-# Preview only · no channels were created"),
        ],
        Some(color),
    )]
}
fn levels() -> Vec<Value> {
    vec![
        option("Gentle", "gentle").description("Only flag clear attacks"),
        option("Normal, recommended", "normal")
            .description("Fits most servers")
            .selected(true),
        option("Strict", "strict").description("Detect slower attacks earlier"),
    ]
}
fn actions() -> Vec<Value> {
    vec![
        option("Take all their roles", "roles")
            .description("They stay in the server without power.")
            .selected(true),
        option("Kick", "kick").description("They can come back with an invite."),
        option("Ban", "ban").description("They cannot rejoin until unbanned."),
    ]
}
fn protection_fields() -> Vec<Value> {
    vec![
        label("How strict?", radio("level", levels())),
        label("What happens to an attacker?", radio("action", actions())),
        label("Log channel", log_channel("log").required(false))
            .description("Choose a private channel for your team."),
    ]
}
fn overview(on: bool) -> Vec<Value> {
    let mut controls = vec![button("quick", "Quick start", Style::Secondary)];
    controls.extend(dashboard());
    let (status, id, title) = if on {
        ("🟢 On · 6 of 6 protections", "off", "Turn off")
    } else {
        ("⚪ Off · no protections selected", "on", "Turn on")
    };
    vec![container(
        vec![
            section(
                vec![text(&format!(
                    "## 🛡️ Anti-nuke\nWatch for sudden changes made by admins.\n**{status}**"
                ))],
                button(id, title, Style::Secondary),
            ),
            separator(false),
            text(
                "**Channels** · 3 deleted or 5 created in 10s\n**Roles** · 2 deleted or 5 created in 10s\n**Bans** · 3 in 10s\n**Kicks** · 5 in 10s\n**Webhooks** · 2 in 10s\n**New bots** · unapproved additions",
            ),
            row(vec![
                string_select(
                    "protect",
                    vec![
                        option("Channels", "channels"),
                        option("Trusted people, bots and roles", "trusted"),
                        option("Permission warning example", "warning"),
                    ],
                )
                .placeholder("Open a protection or the trusted list"),
            ]),
            text("**Log channel** · attacks and actions appear here"),
            row(vec![log_channel("log-set")]),
            row(controls),
            text("-# Simulation only · no protections are applied"),
        ],
        Some(if on { BRAND } else { 0x808080 }),
    )]
}
fn back() -> Value {
    row(vec![button("home", "Back", Style::Secondary)])
}
fn detail(key: &str) -> Vec<Value> {
    let blocks = match key {
        "trusted" => vec![
            text(
                "## 🔑 Trusted people, bots and roles\nChoose who to exclude from this simulated protection.",
            ),
            row(vec![
                select("trusted", Select::Mentionable)
                    .choices(0, 10)
                    .placeholder("Select users or roles"),
            ]),
            back(),
        ],
        "warning" => vec![
            text(
                "## 🟡 Example permission warning\nMissing **View Audit Log**. A bot can only moderate roles below its own.",
            ),
            back(),
        ],
        _ => vec![
            text("## Channels\n**Limit** · Flag rapid changes to channels."),
            row(vec![string_select(
                "limit",
                vec![
                    option("5 deleted or 10 created in 10 seconds", "gentle").description("Gentle"),
                    option("3 deleted or 5 created in 10 seconds", "normal")
                        .description("Normal, recommended")
                        .selected(true),
                    option("2 deleted or 4 created in 30 seconds", "strict").description("Strict"),
                    option("Other numbers", "custom").description("Choose your own limits"),
                ],
            )]),
            text("**What happens to them**"),
            row(vec![string_select("action-set", actions())]),
            text("**Trusted only here**"),
            row(vec![select("trusted", Select::Mentionable).choices(0, 10)]),
            text("**Exempt channels and categories**"),
            row(vec![
                select("exempt", Select::Channel)
                    .channel_types(&[0, 2, 4, 5])
                    .choices(0, 10),
            ]),
            back(),
        ],
    };
    vec![container(blocks, Some(BRAND))]
}
async fn selection(ctx: Context) -> Result<()> {
    let count = ctx.selected_values().len();
    ctx.private(&format!(
        "Preview · {count} selected. No server settings changed."
    ))
    .await
}
#[tokio::main]
async fn main() -> Result<()> {
    let mut bot = Bot::from_env()?
        .command("ticket-setup", "Preview ticket setup", |ctx| async move {
            ctx.card(ticket_card(), true).await
        })
        .on("component:ticket-new", |ctx| async move {
            ctx.open_modal("ticket", "New ticket type", ticket_fields(""))
                .await
        })
        .on("component:ticket-pick", |ctx| async move {
            let name = ctx
                .selected_values()
                .first()
                .and_then(Value::as_str)
                .unwrap_or("");
            ctx.open_modal("ticket", "Edit ticket type", ticket_fields(name))
                .await
        })
        .on("modal:ticket", |ctx| async move {
            ctx.card(ticket_summary(&ctx), true).await
        })
        .on("component:ticket-panel", |ctx| async move {
            ctx.card(
                vec![
                    text("## Open a ticket\nChoose a topic to contact the team."),
                    row(vec![
                        button("sample", "Support", Style::Primary),
                        button("sample-billing", "Billing", Style::Secondary),
                        button("sample-feedback", "Feedback", Style::Secondary),
                    ]),
                ],
                true,
            )
            .await
        })
        .command("antinuke", "Preview anti-nuke settings", |ctx| async move {
            ctx.card(overview(true), true).await
        })
        .on("component:quick", |ctx| async move {
            ctx.open_modal("protection", "Quick start", protection_fields())
                .await
        })
        .on("modal:protection", |ctx| async move {
            let read = |id| ctx.answer(id).and_then(Value::as_str).unwrap_or("unset");
            ctx.private(&format!(
                "Preview · {} / {} · no action taken.",
                read("level"),
                read("action")
            ))
            .await
        })
        .on("component:protect", |ctx| async move {
            let key = ctx
                .selected_values()
                .first()
                .and_then(Value::as_str)
                .unwrap_or("channels");
            ctx.update_card(detail(key)).await
        })
        .on("component:limit", |ctx| async move {
            if ctx.selected_values().first().is_some_and(|v| v == "custom") {
                ctx.open_modal(
                    "limits",
                    "Custom limits",
                    vec![
                        label("Deleted", input("deleted", false).prefill("3")),
                        label("Created", input("created", false).prefill("5")),
                        label("Seconds", input("seconds", false).prefill("10")),
                    ],
                )
                .await
            } else {
                selection(ctx).await
            }
        })
        .on("modal:limits", |ctx| async move {
            let valid = ["created", "deleted", "seconds"].iter().all(|id| {
                ctx.answer(id)
                    .and_then(Value::as_str)
                    .is_some_and(|v| v.parse::<std::num::NonZeroU16>().is_ok())
            });
            ctx.private(if valid {
                "Valid preview limits. No changes applied."
            } else {
                "Use positive whole numbers up to 65535."
            })
            .await
        })
        .on("component:off", |ctx| async move {
            ctx.update_card(overview(false)).await
        })
        .on("component:on", |ctx| async move {
            ctx.update_card(overview(true)).await
        })
        .on("component:home", |ctx| async move {
            ctx.update_card(overview(true)).await
        });
    for key in ["log-set", "trusted", "exempt", "action-set"] {
        bot = bot.on(&format!("component:{key}"), selection)
    }
    for key in ["sample", "sample-billing", "sample-feedback"] {
        bot = bot.on(&format!("component:{key}"), |ctx| async move {
            ctx.private("Preview only. No ticket was opened.").await
        })
    }
    bot.run().await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_all_views() {
        for blocks in [
            ticket_card(),
            overview(true),
            overview(false),
            detail("trusted"),
            detail("channels"),
            detail("warning"),
        ] {
            message(blocks).unwrap();
        }
        for name in ["", "Billing"] {
            let v = modal("ticket", "New ticket type", ticket_fields(name)).unwrap();
            assert_eq!(v["data"]["components"][4]["component"]["default"], 0x6e8adf);
        }
        modal("protection", "Quick start", protection_fields()).unwrap();
    }
}
