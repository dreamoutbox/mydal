/// Normalized target for a remote `delete` operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteTarget {
    /// Explicit directory path (ended with `/`), normalized as `"dir/"`.
    Directory(String),
    /// Path without trailing `/`; may match a file or a directory prefix.
    Path(String),
}
