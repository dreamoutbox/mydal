use mydal_core::config::{
    RedactedStorageDetails, RedactedStorageSummary, StorageKind, StorageName,
};
use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::content::Form;
use topcoat::router::error::SeeOther;
use topcoat::router::{page, path_param, query_params, route};
use topcoat::view::{View, component, view};

use crate::app_state::app_state;
use crate::auth::{require_page_auth, sanitize_next_path};
use crate::ui::{FlashMessage, app_shell, redirect_with_error, redirect_with_notice};

path_param!(name: StorageName else not_found);

#[query_params]
struct DashboardQuery {
    notice: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
pub struct CheckStorageForm {
    #[serde(default)]
    return_to: String,
}

/// Renders the multi-storage overview dashboard at `/`.
#[page("/")]
pub async fn home_page(cx: &Cx) -> Result<impl View> {
    require_page_auth(cx).await?;

    let state = app_state(cx);
    let query = query_params::<DashboardQuery>(cx).ok();
    let flash = FlashMessage::from_query(
        query.and_then(|q| q.notice.as_deref()),
        query.and_then(|q| q.error.as_deref()),
    );

    let storages = state.manager.list_storages().unwrap_or_default();
    let is_writable = state.manager.is_config_dir_writable();
    let config_dir_display = state.manager.config_dir().display().to_string();

    Ok(view! {
        app_shell(
            title: "Storages".to_owned(),
            flash: flash,
            <div class="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4 border-b border-slate-800 pb-5">
                <div>
                    <h1 class="text-2xl font-semibold tracking-tight text-white">"Storage Backends"</h1>
                    <p class="mt-1 text-sm text-slate-400">
                        "Managed from "
                        <code class="rounded bg-slate-900 px-1.5 py-0.5 text-xs text-slate-300">(config_dir_display)</code>
                    </p>
                </div>
                <div class="flex items-center gap-2">
                    <form method="post" action="/storages/reload">
                        <button
                            type="submit"
                            class="rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm font-medium text-slate-200 hover:bg-slate-800 transition-colors"
                        >
                            "Reload config"
                        </button>
                    </form>
                    <a
                        href="/storages/new"
                        class="rounded-lg bg-indigo-600 px-3.5 py-2 text-sm font-medium text-white hover:bg-indigo-500 transition-colors"
                    >
                        "Add storage"
                    </a>
                </div>
            </div>

            if !is_writable {
                <div class="rounded-lg border border-amber-500/40 bg-amber-950/40 px-4 py-3 text-sm text-amber-200">
                    "The mounted config directory is read-only. You can browse and transfer files on configured storages, while adding, editing, or deleting storage definitions requires a writable mount."
                </div>
            }

            if storages.is_empty() {
                <div class="rounded-xl border border-dashed border-slate-800 bg-slate-900/40 p-10 text-center space-y-3">
                    <h2 class="text-base font-medium text-white">"No storages configured yet"</h2>
                    <p class="text-sm text-slate-400 max-w-md mx-auto">
                        "Mount a directory containing mydal.toml or mydal.<label>.toml files, or add a new S3 or Dropbox storage backend directly."
                    </p>
                    <div class="pt-2">
                        <a
                            href="/storages/new"
                            class="inline-flex rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-500 transition-colors"
                        >
                            "Add your first storage"
                        </a>
                    </div>
                </div>
            } else {
                <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
                    for storage in &storages {
                        storage_card(storage: storage)
                    }
                </div>
            }
        )
    })
}

#[component]
async fn storage_card(cx: &Cx, storage: &RedactedStorageSummary) -> Result<impl View> {
    let storage_name = storage.name.as_str();
    let source_file = storage.source_file_name().unwrap_or("mydal.toml");
    let kind_label = match storage.kind {
        StorageKind::S3 => "S3",
        StorageKind::Dropbox => "Dropbox",
    };
    let files_href = format!("/storages/{storage_name}/files");
    let edit_href = format!("/storages/{storage_name}/edit");
    let check_action = format!("/storages/{storage_name}/check");
    let auth_href = format!("/storages/{storage_name}/auth");

    Ok(view! {
        <section class="rounded-xl border border-slate-800 bg-slate-900/70 p-5 flex flex-col justify-between gap-4">
            <div class="space-y-3">
                <div class="flex items-start justify-between gap-3">
                    <div>
                        <h2 class="text-lg font-semibold text-white">(storage_name)</h2>
                        <p class="text-xs font-mono text-slate-400">(source_file)</p>
                    </div>
                    <span class="rounded-md border border-slate-700 bg-slate-800 px-2 py-0.5 text-xs font-medium text-slate-200">
                        (kind_label)
                    </span>
                </div>

                match &storage.details {
                    RedactedStorageDetails::S3 {
                        bucket,
                        region,
                        endpoint,
                        access_key_id,
                        ..
                    } => {
                        <dl class="grid grid-cols-2 gap-x-4 gap-y-2 text-xs">
                            <div>
                                <dt class="text-slate-500">"Bucket"</dt>
                                <dd class="font-mono text-slate-200 truncate">(bucket.as_str())</dd>
                            </div>
                            <div>
                                <dt class="text-slate-500">"Region"</dt>
                                <dd class="font-mono text-slate-200 truncate">(region.as_str())</dd>
                            </div>
                            <div>
                                <dt class="text-slate-500">"Endpoint"</dt>
                                <dd class="font-mono text-slate-200 truncate">
                                    (endpoint.as_deref().unwrap_or("AWS default"))
                                </dd>
                            </div>
                            <div>
                                <dt class="text-slate-500">"Access Key"</dt>
                                <dd class="font-mono text-slate-200 truncate">(access_key_id.as_str())</dd>
                            </div>
                        </dl>
                    }
                    RedactedStorageDetails::Dropbox {
                        app_key,
                        has_refresh_token,
                        ..
                    } => {
                        <dl class="grid grid-cols-2 gap-x-4 gap-y-2 text-xs">
                            <div>
                                <dt class="text-slate-500">"App Key"</dt>
                                <dd class="font-mono text-slate-200 truncate">(app_key.as_str())</dd>
                            </div>
                            <div>
                                <dt class="text-slate-500">"OAuth Status"</dt>
                                <dd>
                                    if *has_refresh_token {
                                        <span class="text-emerald-300">"Authorized"</span>
                                    } else {
                                        <span class="text-amber-300">"Needs authorization"</span>
                                    }
                                </dd>
                            </div>
                        </dl>
                    }
                }
            </div>

            <div class="flex flex-wrap items-center gap-2 border-t border-slate-800 pt-3">
                <a
                    href=(files_href)
                    class="rounded-lg bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-indigo-500 transition-colors"
                >
                    "Browse files"
                </a>
                <form method="post" action=(check_action)>
                    <button
                        type="submit"
                        class="rounded-lg border border-slate-700 bg-slate-800/80 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-700 transition-colors"
                    >
                        "Check"
                    </button>
                </form>
                <a
                    href=(edit_href)
                    class="rounded-lg border border-slate-700 px-3 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-800 transition-colors"
                >
                    "Edit"
                </a>
                if storage.kind == StorageKind::Dropbox {
                    <a
                        href=(auth_href)
                        class="rounded-lg border border-sky-700/60 bg-sky-950/40 px-3 py-1.5 text-xs font-medium text-sky-200 hover:bg-sky-900/50 transition-colors"
                    >
                        "Dropbox OAuth"
                    </a>
                }
            </div>
        </section>
    })
}

/// Re-scans the configured directory to pick up external edits to `mydal*.toml`.
#[route(POST "/storages/reload")]
pub async fn reload_storages(cx: &Cx) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let state = app_state(cx);
    match state.manager.reload() {
        Ok(count) => Ok(redirect_with_notice(
            "/",
            &format!("Reloaded configuration ({count} storage(s) loaded)."),
        )),
        Err(err) => Ok(redirect_with_error(
            "/",
            &format!("Failed to reload configuration: {err}"),
        )),
    }
}

/// Runs a live connectivity check for `{name}` and redirects back to the
/// originating page (`return_to`, defaulting to `/`) with the outcome.
#[route(POST "/storages/{name}/check")]
pub async fn check_storage(cx: &Cx, form: Option<Form<CheckStorageForm>>) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let return_to = sanitize_next_path(form.as_ref().map(|f| f.return_to.as_str()));
    let storage_name = name(cx)?;
    let state = app_state(cx);
    match state.manager.check_connectivity(storage_name).await {
        Ok(()) => Ok(redirect_with_notice(
            &return_to,
            &format!("Connectivity check succeeded for '{storage_name}'."),
        )),
        Err(err) => Ok(redirect_with_error(
            &return_to,
            &format!("Connectivity check failed for '{storage_name}': {err}"),
        )),
    }
}
