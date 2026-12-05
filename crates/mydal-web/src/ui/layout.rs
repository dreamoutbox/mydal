use mydal_core::config::{RedactedStorageSummary, StorageKind};
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::view::{Child, View, class, component, view};

use crate::app_state::app_state;
use crate::ui::FlashMessage;

/// Shared authenticated page layout with Tailwind CDN styling, persistent
/// multi-storage navigation sidebar, config directory status, and flash banner.
#[component]
pub async fn app_shell(
    cx: &Cx,
    title: String,
    #[default] active_storage: Option<String>,
    #[default] flash: Option<FlashMessage>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let state = app_state(cx);
    let storages = state.manager.list_storages().unwrap_or_default();
    let config_dir_display = state.manager.config_dir().display().to_string();
    let is_writable = state.manager.is_config_dir_writable();
    let page_title = format!("{title} - mydal");

    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>(page_title)</title>
                <script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4"></script>
            </head>
            <body class="min-h-screen bg-slate-950 text-slate-100 antialiased">
                <div class="min-h-screen flex flex-col md:flex-row">
                    <aside class="w-full md:w-64 shrink-0 border-b md:border-b-0 md:border-r border-slate-800 bg-slate-900/80 flex flex-col justify-between">
                        <div class="p-4 space-y-5">
                            <div class="flex items-center justify-between">
                                <a href="/" class="text-lg font-semibold tracking-tight text-white hover:text-indigo-300">
                                    "mydal"
                                </a>
                                <span class="rounded bg-slate-800 px-2 py-0.5 text-xs font-mono text-slate-300">
                                    "web"
                                </span>
                            </div>

                            <nav class="space-y-1">
                                <a
                                    href="/"
                                    class=(class!(
                                        "flex items-center justify-between rounded-lg px-3 py-2 text-sm font-medium transition-colors",
                                        "bg-indigo-600/20 text-indigo-200 border border-indigo-500/30" if active_storage.is_none(),
                                        "text-slate-300 hover:bg-slate-800/80 hover:text-white" if active_storage.is_some(),
                                    ))
                                >
                                    <span>"Storages overview"</span>
                                    <span class="text-xs text-slate-400">(storages.len())</span>
                                </a>
                                <a
                                    href="/storages/new"
                                    class="flex items-center rounded-lg px-3 py-2 text-sm font-medium text-indigo-300 hover:bg-slate-800/80 hover:text-indigo-200 transition-colors"
                                >
                                    "+ Add storage"
                                </a>
                            </nav>

                            <div>
                                <div class="px-3 mb-2 text-xs font-semibold uppercase tracking-wider text-slate-500">
                                    "Backends"
                                </div>
                                if storages.is_empty() {
                                    <p class="px-3 text-xs text-slate-500">"No storages configured"</p>
                                } else {
                                    <ul class="space-y-1">
                                        for item in &storages {
                                            sidebar_storage_item(
                                                storage: item,
                                                is_active: active_storage.as_deref() == Some(item.name.as_str()),
                                            )
                                        }
                                    </ul>
                                }
                            </div>
                        </div>

                        <div class="border-t border-slate-800 p-4 space-y-3">
                            <div class="text-xs text-slate-400 space-y-1">
                                <div class="flex items-center justify-between">
                                    <span class="uppercase tracking-wider text-[10px] text-slate-500">"Config dir"</span>
                                    if !is_writable {
                                        <span class="rounded bg-amber-950/80 border border-amber-500/40 px-1.5 py-0.5 text-[10px] text-amber-300">
                                            "read-only"
                                        </span>
                                    }
                                </div>
                                <div class="truncate font-mono text-slate-300" title=(config_dir_display.as_str())>
                                    (config_dir_display.as_str())
                                </div>
                            </div>

                            <div class="flex items-center gap-2">
                                <form method="post" action="/storages/reload" class="flex-1">
                                    <button
                                        type="submit"
                                        class="w-full rounded-lg border border-slate-700 bg-slate-800/70 px-2.5 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-700 transition-colors"
                                    >
                                        "Reload"
                                    </button>
                                </form>
                                <form method="post" action="/logout" class="flex-1">
                                    <button
                                        type="submit"
                                        class="w-full rounded-lg border border-slate-700 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-800 hover:text-white transition-colors"
                                    >
                                        "Sign out"
                                    </button>
                                </form>
                            </div>
                        </div>
                    </aside>

                    <main class="flex-1 min-w-0 p-6 lg:p-8">
                        <div class="mx-auto max-w-6xl space-y-6">
                            if let Some(banner) = flash {
                                match banner {
                                    FlashMessage::Notice(msg) => {
                                        <div class="rounded-lg border border-emerald-500/40 bg-emerald-950/50 px-4 py-3 text-sm text-emerald-200">
                                            (msg)
                                        </div>
                                    }
                                    FlashMessage::Error(msg) => {
                                        <div class="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-3 text-sm text-red-200">
                                            (msg)
                                        </div>
                                    }
                                }
                            }
                            (child)
                        </div>
                    </main>
                </div>
            </body>
        </html>
    })
}

#[component]
async fn sidebar_storage_item(
    cx: &Cx,
    storage: &RedactedStorageSummary,
    is_active: bool,
) -> Result<impl View> {
    let item_name = storage.name.as_str();
    let files_href = format!("/storages/{item_name}/files");
    let kind_label = match storage.kind {
        StorageKind::S3 => "S3",
        StorageKind::Dropbox => "Dropbox",
    };

    Ok(view! {
        <li>
            <a
                href=(files_href)
                class=(class!(
                    "flex items-center justify-between rounded-lg px-3 py-2 text-sm transition-colors",
                    "bg-indigo-600/20 text-indigo-200 border border-indigo-500/30" if is_active,
                    "text-slate-300 hover:bg-slate-800/80 hover:text-white" if !is_active,
                ))
            >
                <span class="truncate font-medium">(item_name)</span>
                <span class="ml-2 shrink-0 rounded bg-slate-800 px-1.5 py-0.5 text-[11px] text-slate-400">
                    (kind_label)
                </span>
            </a>
        </li>
    })
}
