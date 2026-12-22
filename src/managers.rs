//! Opt-in resource caching and paginated channel history.
use crate::{Error, Http, Request, Result, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{sync::OnceCell, time::Instant};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Resource {
    Guild(u64),
    Channel(u64),
    User(u64),
    Member { guild: u64, user: u64 },
    Message { channel: u64, message: u64 },
    Roles(u64),
    Channels(u64),
}
type Slot = Arc<OnceCell<(Instant, Arc<Value>)>>;
#[derive(Default)]
struct Store {
    data: HashMap<Resource, Slot>,
    order: VecDeque<Resource>,
}
/// Clones share a bounded FIFO cache. Entries expire after a successful fetch.
#[derive(Clone)]
pub struct Resources {
    http: Http,
    ttl: Duration,
    capacity: usize,
    store: Arc<Mutex<Store>>,
}
impl Http {
    pub fn resources(&self, capacity: usize, ttl: Duration) -> Resources {
        Resources {
            http: self.clone(),
            ttl,
            capacity,
            store: Default::default(),
        }
    }
    pub fn history(&self, channel: &str) -> History {
        History {
            http: self.clone(),
            channel: channel.into(),
            before: None,
            done: false,
        }
    }
}
impl Resources {
    fn request(&self, key: &Resource) -> Request {
        let h = &self.http;
        match key {
            Resource::User(id) => h.get_user(&id.to_string()),
            Resource::Channel(id) => h.get_channel(&id.to_string()),
            Resource::Guild(id) => h.get_guild(&id.to_string()),
            Resource::Member { guild, user } => {
                h.get_guild_member(&guild.to_string(), &user.to_string())
            }
            Resource::Message { channel, message } => {
                h.get_message(&channel.to_string(), &message.to_string())
            }
            Resource::Roles(id) => h.list_guild_roles(&id.to_string()),
            Resource::Channels(id) => h.list_guild_channels(&id.to_string()),
        }
    }
    fn slot(&self, key: &Resource) -> Slot {
        let mut store = self.store.lock().unwrap();
        if let Some(cell) = store.data.get(key) {
            if cell.get().is_none_or(|(time, _)| time.elapsed() < self.ttl) {
                return cell.clone();
            }
            let slot = Slot::default();
            store.data.insert(key.clone(), slot.clone());
            return slot;
        }
        if store.data.len() >= self.capacity
            && let Some(old) = store.order.pop_front()
        {
            store.data.remove(&old);
        }
        store.order.push_back(key.clone());
        store.data.entry(key.clone()).or_default().clone()
    }
    /// Concurrent callers for a resident key share one request. Errors are never cached.
    pub async fn fetch(&self, key: Resource) -> Result<Arc<Value>> {
        if self.capacity == 0 || self.ttl.is_zero() {
            return Ok(Arc::new(self.request(&key).send().await?));
        }
        let cell = self.slot(&key);
        let (_, v) = cell
            .get_or_try_init(|| async {
                let value = self.request(&key).send().await?;
                Ok::<_, Error>((Instant::now(), Arc::new(value)))
            })
            .await?;
        Ok(v.clone())
    }
    pub fn cached(&self, key: &Resource) -> Option<Arc<Value>> {
        let store = self.store.lock().unwrap();
        let (at, v) = store.data.get(key)?.get()?;
        (at.elapsed() < self.ttl).then(|| v.clone())
    }
    pub fn invalidate(&self, key: &Resource) {
        let mut store = self.store.lock().unwrap();
        if store.data.remove(key).is_some() {
            store.order.retain(|k| k != key)
        }
    }
    pub fn clear(&self) {
        *self.store.lock().unwrap() = Store::default()
    }
}
pub struct History {
    http: Http,
    channel: String,
    before: Option<u64>,
    done: bool,
}
impl History {
    /// Fetch up to 100 messages in descending ID order. None marks exhaustion.
    pub async fn next_page(&mut self, limit: u8) -> Result<Option<Vec<Value>>> {
        if !(1..=100).contains(&limit) {
            return Err(Error::Invalid("history page size"));
        }
        if self.done {
            return Ok(None);
        }
        let mut request = self.http.list_messages(&self.channel).query("limit", limit);
        if let Some(cursor) = self.before {
            request = request.query("before", cursor)
        }
        let mut page: Vec<Value> = request.decode().await?;
        if page.is_empty() {
            self.done = true;
            return Ok(None);
        }
        let id = |v: &Value| {
            v["id"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_default()
        };
        page.sort_unstable_by_key(|v| std::cmp::Reverse(id(v)));
        let last = id(page.last().unwrap());
        if last == 0 || self.before.is_some_and(|cursor| id(&page[0]) >= cursor) {
            return Err(Error::Invalid("invalid history cursor"));
        }
        self.before = Some(last);
        self.done = page.len() < limit as usize;
        Ok(Some(page))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    #[tokio::test]
    async fn cache_coalesces_and_pages_advance() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut http = Http::bot("test").unwrap();
        Arc::get_mut(&mut http.0).unwrap().base =
            format!("http://{}", listener.local_addr().unwrap()).into();
        let server = tokio::spawn(async move {
            for (url, body) in [
                ("/users/7", r#"{"id":"7"}"#),
                ("/channels/3/messages?limit=2", r#"[{"id":"8"},{"id":"9"}]"#),
                ("/channels/3/messages?limit=2&before=8", r#"[{"id":"7"}]"#),
            ] {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut line = String::new();
                tokio::io::BufReader::new(&mut stream)
                    .read_line(&mut line)
                    .await
                    .unwrap();
                assert_eq!(line.split_whitespace().nth(1), Some(url));
                stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
            }
        });
        let cache = http.resources(2, Duration::from_secs(60));
        let key = Resource::User(7);
        let (a, b) = tokio::join!(cache.fetch(key.clone()), cache.fetch(key.clone()));
        assert!(Arc::ptr_eq(&a.unwrap(), &b.unwrap()));
        assert!(cache.cached(&key).is_some());
        cache.invalidate(&key);
        assert!(cache.cached(&key).is_none());
        let mut history = http.history("3");
        assert!(history.next_page(101).await.is_err());
        assert_eq!(history.next_page(2).await.unwrap().unwrap()[0]["id"], "9");
        assert_eq!(history.next_page(2).await.unwrap().unwrap()[0]["id"], "7");
        assert!(history.next_page(2).await.unwrap().is_none());
        server.await.unwrap();
    }
    #[tokio::test]
    async fn capacity_expiry_and_clear() {
        let cache = Http::bot("test")
            .unwrap()
            .resources(1, Duration::from_secs(2));
        let key = Resource::Guild(1);
        let old = cache.slot(&key);
        old.set((
            Instant::now() - Duration::from_secs(3),
            Arc::new(Value::Null),
        ))
        .unwrap();
        assert!(cache.cached(&key).is_none());
        assert!(!Arc::ptr_eq(&cache.slot(&key), &old));
        cache.slot(&Resource::Channel(2));
        assert!(!cache.store.lock().unwrap().data.contains_key(&key));
        cache.clear();
        assert!(cache.store.lock().unwrap().data.is_empty());
    }
}
