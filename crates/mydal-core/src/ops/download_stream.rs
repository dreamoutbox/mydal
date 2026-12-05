use std::fmt;
use std::pin::Pin;

use bytes::Bytes;
use futures::Stream;

use crate::ops::{OpsError, RemoteEntry};

/// Boxed async stream yielding raw byte chunks of a downloaded remote object.
pub type ByteChunkStream = Pin<Box<dyn Stream<Item = Result<Bytes, OpsError>> + Send + 'static>>;

/// Metadata and streaming body for an opened remote object download.
pub struct DownloadStream {
    pub entry: RemoteEntry,
    pub stream: ByteChunkStream,
}

impl fmt::Debug for DownloadStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DownloadStream")
            .field("entry", &self.entry)
            .field("stream", &"<stream>")
            .finish()
    }
}
