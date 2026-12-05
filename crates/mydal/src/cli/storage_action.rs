use std::path::PathBuf;

use clap::Subcommand;

/// Operations available under `mydal <storage> <action>`.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum StorageAction {
    /// List files and directories at a remote path.
    List {
        /// Remote directory path to list.
        #[arg(default_value = "/")]
        path: String,

        /// Recursively list all nested entries.
        #[arg(short, long)]
        recursive: bool,
    },

    /// Upload a local file or directory (recursively) to remote storage.
    Upload {
        /// Path to the local source file or directory.
        local: PathBuf,

        /// Destination path in remote storage (trailing `/` keeps the local file name for single files).
        remote: String,
    },

    /// Download a remote file or directory (recursively) to local disk.
    Download {
        /// Source file or directory path in remote storage.
        remote: String,

        /// Destination local file or directory.
        local: PathBuf,

        /// Overwrite existing local file(s).
        #[arg(short, long)]
        force: bool,
    },

    /// Delete a file or directory (recursively) from remote storage.
    Delete {
        /// Path of the file or directory to delete in remote storage.
        remote: String,

        /// Ignore missing paths instead of returning an error.
        #[arg(short, long)]
        force: bool,
    },

    /// Test connectivity and credentials for this storage.
    Check,

    /// Authorize Dropbox OAuth and save a refresh token (Dropbox storages only).
    ///
    /// Dropbox access tokens are short-lived and automatically refreshed by
    /// `mydal` using the stored refresh token. Re-run `auth` if the refresh
    /// token is revoked or after changing your Dropbox app's scopes.
    Auth,
}
