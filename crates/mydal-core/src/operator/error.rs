use thiserror::Error;

/// Errors returned when constructing an OpenDAL [`opendal::Operator`].
#[derive(Debug, Error)]
pub enum OperatorError {
    #[error("storage '{storage}' has an empty required field '{field}'")]
    EmptyField {
        storage: String,
        field: &'static str,
    },

    #[error(
        "storage '{storage}' has no refresh_token configured; run 'mydal {storage} auth' to authorize Dropbox"
    )]
    MissingRefreshToken { storage: String },

    #[error("failed to initialize operator for storage '{storage}': {source}")]
    Build {
        storage: String,
        source: opendal::Error,
    },
}
