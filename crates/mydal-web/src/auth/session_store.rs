use std::collections::HashMap;
use std::sync::RwLock;
use std::time::SystemTime;

use topcoat::session::{Session, TokenHash};

/// In-memory session store keyed exclusively by [`TokenHash`] (never raw
/// session tokens).
#[derive(Debug, Default)]
pub struct InMemorySessionStore {
    sessions: RwLock<HashMap<TokenHash, SystemTime>>,
}

impl InMemorySessionStore {
    /// Creates an empty in-memory session store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a session record and prunes expired sessions.
    pub fn insert(&self, session: Session, now: SystemTime) {
        if let Ok(mut guard) = self.sessions.write() {
            guard.retain(|_, expires_at| *expires_at > now);
            guard.insert(session.token_hash, session.expires_at);
        }
    }

    /// Returns `true` if `hash` exists and has not expired as of `now`.
    #[must_use]
    pub fn is_valid(&self, hash: &TokenHash, now: SystemTime) -> bool {
        let Ok(guard) = self.sessions.read() else {
            return false;
        };
        guard.get(hash).is_some_and(|expires_at| *expires_at > now)
    }

    /// Removes the session identified by `hash`, if present.
    pub fn remove(&self, hash: &TokenHash) {
        if let Ok(mut guard) = self.sessions.write() {
            guard.remove(hash);
        }
    }

    /// Removes all sessions whose expiry timestamp is at or before `now`.
    pub fn prune_expired(&self, now: SystemTime) {
        if let Ok(mut guard) = self.sessions.write() {
            guard.retain(|_, expires_at| *expires_at > now);
        }
    }

    /// Returns the current number of stored session entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sessions.read().map(|guard| guard.len()).unwrap_or(0)
    }

    /// Returns `true` if no sessions are currently stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
