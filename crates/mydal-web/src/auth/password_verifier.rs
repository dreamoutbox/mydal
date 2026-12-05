use std::fmt;

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Constant-time verifier for the single admin login password configured via
/// `MYDAL_WEB_LOGIN_PASSWORD`.
///
/// Compares SHA-256 digests so neither password bytes nor password length are
/// leaked via timing differences.
pub struct PasswordVerifier {
    expected_digest: [u8; 32],
}

impl PasswordVerifier {
    /// Creates a new verifier from the plaintext configured password.
    #[must_use]
    pub fn new(expected_password: &str) -> Self {
        Self {
            expected_digest: sha256_bytes(expected_password.as_bytes()),
        }
    }

    /// Returns `true` if `candidate` matches the configured password.
    #[must_use]
    pub fn verify(&self, candidate: &str) -> bool {
        let candidate_digest = sha256_bytes(candidate.as_bytes());
        bool::from(self.expected_digest.ct_eq(&candidate_digest))
    }
}

impl fmt::Debug for PasswordVerifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordVerifier")
            .field("expected_digest", &"[REDACTED]")
            .finish()
    }
}

fn sha256_bytes(input: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(input);
    hasher.finalize().into()
}
