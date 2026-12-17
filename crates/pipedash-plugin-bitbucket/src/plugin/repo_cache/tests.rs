use super::*;

#[test]
fn an_entry_is_served_until_it_expires() {
    let fresh = RepoCache::new(Duration::from_secs(60));
    fresh.put("ws", Arc::new(Vec::new()));
    assert!(fresh.get("ws").is_some());
    assert!(fresh.get("other").is_none());

    let expired = RepoCache::new(Duration::ZERO);
    expired.put("ws", Arc::new(Vec::new()));
    assert!(expired.get("ws").is_none());
}
