use std::fmt::Write as _;

use crate::url_encode::encode_query_value;

/// Formats a byte count into a human-readable IEC unit string (`B`, `KiB`,
/// `MiB`, `GiB`, `TiB`).
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;
    const TIB: u64 = GIB * 1024;

    if bytes < KIB {
        return format!("{bytes} B");
    }
    if bytes < MIB {
        return format!("{:.1} KiB", bytes as f64 / KIB as f64);
    }
    if bytes < GIB {
        return format!("{:.1} MiB", bytes as f64 / MIB as f64);
    }
    if bytes < TIB {
        return format!("{:.2} GiB", bytes as f64 / GIB as f64);
    }
    format!("{:.2} TiB", bytes as f64 / TIB as f64)
}

/// Builds `(label, normalized_prefix)` breadcrumb segments for a normalized
/// remote directory prefix (e.g. `"docs/2026/"`).
#[must_use]
pub fn build_breadcrumbs(prefix: &str) -> Vec<(String, String)> {
    let trimmed = prefix.trim_matches('/');
    if trimmed.is_empty() {
        return Vec::new();
    }

    let mut crumbs = Vec::new();
    let mut running = String::new();
    for segment in trimmed.split('/').filter(|s| !s.is_empty()) {
        running.push_str(segment);
        running.push('/');
        crumbs.push((segment.to_owned(), running.clone()));
    }
    crumbs
}

/// Returns the parent directory prefix of a normalized non-empty directory
/// prefix (`"docs/2026/"` -> `Some("docs/")`, `"docs/"` -> `Some("")`,
/// `""` -> `None`).
#[must_use]
pub fn parent_prefix(prefix: &str) -> Option<String> {
    let trimmed = prefix.trim_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.rsplit_once('/') {
        Some((parent, _)) => Some(format!("{parent}/")),
        None => Some(String::new()),
    }
}

/// Joins a normalized directory prefix with a browser-supplied uploaded file
/// name or relative path, rejecting empty or traversal (`..`) segments.
#[must_use]
pub fn sanitize_upload_remote_path(current_prefix: &str, raw_filename: &str) -> Option<String> {
    let normalized_slashes = raw_filename.replace('\\', "/");
    let mut clean_segments = Vec::new();
    for segment in normalized_slashes.split('/') {
        let trimmed = segment.trim();
        if trimmed.is_empty() || trimmed == "." {
            continue;
        }
        if trimmed == ".." || trimmed.chars().any(|c| c.is_control()) {
            return None;
        }
        clean_segments.push(trimmed);
    }

    if clean_segments.is_empty() {
        return None;
    }

    let rel = clean_segments.join("/");
    let base = current_prefix.trim_matches('/');
    if base.is_empty() {
        Some(rel)
    } else {
        Some(format!("{base}/{rel}"))
    }
}

/// Builds a safe `Content-Disposition: attachment` header value with both an
/// ASCII fallback `filename` and RFC 5987 UTF-8 `filename*`.
#[must_use]
pub fn content_disposition_attachment(raw_name: &str) -> String {
    let safe_base = raw_name
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("download");

    let mut ascii_fallback = String::with_capacity(safe_base.len());
    for ch in safe_base.chars() {
        if ch.is_ascii_graphic() && !matches!(ch, '"' | '\\' | ';') {
            ascii_fallback.push(ch);
        } else if ch == ' ' {
            ascii_fallback.push(' ');
        } else {
            ascii_fallback.push('_');
        }
    }
    if ascii_fallback.trim().is_empty() {
        ascii_fallback = "download".to_owned();
    }

    let encoded_utf8 = encode_query_value(safe_base);
    let mut header = String::with_capacity(ascii_fallback.len() + encoded_utf8.len() + 40);
    // Writing into a String is infallible.
    let _ = write!(
        header,
        "attachment; filename=\"{ascii_fallback}\"; filename*=UTF-8''{encoded_utf8}"
    );
    header
}
