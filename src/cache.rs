//! Namespaced JSON cache, atomic cooldowns and pub/sub for multiple bot processes.
use crate::{Error, Result};
use redis::{
    Client,
    aio::{ConnectionManager, PubSub},
};
use serde::{Serialize, de::DeserializeOwned};
use std::time::Duration;
#[derive(Clone)]
pub struct Cache {
    client: Client,
    db: ConnectionManager,
    prefix: String,
}
fn ms(ttl: Duration) -> Result<i64> {
    i64::try_from(ttl.as_millis())
        .ok()
        .filter(|v| *v > 0)
        .ok_or(Error::Invalid("TTL must be at least one millisecond"))
}
impl Cache {
    pub async fn connect(url: &str, namespace: &str) -> Result<Self> {
        if namespace.is_empty() || namespace.contains(':') {
            return Err(Error::Invalid("cache namespace"));
        }
        let client = Client::open(url)?;
        let db = client.get_connection_manager().await?;
        Ok(Self {
            client,
            db,
            prefix: format!("cordforge:{namespace}:"),
        })
    }
    fn key(&self, kind: &str, key: &str) -> String {
        format!("{}{kind}:{key}", self.prefix)
    }
    pub async fn put<T: Serialize>(&self, key: &str, value: &T, ttl: Duration) -> Result<()> {
        redis::cmd("SET")
            .arg(self.key("cache", key))
            .arg(serde_json::to_vec(value)?)
            .arg("PX")
            .arg(ms(ttl)?)
            .query_async::<()>(&mut self.db.clone())
            .await?;
        Ok(())
    }
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let data: Option<Vec<u8>> = redis::cmd("GET")
            .arg(self.key("cache", key))
            .query_async(&mut self.db.clone())
            .await?;
        Ok(data
            .map(|bytes| serde_json::from_slice(&bytes))
            .transpose()?)
    }
    pub async fn delete(&self, key: &str) -> Result<bool> {
        Ok(redis::cmd("DEL")
            .arg(self.key("cache", key))
            .query_async::<i64>(&mut self.db.clone())
            .await?
            != 0)
    }
    /// True only for the process that acquired this cooldown.
    pub async fn acquire(&self, key: &str, ttl: Duration) -> Result<bool> {
        let result: Option<String> = redis::cmd("SET")
            .arg(self.key("cooldown", key))
            .arg(1)
            .arg("PX")
            .arg(ms(ttl)?)
            .arg("NX")
            .query_async(&mut self.db.clone())
            .await?;
        Ok(result.is_some())
    }
    pub async fn publish<T: Serialize>(&self, topic: &str, value: &T) -> Result<u64> {
        Ok(redis::cmd("PUBLISH")
            .arg(self.key("bus", topic))
            .arg(serde_json::to_vec(value)?)
            .query_async(&mut self.db.clone())
            .await?)
    }
    pub async fn subscribe(&self, topic: &str) -> Result<PubSub> {
        let mut sub = self.client.get_async_pubsub().await?;
        sub.subscribe(self.key("bus", topic)).await?;
        Ok(sub)
    }
}

impl Cache {
    /// Reserve a global HTTP slot across all clients sharing this namespace.
    /// Redis TIME provides one clock for the rolling second.
    pub async fn reserve_http(&self) -> Result<()> {
        const SCRIPT: &str = r#"
local pause = redis.call('PTTL',KEYS[2])
if pause > 0 then return pause end
local t = redis.call('TIME')
local now = tonumber(t[1])*1000 + math.floor(tonumber(t[2])/1000)
redis.call('ZREMRANGEBYSCORE',KEYS[1],'-inf',now-1000)
if redis.call('ZCARD',KEYS[1]) >= 45 then
    local oldest = redis.call('ZRANGE',KEYS[1],0,0,'WITHSCORES')
    return math.max(1, tonumber(oldest[2])+1000-now)
end
redis.call('ZADD',KEYS[1],now,ARGV[1])
redis.call('PEXPIRE',KEYS[1],1100)
return 0
"#;
        loop {
            let wait: u64 = redis::cmd("EVAL")
                .arg(SCRIPT)
                .arg(2)
                .arg(self.key("http", "requests"))
                .arg(self.key("http", "pause"))
                .arg(rand::random::<u128>().to_string())
                .query_async(&mut self.db.clone())
                .await?;
            if wait == 0 {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(wait)).await;
        }
    }
    pub(crate) async fn pause_http(&self, duration: Duration) -> Result<()> {
        redis::cmd("EVAL").arg("if redis.call('PTTL', KEYS[1]) < tonumber(ARGV[1]) then redis.call('PSETEX', KEYS[1], ARGV[1], '1') end return 1")
            .arg(1).arg(self.key("http","pause")).arg(ms(duration)?).query_async::<i64>(&mut self.db.clone()).await?;
        Ok(())
    }
}
