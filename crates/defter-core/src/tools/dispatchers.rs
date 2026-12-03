//! Local wiring traits for the tools that call into modules owned by
//! other Phase 1 slices (skills §1.6, store §1.4, agent loop §1.1).
//!
//! The coordinator wires real implementations at integration; until then
//! the registry runs with `None` for these and the corresponding tools
//! return an honest "not wired yet" error instead of inventing data.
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
    fn run_task(
        &self,
        prompt: &str,
        budget: TaskBudget,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<String>> + Send + '_>>;
}

/// Cache for websearch results (plan §2.5: cached in SQLite with a TTL).
/// Slice 1.4 wires the SQLite-backed implementation at integration.
pub trait WebSearchCache: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn put(&self, key: &str, value: String, ttl: Duration);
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
}
