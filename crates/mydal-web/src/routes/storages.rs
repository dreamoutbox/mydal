use mydal_core::config::{
    DropboxConfig, RedactedStorageDetails, S3Config, StorageConfig, StorageKind, StorageName,
};
use mydal_core::manager::{ManagerError, StorageUpdate};
use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::content::Form;
use topcoat::router::error::{SeeOther, not_found};
use topcoat::router::{page, path_param, query_params, route};
use topcoat::view::{View, class, view};

use crate::app_state::app_state;
use crate::auth::require_page_auth;
use crate::ui::{FlashMessage, app_shell, redirect_with_error, redirect_with_notice};

path_param!(name: StorageName else not_found);

#[query_params]
struct NewStorageQuery {
    kind: Option<String>,
    notice: Option<String>,
    error: Option<String>,
}

#[query_params]
struct FlashOnlyQuery {
    notice: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateStorageForm {
    kind: String,
    name: String,
    config_file: String,
    #[serde(default)]
    bucket: String,
    #[serde(default)]
    region: String,
    #[serde(default)]
    endpoint: String,
    #[serde(default)]
    access_key_id: String,
    #[serde(default)]
    secret_access_key: String,
    #[serde(default)]
    app_key: String,
    #[serde(default)]
    app_secret: String,
    #[serde(default)]
    refresh_token: String,
}

#[derive(Deserialize)]
pub struct EditStorageForm {
    kind: String,
    #[serde(default)]
    bucket: String,
    #[serde(default)]
    region: String,
    #[serde(default)]
    endpoint: String,
    #[serde(default)]
    access_key_id: String,
    #[serde(default)]
    secret_access_key: String,
    #[serde(default)]
    app_key: String,
    #[serde(default)]
    app_secret: String,
    #[serde(default)]
    refresh_token: String,
}

#[derive(Deserialize)]
pub struct DeleteStorageForm {
    #[serde(default)]
    confirm: String,
}

/// Renders the form to add a new S3 or Dropbox storage backend.
#[page("/storages/new")]
pub async fn new_storage_page(cx: &Cx) -> Result<impl View> {
    require_page_auth(cx).await?;

    let state = app_state(cx);
    let query = query_params::<NewStorageQuery>(cx).ok();
    let flash = FlashMessage::from_query(
        query.and_then(|q| q.notice.as_deref()),
        query.and_then(|q| q.error.as_deref()),
    );
    let selected_kind = match query.and_then(|q| q.kind.as_deref()) {
        Some("dropbox") => StorageKind::Dropbox,
        _ => StorageKind::S3,
    };
    let config_files = state.manager.config_files();
    let is_writable = state.manager.is_config_dir_writable();
    let kind_value = match selected_kind {
        StorageKind::S3 => "s3",
        StorageKind::Dropbox => "dropbox",
    };

    Ok(view! {
        app_shell(
            title: "Add Storage".to_owned(),
            flash: flash,
            <div class="flex items-center justify-between border-b border-slate-800 pb-4">
                <div>
                    <h1 class="text-2xl font-semibold text-white">"Add Storage Backend"</h1>
                    <p class="mt-1 text-sm text-slate-400">"Create an S3 or Dropbox storage entry in your mounted config directory."</p>
                </div>
                <a href="/" class="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-300 hover:bg-slate-800">
                    "Back"
                </a>
            </div>

            if !is_writable {
                <div class="rounded-lg border border-amber-500/40 bg-amber-950/40 px-4 py-3 text-sm text-amber-200">
                    "Config directory is read-only; saving a new storage requires a writable mount."
                </div>
            }

            <div class="flex items-center gap-2">
                <a
                    href="/storages/new?kind=s3"
                    class=(class!(
                        "rounded-lg px-4 py-2 text-sm font-medium border transition-colors",
                        "bg-indigo-600/20 border-indigo-500 text-indigo-200" if selected_kind == StorageKind::S3,
                        "border-slate-700 text-slate-300 hover:bg-slate-800" if selected_kind != StorageKind::S3,
                    ))
                >
                    "S3 / S3-compatible"
                </a>
                <a
                    href="/storages/new?kind=dropbox"
                    class=(class!(
                        "rounded-lg px-4 py-2 text-sm font-medium border transition-colors",
                        "bg-indigo-600/20 border-indigo-500 text-indigo-200" if selected_kind == StorageKind::Dropbox,
                        "border-slate-700 text-slate-300 hover:bg-slate-800" if selected_kind != StorageKind::Dropbox,
                    ))
                >
                    "Dropbox"
                </a>
            </div>

            <form method="post" action="/storages/new" class="max-w-2xl rounded-xl border border-slate-800 bg-slate-900/70 p-6 space-y-5">
                <input type="hidden" name="kind" value=(kind_value)>

                <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                    <div>
                        <label for="name" class="block text-sm font-medium text-slate-300">"Storage name"</label>
                        <input
                            id="name"
                            name="name"
                            type="text"
                            required=(true)
                            placeholder=(if selected_kind == StorageKind::S3 { "mys3" } else { "mydropbox" })
                            class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                        >
                        <p class="mt-1 text-xs text-slate-500">"Lowercase letters, digits, '-' or '_'."</p>
                    </div>

                    <div>
                        <label for="config_file" class="block text-sm font-medium text-slate-300">"Config file"</label>
                        <input
                            id="config_file"
                            name="config_file"
                            type="text"
                            required=(true)
                            list="mydal-config-files"
                            value="mydal.toml"
                            class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white focus:border-indigo-500 focus:outline-none"
                        >
                        <datalist id="mydal-config-files">
                            for file in &config_files {
                                <option value=(file.as_str())></option>
                            }
                        </datalist>
                        <p class="mt-1 text-xs text-slate-500">"Use mydal.toml or mydal.<label>.toml."</p>
                    </div>
                </div>

                if selected_kind == StorageKind::S3 {
                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                        <div>
                            <label for="bucket" class="block text-sm font-medium text-slate-300">"Bucket"</label>
                            <input
                                id="bucket"
                                name="bucket"
                                type="text"
                                required=(true)
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white focus:border-indigo-500 focus:outline-none"
                            >
                        </div>
                        <div>
                            <label for="region" class="block text-sm font-medium text-slate-300">"Region"</label>
                            <input
                                id="region"
                                name="region"
                                type="text"
                                required=(true)
                                value="us-east-1"
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white focus:border-indigo-500 focus:outline-none"
                            >
                        </div>
                    </div>

                    <div>
                        <label for="endpoint" class="block text-sm font-medium text-slate-300">"Custom endpoint (optional)"</label>
                        <input
                            id="endpoint"
                            name="endpoint"
                            type="url"
                            placeholder="http://rustfs:9000"
                            class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                        >
                        <p class="mt-1 text-xs text-slate-500">"Leave blank for AWS S3. Set for RustFS, DigitalOcean Spaces, R2, etc."</p>
                    </div>

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                        <div>
                            <label for="access_key_id" class="block text-sm font-medium text-slate-300">"Access Key ID"</label>
                            <input
                                id="access_key_id"
                                name="access_key_id"
                                type="text"
                                required=(true)
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white focus:border-indigo-500 focus:outline-none"
                            >
                        </div>
                        <div>
                            <label for="secret_access_key" class="block text-sm font-medium text-slate-300">"Secret Access Key"</label>
                            <input
                                id="secret_access_key"
                                name="secret_access_key"
                                type="password"
                                required=(true)
                                autocomplete="new-password"
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white focus:border-indigo-500 focus:outline-none"
                            >
                        </div>
                    </div>
                } else {
                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                        <div>
                            <label for="app_key" class="block text-sm font-medium text-slate-300">"Dropbox App Key"</label>
                            <input
                                id="app_key"
                                name="app_key"
                                type="text"
                                required=(true)
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white focus:border-indigo-500 focus:outline-none"
                            >
                        </div>
                        <div>
                            <label for="app_secret" class="block text-sm font-medium text-slate-300">"Dropbox App Secret"</label>
                            <input
                                id="app_secret"
                                name="app_secret"
                                type="password"
                                required=(true)
                                autocomplete="new-password"
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white focus:border-indigo-500 focus:outline-none"
                            >
                        </div>
                    </div>

                    <div>
                        <label for="refresh_token" class="block text-sm font-medium text-slate-300">"Refresh token (optional)"</label>
                        <input
                            id="refresh_token"
                            name="refresh_token"
                            type="password"
                            autocomplete="new-password"
                            placeholder="Leave blank to authorize via Dropbox OAuth after saving"
                            class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                        >
                    </div>
                }

                <div class="flex items-center justify-end gap-3 pt-2 border-t border-slate-800">
                    <a href="/" class="rounded-lg border border-slate-700 px-4 py-2 text-sm text-slate-300 hover:bg-slate-800">
                        "Cancel"
                    </a>
                    <button
                        type="submit"
                        class="rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-500"
                    >
                        "Save storage"
                    </button>
                </div>
            </form>
        )
    })
}

/// Validates and persists a newly created storage backend.
#[route(POST "/storages/new")]
pub async fn create_storage_submit(
    cx: &Cx,
    Form(form): Form<CreateStorageForm>,
) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let kind_query = if form.kind == "dropbox" {
        "dropbox"
    } else {
        "s3"
    };
    let form_url = format!("/storages/new?kind={kind_query}");

    let storage_name = match StorageName::new(form.name.trim()) {
        Ok(valid) => valid,
        Err(err) => return Ok(redirect_with_error(&form_url, &err.to_string())),
    };

    let config = match form.kind.as_str() {
        "s3" => {
            let endpoint = non_empty_trimmed(&form.endpoint);
            StorageConfig::S3(S3Config {
                bucket: form.bucket.trim().to_owned(),
                region: form.region.trim().to_owned(),
                access_key_id: form.access_key_id.trim().to_owned(),
                secret_access_key: form.secret_access_key.trim().to_owned(),
                endpoint,
            })
        }
        "dropbox" => StorageConfig::Dropbox(DropboxConfig {
            app_key: form.app_key.trim().to_owned(),
            app_secret: form.app_secret.trim().to_owned(),
            refresh_token: form.refresh_token.trim().to_owned(),
        }),
        _ => {
            return Ok(redirect_with_error(
                &form_url,
                "Unsupported storage kind (expected 's3' or 'dropbox').",
            ));
        }
    };

    let needs_dropbox_oauth = matches!(
        &config,
        StorageConfig::Dropbox(dbx) if dbx.refresh_token.trim().is_empty()
    );

    let state = app_state(cx);
    match state
        .manager
        .upsert_storage(&form.config_file, &storage_name, &config)
    {
        Ok(saved_path) => {
            let saved_file = saved_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("mydal.toml");
            if needs_dropbox_oauth {
                let auth_url = format!("/storages/{storage_name}/auth");
                return Ok(redirect_with_notice(
                    &auth_url,
                    &format!(
                        "Saved '{storage_name}' to {saved_file}. Complete Dropbox OAuth below."
                    ),
                ));
            }
            Ok(redirect_with_notice(
                "/",
                &format!("Saved storage '{storage_name}' to {saved_file}."),
            ))
        }
        Err(err) => Ok(redirect_with_error(&form_url, &format_manager_error(&err))),
    }
}

/// Renders the edit and delete form for an existing storage backend without
/// exposing stored secrets in HTML inputs.
#[page("/storages/{name}/edit")]
pub async fn edit_storage_page(cx: &Cx) -> Result<impl View> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let state = app_state(cx);
    let summary = state
        .manager
        .get_storage_summary(storage_name)
        .map_err(|_| not_found())?;

    let query = query_params::<FlashOnlyQuery>(cx).ok();
    let flash = FlashMessage::from_query(
        query.and_then(|q| q.notice.as_deref()),
        query.and_then(|q| q.error.as_deref()),
    );
    let is_writable = state.manager.is_config_dir_writable();
    let source_file = summary
        .source_file_name()
        .unwrap_or("mydal.toml")
        .to_owned();
    let edit_action = format!("/storages/{storage_name}/edit");
    let delete_action = format!("/storages/{storage_name}/delete");
    let auth_href = format!("/storages/{storage_name}/auth");
    let kind_value = match summary.kind {
        StorageKind::S3 => "s3",
        StorageKind::Dropbox => "dropbox",
    };

    Ok(view! {
        app_shell(
            title: format!("Edit {storage_name}"),
            active_storage: Some(storage_name.to_string()),
            flash: flash,
            <div class="flex items-center justify-between border-b border-slate-800 pb-4">
                <div>
                    <h1 class="text-2xl font-semibold text-white">"Edit " (storage_name.as_str())</h1>
                    <p class="mt-1 text-xs font-mono text-slate-400">"Source file: " (source_file.as_str())</p>
                </div>
                <div class="flex items-center gap-2">
                    if summary.kind == StorageKind::Dropbox {
                        <a href=(auth_href) class="rounded-lg border border-sky-700/60 bg-sky-950/40 px-3 py-1.5 text-sm text-sky-200 hover:bg-sky-900/50">
                            "Dropbox OAuth"
                        </a>
                    }
                    <a href="/" class="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-300 hover:bg-slate-800">
                        "Back"
                    </a>
                </div>
            </div>

            if !is_writable {
                <div class="rounded-lg border border-amber-500/40 bg-amber-950/40 px-4 py-3 text-sm text-amber-200">
                    "Config directory is read-only; editing or deleting this storage requires a writable mount."
                </div>
            }

            <form method="post" action=(edit_action) class="max-w-2xl rounded-xl border border-slate-800 bg-slate-900/70 p-6 space-y-5">
                <input type="hidden" name="kind" value=(kind_value)>

                match &summary.details {
                    RedactedStorageDetails::S3 {
                        bucket,
                        region,
                        endpoint,
                        access_key_id,
                        ..
                    } => {
                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label for="bucket" class="block text-sm font-medium text-slate-300">"Bucket"</label>
                                <input
                                    id="bucket"
                                    name="bucket"
                                    type="text"
                                    required=(true)
                                    value=(bucket.as_str())
                                    class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white focus:border-indigo-500 focus:outline-none"
                                >
                            </div>
                            <div>
                                <label for="region" class="block text-sm font-medium text-slate-300">"Region"</label>
                                <input
                                    id="region"
                                    name="region"
                                    type="text"
                                    required=(true)
                                    value=(region.as_str())
                                    class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white focus:border-indigo-500 focus:outline-none"
                                >
                            </div>
                        </div>

                        <div>
                            <label for="endpoint" class="block text-sm font-medium text-slate-300">"Custom endpoint (optional)"</label>
                            <input
                                id="endpoint"
                                name="endpoint"
                                type="url"
                                value=(endpoint.as_deref().unwrap_or(""))
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white focus:border-indigo-500 focus:outline-none"
                            >
                        </div>

                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label for="access_key_id" class="block text-sm font-medium text-slate-300">"Access Key ID"</label>
                                <input
                                    id="access_key_id"
                                    name="access_key_id"
                                    type="text"
                                    required=(true)
                                    value=(access_key_id.as_str())
                                    class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white focus:border-indigo-500 focus:outline-none"
                                >
                            </div>
                            <div>
                                <label for="secret_access_key" class="block text-sm font-medium text-slate-300">"Secret Access Key"</label>
                                <input
                                    id="secret_access_key"
                                    name="secret_access_key"
                                    type="password"
                                    autocomplete="new-password"
                                    placeholder="Leave blank to keep existing"
                                    class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                                >
                            </div>
                        </div>
                    }
                    RedactedStorageDetails::Dropbox {
                        app_key,
                        ..
                    } => {
                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label for="app_key" class="block text-sm font-medium text-slate-300">"Dropbox App Key"</label>
                                <input
                                    id="app_key"
                                    name="app_key"
                                    type="text"
                                    required=(true)
                                    value=(app_key.as_str())
                                    class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white focus:border-indigo-500 focus:outline-none"
                                >
                            </div>
                            <div>
                                <label for="app_secret" class="block text-sm font-medium text-slate-300">"Dropbox App Secret"</label>
                                <input
                                    id="app_secret"
                                    name="app_secret"
                                    type="password"
                                    autocomplete="new-password"
                                    placeholder="Leave blank to keep existing"
                                    class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                                >
                            </div>
                        </div>

                        <div>
                            <label for="refresh_token" class="block text-sm font-medium text-slate-300">"Refresh token"</label>
                            <input
                                id="refresh_token"
                                name="refresh_token"
                                type="password"
                                autocomplete="new-password"
                                placeholder="Leave blank to keep existing"
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                            >
                        </div>
                    }
                }

                <div class="flex items-center justify-end gap-3 pt-2 border-t border-slate-800">
                    <a href="/" class="rounded-lg border border-slate-700 px-4 py-2 text-sm text-slate-300 hover:bg-slate-800">
                        "Cancel"
                    </a>
                    <button
                        type="submit"
                        class="rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-500"
                    >
                        "Save changes"
                    </button>
                </div>
            </form>

            <section class="max-w-2xl rounded-xl border border-red-900/60 bg-red-950/20 p-6 space-y-4">
                <div>
                    <h2 class="text-base font-semibold text-red-200">"Delete storage"</h2>
                    <p class="mt-1 text-sm text-red-200/80">
                        "Removes [storage." (storage_name.as_str()) "] from " (source_file.as_str()) ". Remote files in the bucket/account are not deleted."
                    </p>
                </div>
                <form method="post" action=(delete_action) class="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
                    <label class="inline-flex items-center gap-2 text-sm text-slate-300">
                        <input type="checkbox" name="confirm" value="yes" required=(true) class="rounded border-slate-600 bg-slate-950">
                        <span>"Confirm removing this storage configuration"</span>
                    </label>
                    <button
                        type="submit"
                        class="rounded-lg border border-red-500/60 bg-red-900/50 px-4 py-2 text-sm font-medium text-red-100 hover:bg-red-800/70"
                    >
                        "Delete storage"
                    </button>
                </form>
            </section>
        )
    })
}

/// Applies an update to an existing storage backend while preserving omitted
/// secret fields.
#[route(POST "/storages/{name}/edit")]
pub async fn update_storage_submit(cx: &Cx, Form(form): Form<EditStorageForm>) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let edit_url = format!("/storages/{storage_name}/edit");
    let update = match form.kind.as_str() {
        "s3" => StorageUpdate::S3 {
            bucket: form.bucket,
            region: form.region,
            endpoint: non_empty_trimmed(&form.endpoint),
            access_key_id: form.access_key_id,
            secret_access_key: non_empty_trimmed(&form.secret_access_key),
        },
        "dropbox" => StorageUpdate::Dropbox {
            app_key: form.app_key,
            app_secret: non_empty_trimmed(&form.app_secret),
            refresh_token: non_empty_trimmed(&form.refresh_token),
        },
        _ => {
            return Ok(redirect_with_error(
                &edit_url,
                "Unsupported storage kind (expected 's3' or 'dropbox').",
            ));
        }
    };

    let state = app_state(cx);
    match state.manager.update_storage(storage_name, &update) {
        Ok(_) => Ok(redirect_with_notice(
            "/",
            &format!("Updated storage '{storage_name}'."),
        )),
        Err(err) => Ok(redirect_with_error(&edit_url, &format_manager_error(&err))),
    }
}

/// Deletes `[storage.<name>]` from its source config file after explicit
/// confirmation.
#[route(POST "/storages/{name}/delete")]
pub async fn delete_storage_submit(
    cx: &Cx,
    Form(form): Form<DeleteStorageForm>,
) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let edit_url = format!("/storages/{storage_name}/edit");
    if form.confirm != "yes" {
        return Ok(redirect_with_error(
            &edit_url,
            "Tick the confirmation checkbox before deleting this storage.",
        ));
    }

    let state = app_state(cx);
    match state.manager.delete_storage(storage_name) {
        Ok(_) => Ok(redirect_with_notice(
            "/",
            &format!("Deleted storage '{storage_name}'."),
        )),
        Err(err) => Ok(redirect_with_error(&edit_url, &format_manager_error(&err))),
    }
}

fn non_empty_trimmed(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn format_manager_error(err: &ManagerError) -> String {
    match err {
        ManagerError::ReadOnlyConfigDir { path } => format!(
            "Config directory '{}' is read-only. Mount it read-write to modify storage definitions.",
            path.display()
        ),
        other => other.to_string(),
    }
}
