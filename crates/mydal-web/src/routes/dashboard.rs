use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::page;
use topcoat::view::{View, view};

use crate::auth::require_page_auth;

/// Protected root dashboard page (expanded with full storage management in
/// Phase 6).
#[page("/")]
pub async fn home_page(cx: &Cx) -> Result<impl View> {
    require_page_auth(cx).await?;

    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"Storages - mydal"</title>
                <script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4"></script>
            </head>
            <body class="min-h-screen bg-slate-950 text-slate-100 p-6">
                <header class="flex items-center justify-between border-b border-slate-800 pb-4">
                    <h1 class="text-xl font-semibold">"mydal Storages"</h1>
                    <form method="post" action="/logout">
                        <button type="submit" class="rounded-lg border border-slate-700 px-3 py-1.5 text-sm hover:bg-slate-800">
                            "Sign out"
                        </button>
                    </form>
                </header>
            </body>
        </html>
    })
}
