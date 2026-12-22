#![cfg(feature = "redis")]
use cordforge::{Value, cache::Cache, json};
use futures_util::StreamExt;
use std::time::Duration;
#[tokio::test]
#[ignore = "requires REDIS_URL for an isolated test server"]
async fn two_clients_share_cache_cooldowns_and_events() {
    let url = std::env::var("REDIS_URL").unwrap();
    let ns = format!("test{}", rand::random::<u64>());
    let a = Cache::connect(&url, &ns).await.unwrap();
    let b = Cache::connect(&url, &ns).await.unwrap();
    let ttl = Duration::from_secs(3);
    a.put("guild", &json!({"color":123}), ttl).await.unwrap();
    assert_eq!(
        b.get::<Value>("guild").await.unwrap().unwrap()["color"],
        123
    );
    let (first, second) = tokio::join!(a.acquire("same", ttl), b.acquire("same", ttl));
    assert_ne!(first.unwrap(), second.unwrap());
    let mut sub = b.subscribe("bus").await.unwrap();
    let mut stream = sub.on_message();
    assert_eq!(a.publish("bus", &42).await.unwrap(), 1);
    let msg = tokio::time::timeout(ttl, stream.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(msg.get_payload::<String>().unwrap(), "42");
    assert!(a.delete("guild").await.unwrap());
    assert!(b.get::<Value>("guild").await.unwrap().is_none());
    a.put("temp", &123, Duration::from_millis(10))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(b.get::<i32>("temp").await.unwrap().is_none());
}
#[tokio::test]
#[ignore = "requires REDIS_URL for an isolated test server"]
async fn shared_http_budget() {
    let url = std::env::var("REDIS_URL").unwrap();
    let ns = format!("limit{}", rand::random::<u64>());
    let a = Cache::connect(&url, &ns).await.unwrap();
    let b = Cache::connect(&url, &ns).await.unwrap();
    let now = std::time::Instant::now();
    for n in 0..46 {
        let client = if n % 2 == 0 { &a } else { &b };
        client.reserve_http().await.unwrap()
    }
    assert!(now.elapsed() >= Duration::from_millis(995));
}
