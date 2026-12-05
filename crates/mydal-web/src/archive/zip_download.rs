use std::fmt;

use mydal_core::ops::ByteChunkStream;

/// Streaming temporary ZIP archive ready to be sent as an HTTP download
/// response.
///
/// The backing temporary directory is owned by [`Self::stream`] and cleaned up
/// automatically once streaming finishes or the stream is dropped.
pub struct ZipDownload {
    pub file_name: String,
    pub size: u64,
    pub stream: ByteChunkStream,
}

impl fmt::Debug for ZipDownload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ZipDownload")
            .field("file_name", &self.file_name)
            .field("size", &self.size)
            .field("stream", &"<stream>")
            .finish()
    }
}
