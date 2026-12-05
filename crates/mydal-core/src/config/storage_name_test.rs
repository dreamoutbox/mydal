use std::str::FromStr;

use crate::config::StorageName;

#[test]
fn accepts_valid_identifiers() {
    for raw in ["mys3", "my_dropbox", "prod-s3-1", "a", "09"] {
        let name = StorageName::from_str(raw).unwrap();
        assert_eq!(name.as_str(), raw);
        assert_eq!(name.to_string(), raw);
    }
}

#[test]
fn rejects_empty_name() {
    let err = StorageName::new("").unwrap_err();
    assert!(err.to_string().contains("empty"), "got: {err}");
}

#[test]
fn rejects_reserved_names() {
    for reserved in ["init", "help"] {
        let err = StorageName::new(reserved).unwrap_err();
        assert!(err.to_string().contains("reserved"), "got: {err}");
    }
}

#[test]
fn rejects_disallowed_characters() {
    for bad in ["MyS3", "my.s3", "my/s3", "my s3", "s3!"] {
        assert!(
            StorageName::new(bad).is_err(),
            "expected '{bad}' to be rejected"
        );
    }
}
