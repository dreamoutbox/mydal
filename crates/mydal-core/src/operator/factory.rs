use opendal::Operator;
use opendal::layers::RetryLayer;
use opendal::services::{Dropbox, S3};

use crate::config::{DropboxConfig, S3Config, StorageConfig, StorageName};
use crate::operator::OperatorError;

/// Builds a configured OpenDAL [`Operator`] for the named storage.
///
/// Installs OpenDAL's default HTTP transport once on first call, attaches a
/// retry layer, and disables implicit environment/profile credential loading
/// for S3 so behavior comes strictly from `mydal` configuration.
///
/// # Errors
///
/// Returns [`OperatorError`] if required credentials are blank or if OpenDAL
/// rejects the backend configuration.
pub fn build_operator(
    name: &StorageName,
    config: &StorageConfig,
) -> Result<Operator, OperatorError> {
    opendal::install_default();

    match config {
        StorageConfig::S3(s3) => build_s3_operator(name, s3),
        StorageConfig::Dropbox(dropbox) => build_dropbox_operator(name, dropbox),
    }
}

fn build_s3_operator(name: &StorageName, cfg: &S3Config) -> Result<Operator, OperatorError> {
    require_non_empty(name, "bucket", &cfg.bucket)?;
    require_non_empty(name, "region", &cfg.region)?;
    require_non_empty(name, "access_key_id", &cfg.access_key_id)?;
    require_non_empty(name, "secret_access_key", &cfg.secret_access_key)?;

    let mut builder = S3::default()
        .bucket(&cfg.bucket)
        .region(&cfg.region)
        .access_key_id(&cfg.access_key_id)
        .secret_access_key(&cfg.secret_access_key)
        .disable_config_load()
        .disable_ec2_metadata();

    if let Some(endpoint) = cfg.endpoint.as_deref()
        && !endpoint.trim().is_empty()
    {
        builder = builder.endpoint(endpoint);
    }

    let operator = Operator::new(builder)
        .map_err(|source| OperatorError::Build {
            storage: name.to_string(),
            source,
        })?
        .layer(RetryLayer::new());

    Ok(operator)
}

fn build_dropbox_operator(
    name: &StorageName,
    cfg: &DropboxConfig,
) -> Result<Operator, OperatorError> {
    require_non_empty(name, "app_key", &cfg.app_key)?;
    require_non_empty(name, "app_secret", &cfg.app_secret)?;

    if cfg.refresh_token.trim().is_empty() {
        return Err(OperatorError::MissingRefreshToken {
            storage: name.to_string(),
        });
    }

    let builder = Dropbox::default()
        .client_id(&cfg.app_key)
        .client_secret(&cfg.app_secret)
        .refresh_token(&cfg.refresh_token);

    let operator = Operator::new(builder)
        .map_err(|source| OperatorError::Build {
            storage: name.to_string(),
            source,
        })?
        .layer(RetryLayer::new());

    Ok(operator)
}

fn require_non_empty(
    name: &StorageName,
    field: &'static str,
    value: &str,
) -> Result<(), OperatorError> {
    if value.trim().is_empty() {
        return Err(OperatorError::EmptyField {
            storage: name.to_string(),
            field,
        });
    }
    Ok(())
}
