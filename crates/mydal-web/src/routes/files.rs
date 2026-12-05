use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::TryStreamExt;
use http_body::Frame;
use http_body_util::StreamBody;
use mydal_core::config::StorageName;
use mydal_core::ops::paths;
use mydal_core::ops::{self, OpsError, RemoteEntry};
use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::content::Form;
use topcoat::router::content::multipart::Multipart;
use topcoat::router::error::{SeeOther, bad_request, not_found};
use topcoat::router::header::{self, HeaderValue};
use topcoat::router::response::Response;
use topcoat::router::{Body, BodyLimit, StatusCode, page, path_param, query_params, route};
use topcoat::view::{View, component, view};

use crate::app_state::app_state;
use crate::auth::{require_api_auth, require_page_auth};
use crate::routes::file_format::{
    build_breadcrumbs, content_disposition_attachment, format_bytes, parent_prefix,
    sanitize_upload_remote_path,
};
use crate::ui::{FlashMessage, app_shell, redirect_with_error, redirect_with_notice};
use crate::url_encode::encode_query_value;

path_param!(name: StorageName else not_found);

#[query_params]
struct FilesQuery {
    path: Option<String>,
    notice: Option<String>,
    error: Option<String>,
}

#[query_params]
struct DownloadQuery {
    path: Option<String>,
}

#[derive(Deserialize)]
pub struct MkdirForm {
    #[serde(default)]
    prefix: String,
    folder_name: String,
}

#[derive(Deserialize)]
pub struct DeleteEntryForm {
    #[serde(default)]
    prefix: String,
    target: String,
}

/// Renders the directory/file browser for `{name}` with upload, folder
/// creation, download, and delete controls.
#[page("/storages/{name}/files")]
pub async fn files_page(cx: &Cx) -> Result<impl View> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let state = app_state(cx);
    let summary = state
        .manager
        .get_storage_summary(storage_name)
        .map_err(|_| not_found())?;

    let query = query_params::<FilesQuery>(cx).ok();
    let prefix = paths::normalize_list_prefix(query.and_then(|q| q.path.as_deref()).unwrap_or(""));
    let mut flash = FlashMessage::from_query(
        query.and_then(|q| q.notice.as_deref()),
        query.and_then(|q| q.error.as_deref()),
    );

    let mut entries = Vec::new();
    match state.manager.operator(storage_name) {
        Ok(op) => match ops::list_entries(&op, &prefix, false).await {
            Ok(mut listed) => {
                listed.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
                entries = listed;
            }
            Err(err) => {
                if flash.is_none() {
                    flash = Some(FlashMessage::Error(format!(
                        "Failed to list directory: {err}"
                    )));
                }
            }
        },
        Err(err) => {
            if flash.is_none() {
                flash = Some(FlashMessage::Error(err.to_string()));
            }
        }
    }

    let crumbs = build_breadcrumbs(&prefix);
    let parent = parent_prefix(&prefix);
    let max_upload_label = format_bytes(state.config.max_upload_bytes());
    let storage_str = storage_name.to_string();
    let root_href = format!("/storages/{storage_name}/files");
    let edit_href = format!("/storages/{storage_name}/edit");
    let check_action = format!("/storages/{storage_name}/check");
    let upload_action = format!("/storages/{storage_name}/upload");
    let mkdir_action = format!("/storages/{storage_name}/mkdir");
    let source_file = summary
        .source_file_name()
        .unwrap_or("mydal.toml")
        .to_owned();

    Ok(view! {
        app_shell(
            title: format!("{storage_str} files"),
            active_storage: Some(storage_str.clone()),
            flash: flash,
            <div class="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4 border-b border-slate-800 pb-4">
                <div>
                    <h1 class="text-2xl font-semibold text-white">(storage_str.as_str())</h1>
                    <p class="mt-1 text-xs font-mono text-slate-400">"Config: " (source_file.as_str())</p>
                </div>
                <div class="flex items-center gap-2">
                    <form method="post" action=(check_action)>
                        <button
                            type="submit"
                            class="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800"
                        >
                            "Check connectivity"
                        </button>
                    </form>
                    <a
                        href=(edit_href)
                        class="rounded-lg border border-slate-700 px-3 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-800"
                    >
                        "Settings"
                    </a>
                </div>
            </div>

            <nav aria-label="Breadcrumb" class="flex flex-wrap items-center gap-1.5 text-sm font-mono bg-slate-900/60 border border-slate-800 rounded-lg px-3 py-2">
                <a href=(root_href.as_str()) class="text-indigo-300 hover:text-indigo-200">
                    "/"
                </a>
                for (label, crumb_prefix) in &crumbs {
                    breadcrumb_item(
                        storage_name: storage_str.as_str(),
                        label: label.as_str(),
                        crumb_prefix: crumb_prefix.as_str(),
                    )
                }
            </nav>

            <div class="grid grid-cols-1 lg:grid-cols-3 gap-4">
                <form
                    method="post"
                    action=(upload_action)
                    enctype="multipart/form-data"
                    class="lg:col-span-2 rounded-xl border border-slate-800 bg-slate-900/70 p-4 flex flex-col sm:flex-row sm:items-end gap-3"
                >
                    <input type="hidden" name="prefix" value=(prefix.as_str())>
                    <div class="flex-1 min-w-0">
                        <label for="upload-files" class="block text-xs font-medium text-slate-300">
                            "Upload files (max " (max_upload_label.as_str()) ")"
                        </label>
                        <input
                            id="upload-files"
                            name="files"
                            type="file"
                            multiple=(true)
                            required=(true)
                            class="mt-1.5 block w-full text-xs text-slate-300 file:mr-3 file:rounded-lg file:border-0 file:bg-slate-800 file:px-3 file:py-1.5 file:text-xs file:font-medium file:text-slate-200 hover:file:bg-slate-700"
                        >
                    </div>
                    <button
                        type="submit"
                        class="shrink-0 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-medium text-white hover:bg-indigo-500"
                    >
                        "Upload"
                    </button>
                </form>

                <form
                    method="post"
                    action=(mkdir_action)
                    class="rounded-xl border border-slate-800 bg-slate-900/70 p-4 flex items-end gap-2"
                >
                    <input type="hidden" name="prefix" value=(prefix.as_str())>
                    <div class="flex-1 min-w-0">
                        <label for="folder_name" class="block text-xs font-medium text-slate-300">
                            "New folder"
                        </label>
                        <input
                            id="folder_name"
                            name="folder_name"
                            type="text"
                            required=(true)
                            placeholder="folder-name"
                            class="mt-1.5 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                        >
                    </div>
                    <button
                        type="submit"
                        class="shrink-0 rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-700"
                    >
                        "Create"
                    </button>
                </form>
            </div>

            <div class="overflow-x-auto rounded-xl border border-slate-800 bg-slate-900/60">
                <table class="min-w-full divide-y divide-slate-800 text-sm">
                    <thead class="bg-slate-900/90 text-xs uppercase tracking-wider text-slate-400">
                        <tr>
                            <th class="px-4 py-3 text-left font-medium">"Name"</th>
                            <th class="px-4 py-3 text-right font-medium">"Size"</th>
                            <th class="px-4 py-3 text-left font-medium hidden sm:table-cell">"Last modified"</th>
                            <th class="px-4 py-3 text-right font-medium">"Actions"</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-slate-800/80">
                        if let Some(parent_dir) = parent {
                            parent_row(
                                storage_name: storage_str.as_str(),
                                parent_dir: parent_dir.as_str(),
                            )
                        }
                        if entries.is_empty() {
                            <tr>
                                <td colspan="4" class="px-4 py-8 text-center text-sm text-slate-500">
                                    "This directory is empty."
                                </td>
                            </tr>
                        } else {
                            for entry in &entries {
                                entry_row(
                                    storage_name: storage_str.as_str(),
                                    current_prefix: prefix.as_str(),
                                    entry: entry,
                                )
                            }
                        }
                    </tbody>
                </table>
            </div>
        )
    })
}

#[component]
async fn breadcrumb_item(
    cx: &Cx,
    storage_name: &str,
    label: &str,
    crumb_prefix: &str,
) -> Result<impl View> {
    let href = files_url(storage_name, crumb_prefix);
    Ok(view! {
        <span class="text-slate-600">"/"</span>
        <a href=(href) class="text-indigo-300 hover:text-indigo-200">(label)</a>
    })
}

#[component]
async fn parent_row(cx: &Cx, storage_name: &str, parent_dir: &str) -> Result<impl View> {
    let href = files_url(storage_name, parent_dir);
    Ok(view! {
        <tr class="hover:bg-slate-800/40">
            <td class="px-4 py-2.5 font-mono" colspan="4">
                <a href=(href) class="text-indigo-300 hover:text-indigo-200">"../"</a>
            </td>
        </tr>
    })
}

#[component]
async fn entry_row(
    cx: &Cx,
    storage_name: &str,
    current_prefix: &str,
    entry: &RemoteEntry,
) -> Result<impl View> {
    let delete_action = format!("/storages/{storage_name}/files/delete");
    let dir_href = files_url(storage_name, &entry.path);
    let dir_label = format!("{}/", entry.name);
    let dl_href = format!(
        "/storages/{storage_name}/download?path={}",
        encode_query_value(&entry.path)
    );
    let size_display = entry
        .size
        .map(format_bytes)
        .unwrap_or_else(|| "-".to_owned());
    let modified_display = entry.last_modified.as_deref().unwrap_or("-");

    Ok(view! {
        <tr class="hover:bg-slate-800/40">
            <td class="px-4 py-2.5 font-mono text-slate-200">
                if entry.is_dir {
                    <a href=(dir_href) class="text-indigo-300 hover:text-indigo-200 font-medium">
                        (dir_label)
                    </a>
                } else {
                    <span>(entry.name.as_str())</span>
                }
            </td>
            <td class="px-4 py-2.5 text-right font-mono text-xs text-slate-400">
                (size_display)
            </td>
            <td class="px-4 py-2.5 font-mono text-xs text-slate-400 hidden sm:table-cell">
                (modified_display)
            </td>
            <td class="px-4 py-2.5 text-right">
                <div class="inline-flex items-center gap-2">
                    if !entry.is_dir {
                        <a
                            href=(dl_href)
                            class="rounded border border-slate-700 bg-slate-800 px-2.5 py-1 text-xs font-medium text-slate-200 hover:bg-slate-700"
                        >
                            "Download"
                        </a>
                    }
                    <form method="post" action=(delete_action)>
                        <input type="hidden" name="prefix" value=(current_prefix)>
                        <input type="hidden" name="target" value=(entry.path.as_str())>
                        <button
                            type="submit"
                            class="rounded border border-red-800/70 bg-red-950/40 px-2.5 py-1 text-xs font-medium text-red-200 hover:bg-red-900/60"
                        >
                            "Delete"
                        </button>
                    </form>
                </div>
            </td>
        </tr>
    })
}

/// Streams uploaded multipart files directly into the configured storage
/// backend while enforcing `MYDAL_WEB_MAX_UPLOAD_MB` (default 10 GiB) with
/// constant memory usage.
#[route(POST "/storages/{name}/upload", with(BodyLimit::disable()))]
pub async fn upload_files(cx: &Cx, mut multipart: Multipart) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let state = app_state(cx);
    let op = match state.manager.operator(storage_name) {
        Ok(op) => op,
        Err(err) => {
            return Ok(redirect_with_error(
                &files_url(storage_name.as_str(), ""),
                &err.to_string(),
            ));
        }
    };

    let max_bytes = state.config.max_upload_bytes();
    let total_seen = Arc::new(AtomicU64::new(0));
    let mut prefix = String::new();
    let mut uploaded_count: usize = 0;
    let mut uploaded_bytes: u64 = 0;

    loop {
        let next = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(err) => {
                return Ok(redirect_with_error(
                    &files_url(storage_name.as_str(), &prefix),
                    &format!("Multipart upload failed: {err}"),
                ));
            }
        };

        let field_name = next.name().map(str::to_owned).unwrap_or_default();
        if field_name == "prefix" {
            if let Ok(raw_prefix) = next.text().await {
                prefix = paths::normalize_list_prefix(&raw_prefix);
            }
            continue;
        }

        let Some(raw_filename) = next.file_name().map(str::to_owned) else {
            continue;
        };
        if raw_filename.trim().is_empty() {
            continue;
        }

        let Some(remote_path) = sanitize_upload_remote_path(&prefix, &raw_filename) else {
            return Ok(redirect_with_error(
                &files_url(storage_name.as_str(), &prefix),
                &format!("Rejected unsafe file name '{raw_filename}'."),
            ));
        };

        let counter = Arc::clone(&total_seen);
        let limited_stream = next
            .map_err(|err| format!("multipart read error: {err}"))
            .and_then(move |chunk| {
                let counter = Arc::clone(&counter);
                async move {
                    let prev = counter.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                    if prev.saturating_add(chunk.len() as u64) > max_bytes {
                        return Err(format!(
                            "upload exceeds maximum allowed size of {}",
                            format_bytes(max_bytes)
                        ));
                    }
                    Ok(chunk)
                }
            });

        match ops::upload_stream(&op, &remote_path, limited_stream).await {
            Ok(bytes) => {
                uploaded_count += 1;
                uploaded_bytes += bytes;
            }
            Err(err) => {
                return Ok(redirect_with_error(
                    &files_url(storage_name.as_str(), &prefix),
                    &format!("Upload failed for '{raw_filename}': {err}"),
                ));
            }
        }
    }

    let back = files_url(storage_name.as_str(), &prefix);
    if uploaded_count == 0 {
        return Ok(redirect_with_error(&back, "No files selected to upload."));
    }

    Ok(redirect_with_notice(
        &back,
        &format!(
            "Uploaded {uploaded_count} file(s) ({}) to '/{prefix}'.",
            format_bytes(uploaded_bytes)
        ),
    ))
}

/// Creates a new remote folder inside the current directory prefix.
#[route(POST "/storages/{name}/mkdir")]
pub async fn create_folder(cx: &Cx, Form(form): Form<MkdirForm>) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let prefix = paths::normalize_list_prefix(&form.prefix);
    let back = files_url(storage_name.as_str(), &prefix);

    let folder_trimmed = form.folder_name.trim().trim_matches('/');
    if folder_trimmed.is_empty() {
        return Ok(redirect_with_error(&back, "Folder name must not be empty."));
    }

    let remote_dir = if prefix.is_empty() {
        format!("{folder_trimmed}/")
    } else {
        format!("{prefix}{folder_trimmed}/")
    };

    let state = app_state(cx);
    let op = match state.manager.operator(storage_name) {
        Ok(op) => op,
        Err(err) => return Ok(redirect_with_error(&back, &err.to_string())),
    };

    match ops::create_directory(&op, &remote_dir).await {
        Ok(()) => Ok(redirect_with_notice(
            &back,
            &format!("Created folder '{folder_trimmed}/'."),
        )),
        Err(err) => Ok(redirect_with_error(&back, &err.to_string())),
    }
}

/// Streams a remote file directly to the browser without writing to local disk.
#[route(GET "/storages/{name}/download")]
pub async fn download_file(cx: &Cx) -> Result<Response> {
    require_api_auth(cx).await?;

    let storage_name = name(cx)?;
    let query = query_params::<DownloadQuery>(cx).map_err(|_| bad_request("invalid query"))?;
    let remote_path = query
        .path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad_request("missing required 'path' query parameter"))?;

    let state = app_state(cx);
    let op = state
        .manager
        .operator(storage_name)
        .map_err(|_| not_found())?;

    let dl = match ops::open_download_stream(&op, remote_path).await {
        Ok(stream) => stream,
        Err(OpsError::RemoteNotFound { .. }) => return Err(not_found().into()),
        Err(OpsError::InvalidRemotePath { reason, .. }) => {
            return Err(bad_request(reason).into());
        }
        Err(err) => return Err(topcoat::Error::from(err)),
    };

    let content_type = dl
        .entry
        .content_type
        .as_deref()
        .unwrap_or("application/octet-stream");
    let disposition = content_disposition_attachment(&dl.entry.name);

    let frame_stream = dl.stream.map_ok(Frame::data);
    let body = Body::new(StreamBody::new(frame_stream));

    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_str(content_type)
                .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
        )
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");

    if let Some(size) = dl.entry.size {
        builder = builder.header(header::CONTENT_LENGTH, size.to_string());
    }

    builder.body(body).map_err(topcoat::Error::from)
}

/// Deletes a remote file or recursively deletes a remote directory (refusing
/// storage root `/`).
#[route(POST "/storages/{name}/files/delete")]
pub async fn delete_remote_entry(cx: &Cx, Form(form): Form<DeleteEntryForm>) -> Result<SeeOther> {
    require_page_auth(cx).await?;

    let storage_name = name(cx)?;
    let prefix = paths::normalize_list_prefix(&form.prefix);
    let back = files_url(storage_name.as_str(), &prefix);

    let state = app_state(cx);
    let op = match state.manager.operator(storage_name) {
        Ok(op) => op,
        Err(err) => return Ok(redirect_with_error(&back, &err.to_string())),
    };

    match ops::delete_path(&op, &form.target, false).await {
        Ok(true) => Ok(redirect_with_notice(
            &back,
            &format!("Deleted '{}'.", form.target.trim_start_matches('/')),
        )),
        Ok(false) => Ok(redirect_with_notice(
            &back,
            &format!(
                "'{}' was already absent.",
                form.target.trim_start_matches('/')
            ),
        )),
        Err(err) => Ok(redirect_with_error(&back, &err.to_string())),
    }
}

fn files_url(storage_name: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        format!("/storages/{storage_name}/files")
    } else {
        format!(
            "/storages/{storage_name}/files?path={}",
            encode_query_value(prefix)
        )
    }
}
