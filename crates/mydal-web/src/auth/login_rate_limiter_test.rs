use std::time::{Duration, Instant};

use crate::auth::LoginRateLimiter;

#[test]
fn throttles_after_max_failures_and_resets_after_window_or_success() {
    let limiter = LoginRateLimiter::with_limits(3, Duration::from_secs(60));
    let t0 = Instant::now();

    assert!(limiter.is_allowed("client-a", t0));
    limiter.record_failure("client-a", t0);
    limiter.record_failure("client-a", t0 + Duration::from_secs(1));
    assert!(limiter.is_allowed("client-a", t0 + Duration::from_secs(2)));

    limiter.record_failure("client-a", t0 + Duration::from_secs(2));
    assert!(!limiter.is_allowed("client-a", t0 + Duration::from_secs(3)));
    // Independent keys are unaffected.
    assert!(limiter.is_allowed("client-b", t0 + Duration::from_secs(3)));

    // Window expiry allows attempts again.
    assert!(limiter.is_allowed("client-a", t0 + Duration::from_secs(61)));

    // Success clears existing failures immediately.
    limiter.record_failure("client-b", t0);
    limiter.record_failure("client-b", t0);
    limiter.record_failure("client-b", t0);
    assert!(!limiter.is_allowed("client-b", t0));
    limiter.record_success("client-b");
    assert!(limiter.is_allowed("client-b", t0));
}
