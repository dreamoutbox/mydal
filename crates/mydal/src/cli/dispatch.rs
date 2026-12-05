use std::ffi::OsString;
use std::fmt::Write as _;

use anyhow::{Result, bail};
use clap::{CommandFactory, FromArgMatches};
use mydal_core::config::{StorageKind, StorageName, StorageRegistry};

use crate::cli::{ResolvedDispatch, StorageAction, StorageCli};

/// Parses `<storage> <action> ...` arguments from an external subcommand into
/// the storage name string and parsed [`StorageAction`].
///
/// # Errors
///
/// Returns an error if the argument vector is empty or if `clap` rejects the
/// action syntax (including `--help`).
fn parse_storage_action(raw_args: &[OsString]) -> Result<(String, StorageAction)> {
    let Some((first, rest)) = raw_args.split_first() else {
        bail!("missing storage name; run 'mydal --help' for usage");
    };

    let storage_name = first.to_string_lossy().into_owned();
    let bin_name = format!("mydal {storage_name}");

    let mut argv = Vec::with_capacity(rest.len() + 1);
    argv.push(OsString::from(&bin_name));
    argv.extend(rest.iter().cloned());

    let cmd = StorageCli::command().bin_name(bin_name);
    let matches = cmd.try_get_matches_from(argv)?;
    let parsed = StorageCli::from_arg_matches(&matches)?;
    Ok((storage_name, parsed.action))
}

/// Resolves a dynamic storage command against `registry` and validates
/// backend-specific constraints (such as `auth` being Dropbox-only).
///
/// # Errors
///
/// Returns an error if the storage name is not configured, if the action syntax
/// is invalid, or if `auth` is invoked on a non-Dropbox storage.
pub fn resolve_dispatch(
    raw_args: &[OsString],
    registry: &StorageRegistry,
) -> Result<ResolvedDispatch> {
    let Some((first, rest)) = raw_args.split_first() else {
        bail!("missing storage name; run 'mydal --help' for usage");
    };

    let raw_name = first.to_string_lossy().into_owned();
    let wants_help = rest
        .first()
        .and_then(|arg| arg.to_str())
        .is_some_and(|arg| arg == "--help" || arg == "-h" || arg == "help");

    if wants_help {
        // Delegate straight to clap so help renders even before config validation.
        let _ = parse_storage_action(raw_args)?;
    }

    let Some(resolved) = registry.get(&raw_name) else {
        let available = format_available_storages(registry);
        bail!("unknown storage '{raw_name}'.\n{available}");
    };

    let (_, action) = parse_storage_action(raw_args)?;
    let name = StorageName::new(raw_name)?;

    if matches!(action, StorageAction::Auth) && resolved.config.kind() != StorageKind::Dropbox {
        bail!(
            "storage '{name}' is of type '{}'; 'auth' is only supported for Dropbox storages",
            resolved.config.kind()
        );
    }

    Ok(ResolvedDispatch {
        name,
        // Clone owned entry so dispatch does not borrow from the registry.
        storage: resolved.clone(),
        action,
    })
}

/// Formats configured storages and their source file paths for help and error
/// output.
#[must_use]
pub fn format_available_storages(registry: &StorageRegistry) -> String {
    if registry.is_empty() {
        return "No storages configured. Run 'mydal init' to create one.".to_owned();
    }

    let mut out = String::from("Available storages:\n");
    for (name, resolved) in registry.entries() {
        // Writing into a String via fmt::Write is infallible.
        let _ = writeln!(
            out,
            "  {name} ({})  [{}]",
            resolved.config.kind(),
            resolved.source_path.display()
        );
    }
    out.trim_end().to_owned()
}
