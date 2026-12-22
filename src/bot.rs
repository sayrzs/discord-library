//! Route slash commands, component interactions, modal submissions and message commands.
use crate::{
    Error, Http, Result, Value,
    gateway::{Event, Gateway},
    interactions, json,
};
use std::{collections::HashMap, future::Future, pin::Pin, sync::Arc};
use tokio::{sync::mpsc, task::JoinSet};
type Handler =
    Arc<dyn Fn(Context) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> + Send + Sync>;
pub struct Context {
    pub http: Http,
    pub event: Event,
}
impl Context {
    /// Present a validated Components V2 modal as this interaction's first response.
    pub async fn open_modal(&self, id: &str, title: &str, fields: Vec<Value>) -> Result<()> {
        self.respond(crate::components::modal(id, title, fields)?)
            .await
    }
    /// Replace the card that triggered a button or menu interaction.
    pub async fn update_card(&self, blocks: Vec<Value>) -> Result<()> {
        self.respond(interactions::update(crate::components::message(blocks)?))
            .await
    }
    pub fn selected_values(&self) -> &[Value] {
        self.event.data["data"]["values"]
            .as_array()
            .map_or(&[], Vec::as_slice)
    }
    pub fn answer(&self, id: &str) -> Option<&Value> {
        interactions::answer(&self.event.data["data"], id)
    }
    pub fn uploaded(&self, id: &str) -> Vec<&Value> {
        interactions::uploaded(&self.event.data["data"], id)
    }

    /// Reply privately to the current interaction.
    pub async fn private(&self, text: &str) -> Result<()> {
        self.reply(
            json!({"content":text,"allowed_mentions":{"parse":[]}}),
            true,
        )
        .await
    }
    pub async fn card(&self, blocks: Vec<Value>, private: bool) -> Result<()> {
        self.reply(crate::components::message(blocks)?, private)
            .await
    }
    pub async fn defer(&self, private: bool) -> Result<()> {
        self.respond(interactions::defer(private)).await
    }
    fn webhook(&self) -> Result<(&str, &str)> {
        let d = &self.event.data;
        Ok((
            d["application_id"]
                .as_str()
                .ok_or(Error::Invalid("application ID"))?,
            d["token"]
                .as_str()
                .ok_or(Error::Invalid("interaction token"))?,
        ))
    }
    pub async fn edit_reply(&self, data: Value) -> Result<()> {
        let (app, token) = self.webhook()?;
        self.http
            .update_original_webhook_message(app, token)
            .json(data)
            .discard()
            .await
    }
    pub async fn original_reply(&self) -> Result<Value> {
        let (app, token) = self.webhook()?;
        self.http
            .get_original_webhook_message(app, token)
            .send()
            .await
    }
    pub async fn delete_reply(&self) -> Result<()> {
        let (app, token) = self.webhook()?;
        self.http
            .delete_original_webhook_message(app, token)
            .discard()
            .await
    }
    pub async fn follow_up(&self, mut data: Value, private: bool) -> Result<Value> {
        let (app, token) = self.webhook()?;
        if !data.is_object() {
            return Err(Error::Invalid("follow-up message"));
        }
        if private {
            data["flags"] = json!(data["flags"].as_u64().unwrap_or(0) | 64)
        }
        self.http
            .execute_webhook(app, token)
            .query("wait", true)
            .json(data)
            .send()
            .await
    }
    pub fn target_id(&self) -> Option<&str> {
        self.event.data["data"]["target_id"].as_str()
    }
    pub fn subcommand(&self) -> Option<&str> {
        let arg = &self.event.data["data"]["options"][0];
        match arg["type"].as_u64() {
            Some(1) => arg["name"].as_str(),
            Some(2) => arg["options"][0]["name"].as_str(),
            _ => None,
        }
    }
    pub fn focused(&self) -> Option<(&str, &Value)> {
        fn find(data: &Value) -> Option<(&str, &Value)> {
            for arg in data["options"].as_array()? {
                if arg["focused"] == true {
                    return Some((arg["name"].as_str()?, arg.get("value")?));
                }
                if let Some(found) = find(arg) {
                    return Some(found);
                }
            }
            None
        }
        find(&self.event.data["data"])
    }
    pub fn field(&self, id: &str) -> Option<&Value> {
        interactions::submitted(&self.event.data["data"], id)
    }
    pub fn user_id(&self) -> Option<&str> {
        let d = &self.event.data;
        d["member"]["user"]["id"]
            .as_str()
            .or_else(|| d["user"]["id"].as_str())
            .or_else(|| d["author"]["id"].as_str())
    }
    pub fn option(&self, name: &str) -> Option<&Value> {
        fn find<'a>(data: &'a Value, name: &str) -> Option<&'a Value> {
            for item in data["options"].as_array()? {
                if item["name"] == name && item.get("value").is_some() {
                    return item.get("value");
                }
                if let Some(v) = find(item, name) {
                    return Some(v);
                }
            }
            None
        }
        find(&self.event.data["data"], name)
    }

    pub async fn respond(&self, body: Value) -> Result<()> {
        interactions::respond(&self.http, &self.event.data, body)?
            .discard()
            .await?;
        Ok(())
    }
    pub async fn reply(&self, data: Value, private: bool) -> Result<()> {
        if self.event.name == "INTERACTION_CREATE" {
            return self.respond(interactions::reply(data, private)).await;
        }
        if private {
            return Err(Error::Invalid("ephemeral messages require an interaction"));
        }
        let id = self.event.data["channel_id"]
            .as_str()
            .ok_or(Error::Invalid("channel id"))?;
        self.http.create_message(id).json(data).discard().await?;
        Ok(())
    }
    pub async fn say(&self, text: &str) -> Result<()> {
        self.reply(
            json!({"content":text,"allowed_mentions":{"parse":[]}}),
            false,
        )
        .await
    }
}
pub struct Bot {
    #[cfg(feature = "voice")]
    voice: Option<crate::voice::Voice>,
    http: Http,
    intents: u64,
    prefix: String,
    handlers: HashMap<String, Handler>,
    specific: [HashMap<String, Handler>; 7],
    commands: Vec<Value>,
}
const KINDS: [&str; 7] = [
    "slash",
    "component",
    "autocomplete",
    "modal",
    "prefix",
    "user",
    "message",
];
impl Bot {
    #[cfg(feature = "voice")]
    pub fn voice(mut self, voice: crate::voice::Voice) -> Self {
        self.voice = Some(voice);
        self
    }
    pub fn register(self, install: impl FnOnce(Self) -> Self) -> Self {
        install(self)
    }
    pub fn from_env() -> Result<Self> {
        Self::new(
            &std::env::var("DISCORD_TOKEN").map_err(|_| Error::Invalid("missing DISCORD_TOKEN"))?,
        )
    }
    /// Register guild commands only when explicitly passed --register, otherwise connect.
    pub async fn run(self) -> Result<()> {
        if std::env::args_os().any(|arg| arg == "--register") {
            let guild =
                std::env::var("GUILD_ID").map_err(|_| Error::Invalid("missing GUILD_ID"))?;
            let app = self.http.get_my_application().send().await?;
            self.register_guild(
                app["id"].as_str().ok_or(Error::Invalid("application ID"))?,
                &guild,
            )
            .await
        } else {
            self.start().await
        }
    }
    pub fn ping(self) -> Self {
        self.command("ping", "Check the bot", |ctx| async move {
            ctx.say("Pong!").await
        })
    }

    pub fn new(token: &str) -> Result<Self> {
        Ok(Self {
            #[cfg(feature = "voice")]
            voice: None,
            http: Http::bot(token)?,
            intents: 1,
            prefix: "!".into(),
            handlers: HashMap::new(),
            specific: Default::default(),
            commands: vec![],
        })
    }
    pub fn intents(mut self, bits: u64) -> Self {
        self.intents = bits;
        self
    }
    pub fn prefix(mut self, value: &str) -> Self {
        self.prefix = value.into();
        self
    }
    pub fn http(&self) -> &Http {
        &self.http
    }
    /// Keys include READY, slash:ping, prefix:ping, component:open, modal:form and autocomplete:name.
    pub fn on<F, Fut>(mut self, key: &str, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let handler: Handler = Arc::new(move |ctx| Box::pin(handler(ctx)));
        if let Some((kind, id)) = key.split_once(':')
            && let Some(n) = KINDS.iter().position(|k| *k == kind)
        {
            self.specific[n].insert(id.into(), handler);
        } else {
            self.handlers.insert(key.into(), handler);
        }
        self
    }
    pub fn command<F, Fut>(mut self, name: &str, description: &str, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        self.commands
            .retain(|v| v["type"] != 1 || v["name"] != name);
        self.commands
            .push(json!({"type":1,"name":name,"description":description}));
        self.on(&format!("slash:{name}"), handler)
    }
    /// Bind a validated slash command or context menu. Same-name commands of different types coexist.
    pub fn application<F, Fut>(
        mut self,
        command: crate::commands::Command,
        handler: F,
    ) -> Result<Self>
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let body = command.build()?;
        let kind = match body["type"].as_u64() {
            Some(2) => "user",
            Some(3) => "message",
            _ => "slash",
        };
        let key = format!("{kind}:{}", body["name"].as_str().unwrap());
        self.commands
            .retain(|item| item["name"] != body["name"] || item["type"] != body["type"]);
        self.commands.push(body);
        Ok(self.on(&key, handler))
    }
    pub fn definitions(&self) -> &[Value] {
        &self.commands
    }
    /// Explicit global upserts. The --register CLI flag stays guild-only.
    pub async fn register_global(&self, app: &str) -> Result<()> {
        for cmd in &self.commands {
            self.http
                .create_application_command(app)
                .json(cmd.clone())
                .discard()
                .await?;
        }
        Ok(())
    }
    /// Upsert declared commands individually. Unrelated guild commands are left intact.
    pub async fn register_guild(&self, app: &str, guild: &str) -> Result<()> {
        for cmd in &self.commands {
            self.http
                .create_guild_application_command(app, guild)
                .json(cmd.clone())
                .discard()
                .await?;
        }
        Ok(())
    }
    fn key<'a>(&self, e: &'a Event) -> Option<(usize, &'a str)> {
        let d = &e.data;
        match e.name.as_str() {
            "INTERACTION_CREATE" => {
                let (index, key) = match d["type"].as_u64()? {
                    2 => (
                        match d["data"]["type"].as_u64() {
                            Some(2) => 5,
                            Some(3) => 6,
                            _ => 0,
                        },
                        "name",
                    ),
                    3 => (1, "custom_id"),
                    4 => (2, "name"),
                    5 => (3, "custom_id"),
                    _ => return None,
                };
                Some((index, d["data"][key].as_str()?))
            }
            "MESSAGE_CREATE"
                if !self.specific[4].is_empty()
                    && d["author"]["bot"] != true
                    && d["webhook_id"].is_null() =>
            {
                Some((
                    4,
                    d["content"]
                        .as_str()?
                        .strip_prefix(&self.prefix)?
                        .split_whitespace()
                        .next()?,
                ))
            }
            _ => None,
        }
    }
    pub async fn start(self) -> Result<()> {
        let (tx, mut rx) = mpsc::channel::<Event>(1024);
        #[cfg(feature = "voice")]
        let intents = self.intents | if self.voice.is_some() { 1 << 7 } else { 0 };
        #[cfg(not(feature = "voice"))]
        let intents = self.intents;
        let mut connection = Gateway::new(self.http.clone(), intents);
        #[cfg(feature = "voice")]
        {
            connection.voice = self.voice.clone();
        }
        if !self.handlers.contains_key("*") {
            let mut events = std::collections::HashSet::from_iter(self.handlers.keys().cloned());
            if !self.handlers.is_empty() || self.specific.iter().any(|map| !map.is_empty()) {
                events.insert("INTERACTION_CREATE".into());
            }
            if !self.specific[4].is_empty() {
                events.insert("MESSAGE_CREATE".into());
            }
            #[cfg(feature = "voice")]
            if self.voice.is_some() {
                events.extend([
                    "VOICE_STATE_UPDATE".to_owned(),
                    "VOICE_SERVER_UPDATE".to_owned(),
                ]);
            }
            connection.filter = Some(Arc::new(events));
        }
        let gateway = connection.run_all(tx);
        tokio::pin!(gateway);
        let mut jobs = JoinSet::<Result<()>>::new();
        loop {
            tokio::select! {
                result = &mut gateway => return result,
                Some(event) = rx.recv(), if jobs.len() < 128 => {

                    let handler = self.key(&event)
                        .and_then(|(index,id)| self.specific[index].get(id))
                        .or_else(|| self.handlers.get(&event.name))
                        .or_else(|| self.handlers.get("*"));
                    if let Some(h) = handler {
                        jobs.spawn(h(Context { http: self.http.clone(), event }));
                    }
                }
                Some(outcome) = jobs.join_next(), if !jobs.is_empty() => match outcome {
                    Ok(Err(e)) => eprintln!("handler failed: {e}"),
                    Err(_) => eprintln!("handler task stopped"),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_commands_and_interactions() {
        let bot = Bot::new("fake")
            .unwrap()
            .on("prefix:ping", |_| async { Ok(()) });
        let route = |name: &str, data| {
            bot.key(&Event {
                name: name.into(),
                data,
                shard: 0,
                sequence: 0,
            })
            .map(|(index, id)| format!("{}:{id}", KINDS[index]))
        };
        for (kind, key) in [
            (2, "slash:studio"),
            (3, "component:choose"),
            (4, "autocomplete:studio"),
            (5, "modal:choose"),
        ] {
            assert_eq!(
                route(
                    "INTERACTION_CREATE",
                    json!({"type":kind,"data":{"name":"studio","custom_id":"choose"}})
                )
                .as_deref(),
                Some(key)
            )
        }
        for (kind, key) in [(2, "user:Inspect"), (3, "message:Inspect")] {
            assert_eq!(
                route(
                    "INTERACTION_CREATE",
                    json!({"type":2,"data":{"type":kind,"name":"Inspect"}})
                )
                .as_deref(),
                Some(key)
            );
        }
        assert_eq!(
            route("MESSAGE_CREATE", json!({"content":"!ping test"})).as_deref(),
            Some("prefix:ping")
        );
        assert!(
            route(
                "MESSAGE_CREATE",
                json!({"content":"!ping","author":{"bot":true}})
            )
            .is_none()
        )
    }
}

#[cfg(test)]
mod context_tests {
    use super::*;
    #[test]
    fn nested_options_and_fields() {
        let ctx = Context {
            http: Http::bot("fake").unwrap(),
            event: Event {
                name: "INTERACTION_CREATE".into(),
                shard: 0,
                sequence: 1,
                data: json!({"member":{"user":{"id":"55"}},"data":{"options":[{"name":"color","options":[{"name":"red","value":12}]}],"components":[{"component":{"custom_id":"value","value":false}}]}}),
            },
        };
        assert_eq!(ctx.user_id(), Some("55"));
        assert_eq!(ctx.option("red"), Some(&json!(12)));
        assert_eq!(ctx.field("value").unwrap()["value"], false);
    }
}
