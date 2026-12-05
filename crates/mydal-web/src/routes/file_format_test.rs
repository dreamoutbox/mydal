use crate::routes::file_format::{
    build_breadcrumbs, content_disposition_attachment, format_bytes, parent_prefix,
    sanitize_upload_remote_path,
};

#[test]
fn formats_human_readable_byte_sizes() {
    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(1536), "1.5 KiB");
    assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MiB");
    assert_eq!(format_bytes(10 * 1024 * 1024 * 1024), "10.00 GiB");
}

#[test]
fn builds_breadcrumbs_and_parent_prefixes() {
    assert!(build_breadcrumbs("").is_empty());
    assert_eq!(
        build_breadcrumbs("docs/2026/q4/"),
        vec![
            ("docs".to_owned(), "docs/".to_owned()),
            ("2026".to_owned(), "docs/2026/".to_owned()),
            ("q4".to_owned(), "docs/2026/q4/".to_owned()),
        ]
    );
    assert_eq!(parent_prefix(""), None);
    assert_eq!(parent_prefix("docs/"), Some(String::new()));
    assert_eq!(parent_prefix("docs/2026/"), Some("docs/".to_owned()));
}

#[test]
fn sanitizes_upload_paths_and_blocks_traversal() {
    assert_eq!(
        sanitize_upload_remote_path("", "report.pdf").as_deref(),
        Some("report.pdf")
    );
    assert_eq!(
        sanitize_upload_remote_path("docs/", "sub/report.pdf").as_deref(),
        Some("docs/sub/report.pdf")
    );
    assert_eq!(
        sanitize_upload_remote_path("docs/", r"sub\win.txt").as_deref(),
        Some("docs/sub/win.txt")
    );
    assert_eq!(sanitize_upload_remote_path("docs/", "../escape.txt"), None);
    assert_eq!(sanitize_upload_remote_path("docs/", "bad\r\nname"), None);
    assert_eq!(sanitize_upload_remote_path("docs/", ""), None);
}

#[test]
fn builds_safe_content_disposition_headers() {
    let simple = content_disposition_attachment("report.pdf");
    assert_eq!(
        simple,
        "attachment; filename=\"report.pdf\"; filename*=UTF-8''report.pdf"
    );

    let injected = content_disposition_attachment("evil\";\r\nX-Injected: 1.txt");
    assert!(!injected.contains('\r'));
    assert!(!injected.contains('\n'));
    assert!(injected.starts_with("attachment; filename=\""));
}
