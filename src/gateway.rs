//! Single shard event loop. Each dispatch retains Discord's complete JSON data.
use crate::{API_VERSION, Auth, Error, Http, Result, Value, json};
use futures_util::{SinkExt, StreamExt};
use std::{collections::HashSet, sync::Arc};
use tokio::{
    sync::mpsc,
    time::{Duration, Instant, sleep, sleep_until, timeout},
};
use tokio_tungstenite::{connect_async, tungstenite::Message};
type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;
pub struct Event {
    pub name: String,
    pub data: Value,
    pub sequence: u64,
    pub shard: u32,
}
pub struct Gateway {
    #[cfg(feature = "voice")]
    pub(crate) voice: Option<crate::voice::Voice>,
    outbound: Option<mpsc::Receiver<Value>>,
    http: Http,
    intents: u64,
    shard: [u32; 2],
    session: Option<(String, String)>,
    seq: Option<u64>,
    presence: Option<Value>,
    pub(crate) filter: Option<Arc<HashSet<String>>>,
    identify: std::sync::Arc<tokio::sync::Mutex<Instant>>,
}
impl Gateway {
    pub fn new(http: Http, intents: u64) -> Self {
        Self {
            #[cfg(feature = "voice")]
            voice: None,
            outbound: None,
            http,
            intents,
            shard: [0, 1],
            session: None,
            seq: None,
            presence: None,
            filter: None,
            identify: std::sync::Arc::new(tokio::sync::Mutex::new(Instant::now())),
        }
    }
    pub fn shard(mut self, index: u32, total: u32) -> Result<Self> {
        if index >= total {
            return Err(Error::Invalid("shard index"));
        }
        self.shard = [index, total];
        Ok(self)
    }
    pub fn presence(mut self, presence: Value) -> Self {
        self.presence = Some(presence);
        self
    }
    /// Start Discord's recommended shard count with a shared conservative Identify schedule.
    pub async fn run_all(self, events: mpsc::Sender<Event>) -> Result<()> {
        if self.http.0.kind != Auth::Bot {
            return Err(Error::Invalid("bot token required"));
        }
        let info = self.http.get_bot_gateway().send().await?;
        let count = info["shards"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or(Error::Invalid("shard count"))?;
        if info["session_start_limit"]["remaining"]
            .as_u64()
            .unwrap_or(0)
            < count as u64
        {
            return Err(Error::Invalid("insufficient session starts"));
        }
        let mut tasks = tokio::task::JoinSet::new();
        for index in 0..count {
            let mut shard = Self::new(self.http.clone(), self.intents).shard(index, count)?;
            #[cfg(feature = "voice")]
            {
                shard.voice = self.voice.clone();
            }
            shard.filter = self.filter.clone();
            shard.presence = self.presence.clone();
            shard.identify = self.identify.clone();
            let data = info.clone();
            let tx = events.clone();
            tasks.spawn(async move { shard.serve(tx, &data).await });
        }
        while let Some(outcome) = tasks.join_next().await {
            outcome.map_err(|_| Error::Disconnected)??;
        }
        Ok(())
    }
    pub async fn run(mut self, events: mpsc::Sender<Event>) -> Result<()> {
        if self.http.0.kind != Auth::Bot {
            return Err(Error::Invalid("bot token required"));
        }
        let info = self.http.get_bot_gateway().send().await?;
        if info["session_start_limit"]["remaining"] == 0 {
            return Err(Error::Invalid("session start limit exhausted"));
        }
        self.serve(events, &info).await
    }
    async fn serve(&mut self, events: mpsc::Sender<Event>, info: &Value) -> Result<()> {
        let url = info["url"].as_str().ok_or(Error::Invalid("gateway URL"))?;
        #[cfg(feature = "voice")]
        if let Some(voice) = &self.voice {
            let (tx, rx) = mpsc::channel(32);
            voice.attach(self.shard, tx).await;
            self.outbound = Some(rx);
        }
        let mut failures = 0;
        loop {
            let address = self.session.as_ref().map_or(url, |(_, u)| u.as_str());
            if !address.starts_with("wss://") {
                return Err(Error::Invalid("secure gateway URL"));
            }
            let endpoint = format!(
                "{}/?v={API_VERSION}&encoding=json",
                address.trim_end_matches('/')
            );
            let started = Instant::now();
            let result = tokio::select! {
            _=events.closed()=>return Ok(()),
            res=self.connection(&endpoint,&events)=>res,
            };
            match result {
                Ok(()) => return Ok(()),
                Err(Error::Gateway(code @ (4004 | 4010..=4014))) => {
                    return Err(Error::Gateway(code));
                }
                Err(Error::Gateway(4007 | 4009)) => self.reset(),
                Err(Error::Invalid(reason)) => return Err(Error::Invalid(reason)),
                _ => {}
            }
            if started.elapsed() > Duration::from_secs(60) {
                failures = 0
            }
            let delay = if self.session.is_none() { 6 } else { 1 };
            tokio::select! {_=events.closed()=>return Ok(()),_=sleep(Duration::from_millis(1000*(delay<<failures)+rand::random_range(0..1000)))=>{}}
            failures = (failures + 1).min(4);
        }
    }
    fn reset(&mut self) {
        self.seq = None;
        self.session = None;
    }
    fn handshake(&self) -> Value {
        if let (Some((id, _)), Some(s)) = (&self.session, self.seq) {
            return json!({"op":6,"d":{"token":self.http.0.token.as_ref(),"session_id":id,"seq":s}});
        }
        let mut p = json!({"op":2,"d":{"token":self.http.0.token.as_ref(),"intents":self.intents,"shard":self.shard,
 "properties":{"os":std::env::consts::OS,"browser":"cordforge","device":"cordforge"}}});
        if let Some(v) = &self.presence {
            p["d"]["presence"] = v.clone()
        }
        p
    }
    async fn connection(&mut self, url: &str, tx: &mpsc::Sender<Event>) -> Result<()> {
        let gate = self.identify.clone();
        let mut guard = if self.session.is_none() {
            let lock = gate.lock().await;
            sleep_until(*lock).await;
            Some(lock)
        } else {
            None
        };
        let (mut ws, _) = timeout(Duration::from_secs(20), connect_async(url))
            .await
            .map_err(|_| Error::Disconnected)?
            .map_err(|_| Error::Disconnected)?;
        let hello: Value = serde_json::from_str(
            &timeout(Duration::from_secs(15), read(&mut ws))
                .await
                .map_err(|_| Error::Disconnected)??,
        )?;
        if hello["op"] != 10 {
            return Err(Error::Disconnected);
        }
        let ms = hello["d"]["heartbeat_interval"]
            .as_u64()
            .filter(|n| (1..=300_000).contains(n))
            .ok_or(Error::Disconnected)?;
        let mut next = Instant::now() + Duration::from_millis(rand::random_range(0..ms));
        let mut pending = false;
        write(&mut ws, self.handshake()).await?;
        if let Some(mut slot) = guard.take() {
            *slot = Instant::now() + Duration::from_millis(5200);
        }
        let mut send_after = Instant::now();
        loop {
            let frame = tokio::select! {
                Some(command)=async{
                    sleep_until(send_after).await;
                    self.outbound.as_mut()?.recv().await
                },if self.outbound.is_some() && self.session.is_some()=>{
                    write(&mut ws,command).await?;
                    send_after=Instant::now()+Duration::from_millis(650);
                    continue;
                }
                _ = sleep_until(next) => {
                    if pending { return Err(Error::Disconnected); }
                    write(&mut ws, json!({"op":1,"d":self.seq})).await?;
                    pending = true;
                    next = Instant::now() + Duration::from_millis(ms);
                    continue;
                }
                incoming = read(&mut ws) => incoming?,
            };
            let header: Envelope = serde_json::from_str(&frame)?;
            match header.op {
                0 => {
                    let sequence = header.s.ok_or(Error::Disconnected)?;
                    let name = header.t.ok_or(Error::Disconnected)?;
                    if name != "READY"
                        && self
                            .filter
                            .as_ref()
                            .is_some_and(|events| !events.contains(&name))
                    {
                        // Preserve the resume cursor even for dispatches no handler uses.
                        self.seq = Some(sequence);
                        continue;
                    }
                    let data: Value = serde_json::from_str(header.d.map_or("null", |v| v.get()))?;
                    #[cfg(feature = "voice")]
                    if let Some(voice) = &self.voice
                        && matches!(
                            name.as_str(),
                            "READY" | "VOICE_STATE_UPDATE" | "VOICE_SERVER_UPDATE"
                        )
                    {
                        timeout(Duration::from_secs(3), voice.dispatch(&name, &data))
                            .await
                            .map_err(|_| Error::Disconnected)?;
                    }
                    let session = if name == "READY" {
                        Some((
                            data["session_id"]
                                .as_str()
                                .ok_or(Error::Disconnected)?
                                .into(),
                            data["resume_gateway_url"]
                                .as_str()
                                .ok_or(Error::Disconnected)?
                                .into(),
                        ))
                    } else {
                        None
                    };
                    let event = Event {
                        name,
                        data,
                        sequence,
                        shard: self.shard[0],
                    };
                    // Deliver before the handler queue, even if all workers are awaiting clicks.
                    let Some(event) = self.http.0.collectors.dispatch(event) else {
                        self.seq = Some(sequence);
                        continue;
                    };
                    match tx.try_send(event) {
                        Ok(()) => {
                            self.seq = Some(sequence);
                            if session.is_some() {
                                self.session = session
                            }
                        }
                        Err(mpsc::error::TrySendError::Closed(_)) => return Ok(()),
                        Err(_) => return Err(Error::Disconnected),
                    }
                }
                1 => {
                    write(&mut ws, json!({"op":1,"d":self.seq})).await?;
                }
                7 => return Err(Error::Disconnected),
                9 => {
                    if header.d.map_or("null", |v| v.get()) != "true" {
                        self.reset()
                    }
                    sleep(Duration::from_millis(rand::random_range(1000..5000))).await;
                    return Err(Error::Disconnected);
                }
                11 => pending = false,
                _ => {}
            }
        }
    }
}
async fn write(ws: &mut Socket, packet: Value) -> Result<()> {
    timeout(
        Duration::from_secs(10),
        ws.send(Message::Text(packet.to_string().into())),
    )
    .await
    .map_err(|_| Error::Disconnected)?
    .map_err(|_| Error::Disconnected)
}
// Inspect the envelope first so large, unhandled dispatches never become JSON trees.
#[derive(serde::Deserialize)]
struct Envelope<'a> {
    op: u64,
    s: Option<u64>,
    t: Option<String>,
    #[serde(borrow)]
    d: Option<&'a serde_json::value::RawValue>,
}
async fn read(ws: &mut Socket) -> Result<tokio_tungstenite::tungstenite::Utf8Bytes> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(s))) => return Ok(s),
            Some(Ok(Message::Close(Some(frame)))) => return Err(Error::Gateway(frame.code.into())),
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
            _ => return Err(Error::Disconnected),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn identify_heartbeat_resume() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let http = Http::bot("fake").unwrap();
        let ctx = crate::bot::Context {
            http: http.clone(),
            event: Event {
                name: "INTERACTION_CREATE".into(),
                data: json!({"user":{"id":"1"},"channel_id":"2"}),
                shard: 0,
                sequence: 0,
            },
        };
        let pending = ctx.collect_component(Duration::from_secs(15)).unwrap();
        let id = pending.id().to_owned();
        let task = tokio::spawn(async move {
            for op in [2, 6] {
                let (socket, _) = listener.accept().await.unwrap();
                let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
                ws.send(Message::Text(
                    json!({"op":10,"d":{"heartbeat_interval":45000}})
                        .to_string()
                        .into(),
                ))
                .await
                .unwrap();
                let packet: Value =
                    serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap())
                        .unwrap();
                assert_eq!(packet["op"], op);
                if op == 6 {
                    assert_eq!(packet["d"]["seq"], 44);
                    assert_eq!(packet["d"]["session_id"], "ok");
                } else {
                    ws.send(Message::Text(json!({"op":0,"t":"READY","s":42,"d":{"session_id":"ok","resume_gateway_url":"wss://gateway.discord.gg"}}).to_string().into())).await.unwrap();
                    ws.send(Message::Text(
                        json!({"op":0,"t":"GUILD_CREATE","s":43,"d":{"id":"99"}})
                            .to_string()
                            .into(),
                    ))
                    .await
                    .unwrap();
                    ws.send(Message::Text(json!({"op":0,"t":"INTERACTION_CREATE","s":44,"d":{"type":3,"user":{"id":"1"},"channel_id":"2","data":{"custom_id":id}}}).to_string().into())).await.unwrap();
                    ws.send(Message::Text(json!({"op":1}).to_string().into()))
                        .await
                        .unwrap();
                    let beat: Value =
                        serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap())
                            .unwrap();
                    assert_eq!(beat["op"], 1);
                    ws.send(Message::Text(json!({"op":11}).to_string().into()))
                        .await
                        .unwrap();
                }
                ws.send(Message::Text(json!({"op":7}).to_string().into()))
                    .await
                    .unwrap();
            }
        });
        let mut gateway = Gateway::new(http, 1);
        gateway.filter = Some(Arc::new(HashSet::from(["INTERACTION_CREATE".into()])));
        // READY fills the queue before the click arrives.
        let (tx, mut rx) = mpsc::channel(1);
        for _ in 0..2 {
            assert!(matches!(
                timeout(Duration::from_secs(4), gateway.connection(&url, &tx))
                    .await
                    .unwrap(),
                Err(Error::Disconnected)
            ));
        }
        assert_eq!(pending.wait().await.unwrap().event.sequence, 44);
        assert_eq!(rx.recv().await.unwrap().name, "READY");
        assert!(rx.try_recv().is_err());
        task.await.unwrap()
    }
}
