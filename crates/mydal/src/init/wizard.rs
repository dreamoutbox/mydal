use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use inquire::validator::Validation;
use inquire::{Confirm, Password, PasswordDisplayMode, Select, Text};
use mydal_core::config::discovery;
use mydal_core::config::gitignore;
use mydal_core::config::writer;
use mydal_core::config::{DropboxConfig, S3Config, StorageConfig, StorageKind, StorageName};
use mydal_core::operator::build_operator;

use crate::auth::run_interactive_dropbox_oauth;
use crate::init::init_answers::{suggested_file_names, validate_config_file_name};
use crate::init::{
    DropboxAuthChoice, InitAnswers, SaveLocation, apply_init_answers, is_secret_config_file,
};

const AWS_REGIONS: &[&str] = &[
    "us-east-1",
    "us-east-2",
    "us-west-1",
    "us-west-2",
    "eu-west-1",
    "eu-central-1",
    "ap-southeast-1",
    "ap-northeast-1",
    "Custom...",
];

const CUSTOM_FILE_OPTION: &str = "Custom filename (e.g. mydal.dev.toml)...";

/// Runs the interactive `mydal init` setup wizard.
///
/// # Errors
///
/// Returns an error if the user cancels a prompt, validation fails, or saving
/// the configuration fails.
pub async fn run_init_wizard(project_dir: &Path) -> Result<()> {
    let kind = Select::new(
        "Select storage type:",
        vec![StorageKind::S3, StorageKind::Dropbox],
    )
    .prompt()
    .context("storage type selection cancelled")?;

    let default_name = match kind {
        StorageKind::S3 => "mys3",
        StorageKind::Dropbox => "mydropbox",
    };

    let raw_name = Text::new("Storage name:")
        .with_default(default_name)
        .with_validator(|input: &str| match StorageName::new(input.trim()) {
            Ok(_) => Ok(Validation::Valid),
            Err(err) => Ok(Validation::Invalid(err.to_string().into())),
        })
        .prompt()
        .context("storage name prompt cancelled")?;
    let name = StorageName::new(raw_name.trim())?;

    let config = match kind {
        StorageKind::S3 => prompt_s3_config()?,
        StorageKind::Dropbox => prompt_dropbox_config().await?,
    };

    let (location, target_dir) = prompt_save_location(project_dir)?;
    let file_name = prompt_file_name(&target_dir)?;
    let target_path = target_dir.join(&file_name);

    if writer::storage_exists_in_file(&target_path, &name)? {
        let overwrite = Confirm::new(&format!(
            "Storage '{name}' already exists in '{}'. Overwrite?",
            target_path.display()
        ))
        .with_default(false)
        .prompt()
        .context("overwrite confirmation cancelled")?;

        if !overwrite {
            println!("Aborted without modifying '{}'.", target_path.display());
            return Ok(());
        }
    }

    let update_gitignore = should_update_gitignore(project_dir, location, &file_name)?;

    let answers = InitAnswers {
        name,
        config,
        location,
        target_path,
        update_gitignore,
        project_dir: project_dir.to_path_buf(),
    };

    let gitignore_updated = apply_init_answers(&answers)?;
    println!(
        "Saved storage '{}' to '{}'.",
        answers.name,
        answers.target_path.display()
    );
    if gitignore_updated {
        println!(
            "Added '{}' to '{}'.",
            gitignore::SECRET_CONFIG_GITIGNORE_PATTERN,
            project_dir.join(".gitignore").display()
        );
    }

    maybe_run_connectivity_check(&answers.name, &answers.config).await?;
    Ok(())
}

fn prompt_s3_config() -> Result<StorageConfig> {
    let selected_region = Select::new("Select S3 region:", AWS_REGIONS.to_vec())
        .prompt()
        .context("region selection cancelled")?;

    let region = if selected_region == "Custom..." {
        prompt_non_empty_text("Custom S3 region:", None)?
    } else {
        selected_region.to_owned()
    };

    let raw_endpoint = Text::new("Custom S3 endpoint (leave blank for AWS):")
        .with_help_message("For local RustFS dev storage, use http://localhost:9000")
        .prompt()
        .context("endpoint prompt cancelled")?;
    let endpoint = (!raw_endpoint.trim().is_empty()).then(|| raw_endpoint.trim().to_owned());

    let bucket = prompt_non_empty_text("S3 bucket name:", None)?;
    let access_key_id = prompt_non_empty_text("S3 access key ID:", None)?;
    let secret_access_key = prompt_non_empty_secret("S3 secret access key:")?;

    Ok(StorageConfig::S3(S3Config {
        bucket,
        region,
        access_key_id,
        secret_access_key,
        endpoint,
    }))
}

async fn prompt_dropbox_config() -> Result<StorageConfig> {
    let app_key = prompt_non_empty_text("Dropbox app key:", None)?;
    let app_secret = prompt_non_empty_secret("Dropbox app secret:")?;

    let choice = Select::new(
        "How would you like to obtain a Dropbox refresh token?",
        vec![
            DropboxAuthChoice::AuthorizeNow,
            DropboxAuthChoice::PasteRefreshToken,
        ],
    )
    .prompt()
    .context("Dropbox auth choice cancelled")?;

    let refresh_token = match choice {
        DropboxAuthChoice::AuthorizeNow => {
            run_interactive_dropbox_oauth(&app_key, &app_secret).await?
        }
        DropboxAuthChoice::PasteRefreshToken => {
            let token = Password::new(
                "Dropbox refresh token (leave blank to run 'mydal <name> auth' later):",
            )
            .with_display_mode(PasswordDisplayMode::Masked)
            .without_confirmation()
            .prompt()
            .context("refresh token prompt cancelled")?;
            token.trim().to_owned()
        }
    };

    Ok(StorageConfig::Dropbox(DropboxConfig {
        app_key,
        app_secret,
        refresh_token,
    }))
}

fn prompt_save_location(project_dir: &Path) -> Result<(SaveLocation, PathBuf)> {
    let location = Select::new(
        "Where should this config be saved?",
        vec![SaveLocation::Project, SaveLocation::Global],
    )
    .prompt()
    .context("save location selection cancelled")?;

    let dir = match location {
        SaveLocation::Project => project_dir.to_path_buf(),
        SaveLocation::Global => discovery::default_global_config_dir()
            .context("could not determine global config directory (~/.config/mydal)")?,
    };

    if location == SaveLocation::Global && !dir.exists() {
        fs::create_dir_all(&dir).with_context(|| {
            format!(
                "failed to create global config directory '{}'",
                dir.display()
            )
        })?;
    }

    Ok((location, dir))
}

fn prompt_file_name(target_dir: &Path) -> Result<String> {
    let mut options = suggested_file_names(target_dir);
    options.push(CUSTOM_FILE_OPTION.to_owned());

    let choice = Select::new("Config file name:", options)
        .prompt()
        .context("file name selection cancelled")?;

    if choice != CUSTOM_FILE_OPTION {
        return Ok(choice);
    }

    let custom = Text::new("Enter config file name:")
        .with_default("mydal.dev.toml")
        .with_validator(|input: &str| match validate_config_file_name(input) {
            Ok(()) => Ok(Validation::Valid),
            Err(msg) => Ok(Validation::Invalid(msg.into())),
        })
        .prompt()
        .context("custom file name prompt cancelled")?;

    let trimmed = custom.trim().to_owned();
    if let Err(msg) = validate_config_file_name(&trimmed) {
        bail!("{msg}");
    }
    Ok(trimmed)
}

fn should_update_gitignore(
    project_dir: &Path,
    location: SaveLocation,
    file_name: &str,
) -> Result<bool> {
    if location != SaveLocation::Project || !is_secret_config_file(file_name) {
        return Ok(false);
    }

    let gitignore_path = project_dir.join(".gitignore");
    if gitignore::gitignore_has_secret_pattern(&gitignore_path)? {
        return Ok(false);
    }

    let add = Confirm::new(&format!(
        "Add '{}' to '{}' so secrets stay out of Git?",
        gitignore::SECRET_CONFIG_GITIGNORE_PATTERN,
        gitignore_path.display()
    ))
    .with_default(true)
    .prompt()
    .context("gitignore confirmation cancelled")?;

    Ok(add)
}

async fn maybe_run_connectivity_check(name: &StorageName, config: &StorageConfig) -> Result<()> {
    if let StorageConfig::Dropbox(dbx) = config
        && dbx.refresh_token.trim().is_empty()
    {
        println!("Skipping connectivity check. Run 'mydal {name} auth' to authorize Dropbox.");
        return Ok(());
    }

    let run_check = Confirm::new("Test connectivity to this storage now?")
        .with_default(true)
        .prompt()
        .context("connectivity check prompt cancelled")?;

    if !run_check {
        return Ok(());
    }

    let op = build_operator(name, config)?;
    op.check()
        .await
        .with_context(|| format!("connectivity check failed for storage '{name}'"))?;
    println!("Connectivity check succeeded for '{name}'.");
    Ok(())
}

fn prompt_non_empty_text(label: &str, default: Option<&str>) -> Result<String> {
    let mut prompt = Text::new(label).with_validator(|input: &str| {
        if input.trim().is_empty() {
            Ok(Validation::Invalid("value must not be empty".into()))
        } else {
            Ok(Validation::Valid)
        }
    });
    if let Some(val) = default {
        prompt = prompt.with_default(val);
    }
    let answer = prompt.prompt().context("prompt cancelled")?;
    Ok(answer.trim().to_owned())
}

fn prompt_non_empty_secret(label: &str) -> Result<String> {
    let answer = Password::new(label)
        .with_display_mode(PasswordDisplayMode::Masked)
        .without_confirmation()
        .with_validator(|input: &str| {
            if input.trim().is_empty() {
                Ok(Validation::Invalid("value must not be empty".into()))
            } else {
                Ok(Validation::Valid)
            }
        })
        .prompt()
        .context("secret prompt cancelled")?;
    Ok(answer.trim().to_owned())
}
