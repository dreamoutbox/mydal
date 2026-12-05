use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use inquire::Text;
use inquire::validator::Validation;
use mydal_core::config::writer;
use mydal_core::config::{DropboxConfig, StorageConfig};
use mydal_core::dropbox::{build_authorize_url, exchange_authorization_code};
use mydal_core::operator::build_operator;

use crate::cli::ResolvedDispatch;

/// Runs the interactive Dropbox OAuth 2 offline code flow: prints and tries to
/// open the authorize URL, asks the user to paste the authorization code, and
/// exchanges it for a long-lived refresh token.
///
/// # Errors
///
/// Returns an error if the URL cannot be constructed, the user cancels the
/// prompt, or Dropbox rejects the code exchange.
pub async fn run_interactive_dropbox_oauth(app_key: &str, app_secret: &str) -> Result<String> {
    let url = build_authorize_url(app_key)?;

    println!("\nOpen this URL in your browser to authorize Dropbox:");
    println!("  {url}\n");

    if try_open_in_browser(&url) {
        println!("Attempted to open the URL in your default browser.");
    }

    println!(
        "Note: Dropbox access tokens are short-lived and refreshed automatically by mydal.\n\
         Approve access, copy the authorization code shown by Dropbox, and paste it below."
    );

    let code = Text::new("Dropbox authorization code:")
        .with_validator(|input: &str| {
            if input.trim().is_empty() {
                Ok(Validation::Invalid(
                    "authorization code must not be empty".into(),
                ))
            } else {
                Ok(Validation::Valid)
            }
        })
        .prompt()
        .context("authorization code prompt cancelled")?;

    let token_response = exchange_authorization_code(app_key, app_secret, code.trim())
        .await
        .context("Dropbox OAuth token exchange failed")?;

    Ok(token_response.refresh_token)
}

/// Executes `mydal <dropbox-storage> auth`: obtains a fresh refresh token,
/// writes it back into the storage's source config file, and verifies
/// connectivity via OpenDAL.
///
/// # Errors
///
/// Returns an error if the storage is not Dropbox, the OAuth exchange fails,
/// config write-back fails, or the connectivity check fails.
pub async fn run_dropbox_auth_command(dispatch: &ResolvedDispatch) -> Result<()> {
    let StorageConfig::Dropbox(existing) = &dispatch.storage.config else {
        bail!(
            "storage '{}' is not a Dropbox storage; 'auth' is only supported for Dropbox",
            dispatch.name
        );
    };

    let refresh_token =
        run_interactive_dropbox_oauth(&existing.app_key, &existing.app_secret).await?;

    writer::update_dropbox_refresh_token(
        &dispatch.storage.source_path,
        &dispatch.name,
        &refresh_token,
    )?;

    println!(
        "Updated refresh_token for '{}' in '{}'.",
        dispatch.name,
        dispatch.storage.source_path.display()
    );

    let updated = StorageConfig::Dropbox(DropboxConfig {
        app_key: existing.app_key.clone(),
        app_secret: existing.app_secret.clone(),
        refresh_token,
    });
    let op = build_operator(&dispatch.name, &updated)?;
    op.check()
        .await
        .with_context(|| format!("connectivity check failed for '{}'", dispatch.name))?;

    println!("Connectivity check succeeded for '{}'.", dispatch.name);
    Ok(())
}

fn try_open_in_browser(url: &str) -> bool {
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };

    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", "", url]);
        c
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };

    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}
