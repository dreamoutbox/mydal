use std::fmt::Write as _;

/// Percent-encodes `input` for safe inclusion in a URL query parameter value.
#[must_use]
pub fn encode_query_value(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if matches!(
            byte,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~'
        ) {
            out.push(byte as char);
        } else {
            // Writing into a String is infallible.
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}
