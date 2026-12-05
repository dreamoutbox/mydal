use mydal_core::config::{StorageConfig, StorageName};
use mydal_core::dropbox;
use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::content::Form;
use topcoat::router::error::{SeeOther, not_found};
use topcoat::router::{page, path_param, query_params, route};
use topcoat::view::{View, view};

use crate::app_state::app_state;
use crate::auth::require_page_auth;
use crate::ui::{FlashMessage, app_shell, redirect_with_error, redirect_with_notice};

path_param!(name: StorageName else not_found);

#[query_params]
struct DropboxAuthQuery {
    notice: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
pub struct DropboxCodeForm {
    code: String,
}

/// Renders the guided Dropbox OAuth offline refresh-token page.
#[page("/storages/{name}/auth")]
pub async fn dropbox_auth_page(cx: &Cx) -> Result<impl View> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let state = app_state(cx);
    let resolved = state
        .manager
        .get_storage(storage_name)
        .map_err(|_| not_found())?;

    let StorageConfig::Dropbox(dbx) = resolved.config else {
        return Err(not_found().into());
    };

    let authorize_url = dropbox::build_authorize_url(&dbx.app_key)
        .map_err(|err| topcoat::router::error::bad_request(err.to_string()))?;

    let query = query_params::<DropboxAuthQuery>(cx).ok();
    let flash = FlashMessage::from_query(
        query.and_then(|q| q.notice.as_deref()),
        query.and_then(|q| q.error.as_deref()),
    );
    let has_token = !dbx.refresh_token.trim().is_empty();
    let is_writable = state.manager.is_config_dir_writable();
    let form_action = format!("/storages/{storage_name}/auth");

    Ok(view! {
        app_shell(
            title: format!("Dropbox OAuth - {storage_name}"),
            active_storage: Some(storage_name.to_string()),
            flash: flash,
            <div class="flex items-center justify-between border-b border-slate-800 pb-4">
                <div>
                    <h1 class="text-2xl font-semibold text-white">"Dropbox OAuth: " (storage_name.as_str())</h1>
                    <p class="mt-1 text-sm text-slate-400">
                        "Generate a long-lived offline refresh token so mydal can refresh short-lived access tokens automatically."
                    </p>
                </div>
                <a href="/" class="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-300 hover:bg-slate-800">
                    "Back"
                </a>
            </div>

            if !is_writable {
                <div class="rounded-lg border border-amber-500/40 bg-amber-950/40 px-4 py-3 text-sm text-amber-200">
                    "Config directory is read-only; saving the exchanged refresh token requires a writable mount."
                </div>
            }

            <div class="max-w-2xl rounded-xl border border-slate-800 bg-slate-900/70 p-6 space-y-6">
                <div class="text-sm text-slate-300 space-y-2">
                    <div class="flex items-center justify-between">
                        <span class="font-medium text-white">"Step 1: Open Dropbox authorization"</span>
                        if has_token {
                            <span class="rounded bg-emerald-950/70 border border-emerald-500/40 px-2 py-0.5 text-xs text-emerald-300">
                                "Refresh token configured"
                            </span>
                        } else {
                            <span class="rounded bg-amber-950/70 border border-amber-500/40 px-2 py-0.5 text-xs text-amber-300">
                                "Not authorized yet"
                            </span>
                        }
                    </div>
                    <p class="text-slate-400">
                        "Authorize access in Dropbox and copy the authorization code shown on screen."
                    </p>
                    <a
                        href=(authorize_url.as_str())
                        target="_blank"
                        rel="noopener noreferrer"
                        class="inline-flex rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-500"
                    >
                        "Open Dropbox Authorize URL"
                    </a>
                </div>

                <form method="post" action=(form_action) class="space-y-4 border-t border-slate-800 pt-5">
                    <div>
                        <label for="code" class="block text-sm font-medium text-slate-300">
                            "Step 2: Paste authorization code"
                        </label>
                        <input
                            id="code"
                            name="code"
                            type="text"
                            required=(true)
                            placeholder="Paste code from Dropbox"
                            class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm font-mono text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                        >
                    </div>
                    <div class="flex items-center justify-end gap-3">
                        <a href="/" class="rounded-lg border border-slate-700 px-4 py-2 text-sm text-slate-300 hover:bg-slate-800">
                            "Cancel"
                        </a>
                        <button
                            type="submit"
                            class="rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-500"
                        >
                            "Exchange code & save"
                        </button>
                    </div>
                </form>
            </div>
        )
    })
}

/// Exchanges the pasted Dropbox OAuth authorization code for a refresh token,
/// writes it back to the storage's TOML file, and checks connectivity.
#[route(POST "/storages/{name}/auth")]
pub async fn dropbox_auth_submit(cx: &Cx, Form(form): Form<DropboxCodeForm>) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let auth_url = format!("/storages/{storage_name}/auth");
    let state = app_state(cx);

    let resolved = match state.manager.get_storage(storage_name) {
        Ok(item) => item,
        Err(err) => return Ok(redirect_with_error("/", &err.to_string())),
    };
    let StorageConfig::Dropbox(dbx) = resolved.config else {
        return Ok(redirect_with_error(
            "/",
            &format!("Storage '{storage_name}' is not a Dropbox backend."),
        ));
    };

    let token_response =
        match dropbox::exchange_authorization_code(&dbx.app_key, &dbx.app_secret, &form.code).await
        {
            Ok(resp) => resp,
            Err(err) => return Ok(redirect_with_error(&auth_url, &err.to_string())),
        };

    if let Err(err) = state
        .manager
        .update_dropbox_refresh_token(storage_name, &token_response.refresh_token)
    {
        return Ok(redirect_with_error(&auth_url, &err.to_string()));
    }

    match state.manager.check_connectivity(storage_name).await {
        Ok(()) => Ok(redirect_with_notice(
            "/",
            &format!("Saved Dropbox refresh token and verified connectivity for '{storage_name}'."),
        )),
        Err(err) => Ok(redirect_with_error(
            &auth_url,
            &format!("Saved refresh token, but connectivity check failed: {err}"),
        )),
    }
}
