use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use crate::models::AskResponse;

#[derive(Clone)]
pub struct AnswerCache {
    entries: Arc<Mutex<HashMap<String, CacheEntry>>>,
    ttl: Duration,
    max_items: usize,
}

#[derive(Clone)]
struct CacheEntry {
    inserted_at: Instant,
    response: AskResponse,
}

impl AnswerCache {
    pub fn new() -> Self {
        Self {
            entries: Arc::new(Mutex::new(HashMap::new())),
            ttl: Duration::from_secs(600),
            max_items: 500,
        }
    }

    pub fn make_key(
        question: &str,
        language: &str,
        mode: &str,
        corpus_version: &str,
        model: &str,
    ) -> String {
        let normalized = question
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        format!("{corpus_version}|{model}|{language}|{mode}|{normalized}")
    }

    pub fn get(&self, key: &str) -> Option<AskResponse> {
        let mut entries = self.entries.lock().ok()?;
        let entry = entries.get(key)?;
        if entry.inserted_at.elapsed() > self.ttl {
            entries.remove(key);
            return None;
        }
        Some(entry.response.clone())
    }

    pub fn put(&self, key: String, response: AskResponse) {
        if let Ok(mut entries) = self.entries.lock() {
            if entries.len() >= self.max_items {
                entries.clear();
            }
            entries.insert(
                key,
                CacheEntry {
                    inserted_at: Instant::now(),
                    response,
                },
            );
        }
    }
}
