//! Single-use Gateway interaction collectors, scoped to the initiating user and channel.
use crate::{Error, Http, Result, bot::Context, gateway::Event};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tokio::{
    sync::oneshot,
    time::{Instant, timeout_at},
};

struct Entry {
    kind: u64,
    user: String,
    channel: String,
    guild: Option<String>,
    deadline: Instant,
    sender: oneshot::Sender<Event>,
}
#[derive(Default)]
pub(crate) struct Registry(Mutex<HashMap<String, Entry>>);

/// Put id() on a button, select or modal before sending the response.
/// A match is delivered exclusively to this collector. Dropping it cancels the wait.
#[must_use]
pub struct Collector {
    http: Http,
    id: String,
    deadline: Instant,
    receiver: oneshot::Receiver<Event>,
}
impl Collector {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub async fn wait(mut self) -> Option<Context> {
        let event = timeout_at(self.deadline, &mut self.receiver)
            .await
            .ok()?
            .ok()?;
        Some(Context {
            http: self.http.clone(),
            event,
        })
    }
}
impl Drop for Collector {
    fn drop(&mut self) {
        self.http.0.collectors.0.lock().unwrap().remove(&self.id);
    }
}
impl Context {
    pub fn collect_component(&self, timeout: Duration) -> Result<Collector> {
        self.collect(3, timeout)
    }
    pub fn collect_modal(&self, timeout: Duration) -> Result<Collector> {
        self.collect(5, timeout)
    }
    fn collect(&self, kind: u64, timeout: Duration) -> Result<Collector> {
        let user = self
            .user_id()
            .ok_or(Error::Invalid("missing collector user"))?
            .to_owned();
        let channel = self.event.data["channel_id"]
            .as_str()
            .ok_or(Error::Invalid("missing collector channel"))?
            .to_owned();
        let guild = self.event.data["guild_id"].as_str().map(str::to_owned);
        if timeout.is_zero() {
            return Err(Error::Invalid("empty collector timeout"));
        }
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or(Error::Invalid("collector timeout"))?;
        let (sender, receiver) = oneshot::channel();
        let id = format!("cf:{:032x}", rand::random::<u128>());
        let mut entries = self.http.0.collectors.0.lock().unwrap();
        if entries.len() >= 4096 {
            let now = Instant::now();
            entries.retain(|_, entry| !entry.sender.is_closed() && entry.deadline > now);
        }
        if entries.len() >= 4096 || entries.contains_key(&id) {
            return Err(Error::Invalid("collector capacity"));
        }
        entries.insert(
            id.clone(),
            Entry {
                kind,
                user,
                channel,
                guild,
                deadline,
                sender,
            },
        );
        Ok(Collector {
            http: self.http.clone(),
            deadline,
            id,
            receiver,
        })
    }
}
impl Registry {
    pub(crate) fn dispatch(&self, event: Event) -> Option<Event> {
        let data = &event.data;
        if event.name != "INTERACTION_CREATE" {
            return Some(event);
        }
        let Some(id) = data["data"]["custom_id"]
            .as_str()
            .filter(|s| s.starts_with("cf:"))
        else {
            return Some(event);
        };
        let mut entries = self.0.lock().unwrap();
        let Some(e) = entries.get(id) else {
            return Some(event);
        };
        let user = data["member"]["user"]["id"]
            .as_str()
            .or_else(|| data["user"]["id"].as_str());
        if data["type"] != e.kind
            || user != Some(e.user.as_str())
            || data["channel_id"] != e.channel
            || data["guild_id"].as_str() != e.guild.as_deref()
            || Instant::now() >= e.deadline
        {
            return Some(event);
        }
        let slot = entries.remove(id).unwrap();
        drop(entries);
        slot.sender.send(event).err()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;
    fn event(id: &str) -> Event {
        Event {
            name: "INTERACTION_CREATE".into(),
            data: json!({"type":3,"user":{"id":"4"},"channel_id":"7","guild_id":"9","data":{"custom_id":id}}),
            sequence: 1,
            shard: 0,
        }
    }
    #[tokio::test]
    async fn scoped_exclusive_wait() {
        let ctx = Context {
            http: Http::bot("test").unwrap(),
            event: event(""),
        };
        let slot = ctx.collect_component(Duration::from_secs(1)).unwrap();
        let id = slot.id().to_owned();
        let registry = &ctx.http.0.collectors;
        for key in ["user", "guild_id", "channel_id", "type"] {
            let mut other = event(&id);
            other.data[key] = json!("other");
            assert!(registry.dispatch(other).is_some());
        }
        assert!(registry.dispatch(event(&id)).is_none());
        assert!(registry.dispatch(event(&id)).is_some());
        assert_eq!(slot.wait().await.unwrap().user_id(), Some("4"));
    }
    #[tokio::test]
    async fn cancellation_and_timeout() {
        let ctx = Context {
            http: Http::bot("test").unwrap(),
            event: event(""),
        };
        drop(ctx.collect_component(Duration::from_secs(1)).unwrap());
        let modal = ctx.collect_modal(Duration::from_millis(2)).unwrap();
        assert!(ctx.http.0.collectors.dispatch(event(modal.id())).is_some());
        assert!(modal.wait().await.is_none());
        assert!(ctx.http.0.collectors.0.lock().unwrap().is_empty());
    }
}
