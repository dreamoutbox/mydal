use std::time::{Instant, SystemTime};

use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::content::Form;
use topcoat::router::error::{SeeOther, redirect, see_other};
use topcoat::router::{page, query_params, route};
use topcoat::session;
use topcoat::view::{View, view};

use crate::app_state::app_state;
use crate::auth::{client_key, is_authenticated, sanitize_next_path};
use crate::url_encode::encode_query_value;

#[query_params]
struct LoginQuery {
    next: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
pub struct LoginForm {
    password: String,
    #[serde(default)]
    next: String,
}

/// Renders the admin password login page.
#[page("/login")]
pub async fn login_page(cx: &Cx) -> Result<impl View> {
    let query = query_params::<LoginQuery>(cx).ok();
    let next_target = sanitize_next_path(query.and_then(|q| q.next.as_deref()));

    if is_authenticated(cx).await? {
        return Err(redirect(next_target).into());
    }

    let error_banner = match query.and_then(|q| q.error.as_deref()) {
        Some("invalid") => Some("Invalid password. Please try again."),
        Some("rate_limited") => {
            Some("Too many failed login attempts. Please wait a minute and try again.")
        }
        _ => None,
    };

    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"Sign in - mydal"</title>
                <script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4"></script>
            </head>
            <body class="min-h-screen bg-slate-950 text-slate-100 flex items-center justify-center p-4">
                <main class="w-full max-w-sm rounded-xl border border-slate-800 bg-slate-900 p-6 shadow-xl">
                    <div class="mb-6">
                        <h1 class="text-xl font-semibold tracking-tight text-white">"mydal"</h1>
                        <p class="mt-1 text-sm text-slate-400">"Enter the web password to manage your storage backends."</p>
                    </div>

                    if let Some(msg) = error_banner {
                        <div class="mb-4 rounded-lg border border-red-500/40 bg-red-950/60 px-3 py-2 text-sm text-red-200">
                            (msg)
                        </div>
                    }

                    <form method="post" action="/login" class="space-y-4">
                        <input type="hidden" name="next" value=(next_target)>
                        <div>
                            <label for="password" class="block text-sm font-medium text-slate-300">"Password"</label>
                            <input
                                id="password"
                                name="password"
                                type="password"
                                required=(true)
                                autofocus=(true)
                                autocomplete="current-password"
                                class="mt-1 block w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white placeholder-slate-500 focus:border-indigo-500 focus:outline-none focus:ring-1 focus:ring-indigo-500"
                            >
                        </div>
                        <button
                            type="submit"
                            class="w-full rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-400"
                        >
                            "Sign in"
                        </button>
                    </form>
                </main>
            </body>
        </html>
    })
}

/// Validates the submitted password, creates a Topcoat session cookie, and
/// redirects to the requested relative path.
#[route(POST "/login")]
pub async fn login_submit(cx: &Cx, Form(form): Form<LoginForm>) -> Result<SeeOther> {
    let state = app_state(cx);
    let next_target = sanitize_next_path(Some(&form.next));
    let key = client_key(cx);
    let now_instant = Instant::now();

    if !state.rate_limiter.is_allowed(&key, now_instant) {
        tracing::warn!(client = %key, "login rate limit exceeded");
        return Ok(see_other(login_error_url("rate_limited", &next_target)));
    }

    if !state.password_verifier.verify(&form.password) {
        state.rate_limiter.record_failure(&key, now_instant);
        tracing::warn!(client = %key, "failed login attempt");
        return Ok(see_other(login_error_url("invalid", &next_target)));
    }

    state.rate_limiter.record_success(&key);
    let started = session::start(cx).await?;
    state.sessions.insert(started, SystemTime::now());
    tracing::info!(client = %key, "web login succeeded");
    Ok(see_other(next_target))
}

/// Revokes the active session and clears the session cookie.
#[route(POST "/logout")]
pub async fn logout_submit(cx: &Cx) -> Result<SeeOther> {
    let state = app_state(cx);
    if let Some(hash) = session::stop(cx).await? {
        state.sessions.remove(&hash);
    }
    Ok(see_other("/login"))
}

fn login_error_url(code: &str, next: &str) -> String {
    if next == "/" {
        format!("/login?error={code}")
    } else {
        format!("/login?error={code}&next={}", encode_query_value(next))
    }
}
