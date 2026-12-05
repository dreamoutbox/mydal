use crate::auth::PasswordVerifier;

#[test]
fn verifies_matching_and_rejects_mismatched_passwords() {
    let verifier = PasswordVerifier::new("correct-horse-battery-staple");
    assert!(verifier.verify("correct-horse-battery-staple"));
    assert!(!verifier.verify("wrong-password"));
    assert!(!verifier.verify("correct-horse-battery-stapl"));
    assert!(!verifier.verify(""));
    assert!(!verifier.verify("correct-horse-battery-staple "));

    let debug = format!("{verifier:?}");
    assert!(!debug.contains("correct-horse"));
    assert!(debug.contains("[REDACTED]"));
}
