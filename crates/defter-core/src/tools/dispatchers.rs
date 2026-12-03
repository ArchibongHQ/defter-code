//! Local wiring traits for the tools that call into modules owned by
//! other Phase 1 slices (skills §1.6, store §1.4, agent loop §1.1).
//!
//! Slice 1.1 wires the real implementations here:
//! `SkillIndexLoader` over `skills::SkillIndex` (1.6),
//! `StoreSessionSearcher` over `store::Store::search_sessions` (1.4),
//! and the `task` sub-loop via `llm::LoopSubagentRunner` (1.1, in
//! `llm::agent` — the registry's `with_subagent` takes it).
//!
//! The websearch cache is also a trait here: the plan (§2.5) caches
//! results in SQLite with a TTL, which is slice 1.4's store. The default
//! implementation is an in-memory TTL cache so `websearch` works
//! standalone; 1.4's store can replace it at integration.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::skills::SkillIndex;
use crate::store::Store;

/// One past-session hit for `session_search` (slice 1.4 defines the real
/// shape; this is the minimal contract the tool needs).
#[derive(Debug, Clone)]
pub struct SessionHit {
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub score: f32,
}

/// Loads skill bodies. Slice 1.6 (`skills::`) provides the real
/// implementation (`SkillIndex::load`, `load_body`, `load_reference`).
pub trait SkillLoader: Send + Sync {
    /// L0 names (descriptions live in the index; the tool lists names).
    fn list_skills(&self) -> Vec<String>;
    /// L1 full skill body, or `None` when the skill does not exist.
    fn load_body(&self, name: &str) -> Option<String>;
    /// L2 reference file inside a skill, or `None`.
    fn load_reference(&self, name: &str, path: &str) -> Option<String>;
}

/// Searches past sessions. Slice 1.4 (`store::Store::search_sessions`)
/// provides the real implementation (FTS5 `MATCH` + recency).
pub trait SessionSearcher: Send + Sync {
    fn search(&self, query: &str) -> Vec<SessionHit>;
}

/// Budget for one bounded subagent run (`task` tool).
#[derive(Debug, Clone, Copy)]
pub struct TaskBudget {
    /// Maximum tool calls the sub-loop may make.
    pub max_tool_calls: u32,
    /// Wall-clock budget in milliseconds.
    pub timeout_ms: u64,
    /// Depth of this sub-loop (0 = top level).
    pub depth: u8,
}

/// Runs a bounded subagent loop. Slice 1.1 (agent loop) provides the real
/// implementation; tools themselves never call an LLM (plan §4.2, and
/// there is no LLM client inside `tools/`).
pub trait SubagentRunner: Send + Sync {
    fn run_task<'a>(
        &'a self,
        prompt: &'a str,
        budget: TaskBudget,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<String>> + Send + 'a>>;
}

/// Cache for websearch results (plan §2.5: cached in SQLite with a TTL).
/// Slice 1.4 wires the SQLite-backed implementation at integration.
pub trait WebSearchCache: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn put(&self, key: &str, value: String, ttl: Duration);
}

/// Slice 1.1 wiring: the `skill` tool over the landed 1.6
/// [`SkillIndex`] (L0 names, L1 body, L2 reference).
pub struct SkillIndexLoader {
    index: Arc<SkillIndex>,
}

impl SkillIndexLoader {
    pub fn new(index: Arc<SkillIndex>) -> Self {
        Self { index }
    }
}

impl SkillLoader for SkillIndexLoader {
    fn list_skills(&self) -> Vec<String> {
        self.index.names()
    }

    fn load_body(&self, name: &str) -> Option<String> {
        self.index.load_body(name).ok()
    }

    fn load_reference(&self, name: &str, path: &str) -> Option<String> {
        self.index.load_reference(name, path).ok()
    }
}

/// Slice 1.1 wiring: the `session_search` tool over the landed 1.4
/// [`Store::search_sessions`] (FTS5 `MATCH` + recency). A store error
/// yields no hits (the tool renders "no past sessions match") rather
/// than inventing data.
pub struct StoreSessionSearcher {
    store: Arc<Store>,
}

impl StoreSessionSearcher {
    pub fn new(store: Arc<Store>) -> Self {
        Self { store }
    }
}

impl SessionSearcher for StoreSessionSearcher {
    fn search(&self, query: &str) -> Vec<SessionHit> {
        self.store
            .search_sessions(query)
            .unwrap_or_default()
            .into_iter()
            .map(|hit| SessionHit {
                session_id: hit.session_id,
                role: hit.role,
                content: hit.snippet,
                score: hit.rank as f32,
            })
            .collect()
    }
}

/// In-memory TTL cache — the default until 1.4's SQLite cache lands.
#[derive(Debug, Default)]
pub struct MemoryWebSearchCache {
    entries: Mutex<HashMap<String, (Instant, String)>>,
}

impl MemoryWebSearchCache {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            entries: Mutex::new(HashMap::new()),
        })
    }
}

impl WebSearchCache for MemoryWebSearchCache {
    fn get(&self, key: &str) -> Option<String> {
        let mut entries = self.entries.lock().ok()?;
        let (expires, value) = entries.get(key)?;
        if Instant::now() > *expires {
            entries.remove(key);
            return None;
        }
        Some(value.clone())
    }

    fn put(&self, key: &str, value: String, ttl: Duration) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.insert(key.to_string(), (Instant::now() + ttl, value));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_cache_round_trips_and_expires() {
        let cache = MemoryWebSearchCache::new();
        cache.put("k", "v".to_string(), Duration::from_secs(60));
        assert_eq!(cache.get("k").as_deref(), Some("v"));
        cache.put("k2", "v2".to_string(), Duration::from_millis(1));
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(cache.get("k2"), None);
    }

    #[test]
    fn skill_index_loader_lists_and_loads() {
        // The bundled seed library (approved seed v1) is the fixture:
        // it must load, list names, and serve at least one body.
        let index = Arc::new(crate::skills::load_bundled_library().expect("bundled library loads"));
        let loader = SkillIndexLoader::new(index);
        let names = loader.list_skills();
        assert!(!names.is_empty(), "bundled library must have skills");
        let first = names[0].clone();
        assert!(
            loader.load_body(&first).is_some(),
            "body for {first} must load"
        );
        assert_eq!(loader.load_body("no-such-skill"), None);
    }

    #[test]
    fn store_session_searcher_searches_fts5() {
        let path = std::env::temp_dir().join(format!(
            "defter-dispatch-search-{}.db",
            uuid::Uuid::new_v4()
        ));
        let store = Arc::new(Store::open(&path).expect("store opens"));
        let session = store
            .create_session("foreground", "t", "/tmp")
            .expect("session");
        store
            .record_message(&session, "user", "the zebra migration plan")
            .expect("record");
        let searcher = StoreSessionSearcher::new(store);
        let hits = searcher.search("zebra");
        assert_eq!(hits.len(), 1, "FTS5 must find the recorded message");
        assert_eq!(hits[0].session_id, session);
        assert!(searcher.search("no-such-term-xyz").is_empty());
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }
}
