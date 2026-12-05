use opendal::Metadata;
use serde::Serialize;

/// Metadata for a single file or directory entry returned from remote storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemoteEntry {
    /// Full normalized remote path (directories end with `/`).
    pub path: String,
    /// Display basename without trailing `/` (empty for storage root).
    pub name: String,
    /// `true` when this entry represents a directory/prefix.
    pub is_dir: bool,
    /// Size in bytes for files (`None` for directories).
    pub size: Option<u64>,
    /// Last-modified timestamp formatted as RFC 3339 UTC, if provided by backend.
    pub last_modified: Option<String>,
    /// MIME content type, if provided by backend.
    pub content_type: Option<String>,
}

impl RemoteEntry {
    /// Constructs a [`RemoteEntry`] from a normalized path and OpenDAL metadata.
    #[must_use]
    pub fn from_metadata(mut path: String, meta: &Metadata) -> Self {
        let is_dir = meta.is_dir() || path.ends_with('/');
        if is_dir && !path.is_empty() && !path.ends_with('/') {
            path.push('/');
        }

        let trimmed = path.trim_end_matches('/');
        let name = trimmed.rsplit('/').next().unwrap_or(trimmed).to_owned();

        let size = (!is_dir).then(|| meta.content_length());
        let last_modified = meta.last_modified().map(|ts| ts.to_string());
        let content_type = meta.content_type().map(str::to_owned);

        Self {
            path,
            name,
            is_dir,
            size,
            last_modified,
            content_type,
        }
    }
}
