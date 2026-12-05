use crate::url_encode::{decode_form_pairs, encode_query_value};

#[test]
fn decodes_repeated_form_keys_and_percent_encoding() {
    let body =
        b"prefix=docs%2F2026%2F&targets=docs%2F2026%2Fa+file.txt&targets=docs%2F2026%2Fsub%2F";
    let pairs = decode_form_pairs(body);
    assert_eq!(
        pairs,
        vec![
            ("prefix".to_owned(), "docs/2026/".to_owned()),
            ("targets".to_owned(), "docs/2026/a file.txt".to_owned()),
            ("targets".to_owned(), "docs/2026/sub/".to_owned()),
        ]
    );

    let encoded = encode_query_value("a/b c");
    assert_eq!(encoded, "a%2Fb%20c");
}
