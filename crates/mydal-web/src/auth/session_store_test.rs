use std::time::{Duration, SystemTime};

use topcoat::session::{Session, Token};

use crate::auth::InMemorySessionStore;

#[test]
fn inserts_validates_expires_and_removes_sessions() {
    let store = InMemorySessionStore::new();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    let token = Token::random();
    let hash = token.hash();

    let session = Session {
        token_hash: hash.clone(),
        expires_at: now + Duration::from_secs(60),
    };

    store.insert(session, now);
    assert_eq!(store.len(), 1);
    assert!(!store.is_empty());
    assert!(store.is_valid(&hash, now + Duration::from_secs(30)));
    assert!(!store.is_valid(&hash, now + Duration::from_secs(60)));

    store.prune_expired(now + Duration::from_secs(61));
    assert!(store.is_empty());

    let token2 = Token::random();
    let hash2 = token2.hash();
    store.insert(
        Session {
            token_hash: hash2.clone(),
            expires_at: now + Duration::from_secs(300),
        },
        now,
    );
    assert!(store.is_valid(&hash2, now));
    store.remove(&hash2);
    assert!(!store.is_valid(&hash2, now));
}
