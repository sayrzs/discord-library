//! Discord voice using Songbird's DAVE-capable driver and Cordforge's Gateway.
use crate::{Error, Result, Value, json};
pub use songbird;
use songbird::{
    Call,
    error::{JoinError, JoinResult},
    id::{ChannelId, GuildId},
    shards::{Shard, VoiceUpdate},
};
use std::{collections::HashMap, num::NonZeroU64, sync::Arc, time::Duration};
use tokio::sync::{Mutex, RwLock, mpsc};
pub type VoiceCall = Arc<Mutex<Call>>;
#[derive(Clone, Default)]
pub struct Voice(Arc<RwLock<State>>);
#[derive(Default)]
struct State {
    user: Option<NonZeroU64>,
    count: u32,
    senders: HashMap<u32, mpsc::Sender<Value>>,
    calls: HashMap<NonZeroU64, VoiceCall>,
}
struct Outbound(mpsc::Sender<Value>);
#[async_trait::async_trait]
impl VoiceUpdate for Outbound {
    async fn update_voice_state(
        &self,
        guild: GuildId,
        channel: Option<ChannelId>,
        deaf: bool,
        mute: bool,
    ) -> JoinResult<()> {
        self.0.try_send(json!({"op":4,"d":{"guild_id":guild.to_string(),"channel_id":channel.map(|id|id.to_string()),"self_deaf":deaf,"self_mute":mute}})).map_err(|_|JoinError::NoSender)
    }
}
fn id(s: &str) -> Result<NonZeroU64> {
    s.parse().map_err(|_| Error::Invalid("voice snowflake"))
}
impl Voice {
    pub(crate) async fn attach(&self, shard: [u32; 2], tx: mpsc::Sender<Value>) {
        let mut s = self.0.write().await;
        s.count = shard[1];
        s.senders.insert(shard[0], tx);
    }
    pub(crate) async fn dispatch(&self, name: &str, d: &Value) {
        if name == "READY" {
            if let Some(user) = d["user"]["id"].as_str().and_then(|s| s.parse().ok()) {
                self.0.write().await.user = Some(user)
            }
            return;
        }
        let Some(guild) = d["guild_id"]
            .as_str()
            .and_then(|s| s.parse::<NonZeroU64>().ok())
        else {
            return;
        };
        let (call, user) = {
            let s = self.0.read().await;
            (s.calls.get(&guild).cloned(), s.user)
        };
        let Some(call) = call else { return };
        match name {
            "VOICE_SERVER_UPDATE" => {
                if let (Some(endpoint), Some(token)) = (d["endpoint"].as_str(), d["token"].as_str())
                {
                    call.lock()
                        .await
                        .update_server(endpoint.into(), token.into())
                }
            }
            "VOICE_STATE_UPDATE"
                if user.is_some() && user == d["user_id"].as_str().and_then(|s| s.parse().ok()) =>
            {
                if let Some(session) = d["session_id"].as_str() {
                    let channel = d["channel_id"]
                        .as_str()
                        .and_then(|v| v.parse::<NonZeroU64>().ok());
                    call.lock().await.update_state(session.into(), channel);
                }
            }
            _ => {}
        }
    }
    async fn get_or_create(&self, guild: NonZeroU64) -> Result<VoiceCall> {
        let mut s = self.0.write().await;
        let user = s.user.ok_or(Error::Invalid("voice requires READY"))?;
        let shard = ((guild.get() >> 22) % u64::from(s.count.max(1))) as u32;
        let sender = s.senders.get(&shard).ok_or(JoinError::NoSender)?.clone();
        Ok(s.calls
            .entry(guild)
            .or_insert_with(|| {
                Arc::new(Mutex::new(Call::new(
                    guild,
                    Shard::Generic(Arc::new(Outbound(sender))),
                    user,
                )))
            })
            .clone())
    }
    pub async fn join(&self, guild: &str, channel: &str) -> Result<VoiceCall> {
        let channel = id(channel)?;
        let call = self.get_or_create(id(guild)?).await?;
        let pending = call.lock().await.join(channel).await?;
        tokio::time::timeout(Duration::from_secs(30), pending)
            .await
            .map_err(|_| JoinError::TimedOut)??;
        Ok(call)
    }
    pub async fn get(&self, guild: &str) -> Option<VoiceCall> {
        self.0.read().await.calls.get(&id(guild).ok()?).cloned()
    }
    pub async fn leave(&self, guild: &str) -> Result<()> {
        let guild = id(guild)?;
        let call = self
            .0
            .write()
            .await
            .calls
            .remove(&guild)
            .ok_or(JoinError::NoCall)?;
        let mut call = call.lock().await;
        call.stop();
        call.leave().await?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn handshake_and_leave() {
        let voice = Voice::default();
        let (tx, mut rx) = mpsc::channel(8);
        voice.attach([1, 2], tx).await;
        voice.dispatch("READY", &json!({"user":{"id":"55"}})).await;
        let call = voice.get_or_create(id("4194304").unwrap()).await.unwrap();
        let pending = call
            .lock()
            .await
            .join_gateway(id("42").unwrap())
            .await
            .unwrap();
        let frame = rx.recv().await.unwrap();
        assert_eq!(frame["op"], 4);
        assert_eq!(frame["d"]["channel_id"], "42");
        voice
            .dispatch(
                "VOICE_SERVER_UPDATE",
                &json!({"guild_id":"4194304","token":"fake","endpoint":"localhost"}),
            )
            .await;
        voice.dispatch("VOICE_STATE_UPDATE",&json!({"guild_id":"4194304","user_id":"55","channel_id":"42","session_id":"local"})).await;
        let info = tokio::time::timeout(Duration::from_secs(2), pending)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(info.session_id, "local");
        voice.leave("4194304").await.unwrap();
        assert!(rx.recv().await.unwrap()["d"]["channel_id"].is_null());
    }
}
