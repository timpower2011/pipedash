use std::collections::HashMap;
use std::sync::{
    Arc,
    Mutex,
};
use std::time::{
    Duration,
    Instant,
};

use crate::types::Repository;

type Walk = Arc<Vec<Repository>>;

pub(super) struct RepoCache {
    ttl: Duration,
    entries: Mutex<HashMap<String, (Instant, Walk)>>,
}

impl RepoCache {
    pub(super) fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub(super) fn get(&self, scope: &str) -> Option<Walk> {
        let entries = self.entries.lock().ok()?;
        let (stored, repos) = entries.get(scope)?;
        (stored.elapsed() < self.ttl).then(|| repos.clone())
    }

    pub(super) fn put(&self, scope: &str, repos: Walk) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.insert(scope.to_string(), (Instant::now(), repos));
        }
    }
}

#[cfg(test)]
mod tests;
