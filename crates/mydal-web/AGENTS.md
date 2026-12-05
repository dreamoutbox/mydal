# `mydal-web` Agent Rules & Topcoat Guide

Supplement to the repo root `AGENTS.md`. Follow both; this file covers `tokio-rs/topcoat` conventions, pitfalls, and boundaries specific to `crates/mydal-web`.

## Workspace & Removal-Safety Boundary
- Dependency direction is strictly one-way: `mydal-web -> mydal-core`. Neither `mydal-core` nor `mydal` CLI may ever depend on `mydal-web`.
- Keep `rust-version = "1.99"` (required by Topcoat) and all web-only dependencies (`topcoat`, `sha2`, `subtle`, `http-body`, `http-body-util`, `zip`, `tempfile`) inside `crates/mydal-web/Cargo.toml` — do not hoist web-only crates into root `[workspace.dependencies]`.
- Pin Topcoat explicitly (`topcoat = "=0.12.1"`, `default-features = false`) with only the needed features (`compression`, `cookie`, `discover`, `multipart`, `router`, `serve`, `session`, `view`).
- Do **not** enable Topcoat's `tailwind`, `asset`, `font`, or `icon` features or add a `build.rs` that downloads Tailwind CLI. Styling uses Tailwind CDN (`@tailwindcss/browser@4`) in `src/ui/layout.rs` so Docker builds stay fast and self-contained.
- After editing `crates/mydal-web` or root `Cargo.toml`, verify CLI independence with `cargo check --locked -p mydal`.

## Topcoat Routing, Handlers & Extractors (`0.12.1`)
- **Mandatory `cx` parameter name:** The first parameter of every `#[route]`, `#[page]`, and `#[component]` MUST be literally named `cx: &Cx` (renaming to `_cx` fails macro expansion). When unused, write:
  ```rust
  let _ = cx; // Unused; required by Topcoat's #[route] signature.
  ```
- **Exact import paths:**
  - `topcoat::router::request::Request` (not `topcoat::router::Request`)
  - `topcoat::router::response::{IntoResponse, Response}` (not `topcoat::router::Response`)
  - `topcoat::router::to_bytes` (not `topcoat::router::body::to_bytes`)
- **Typed path params:** Declare `path_param!(name: StorageName else not_found);` so invalid storage names automatically return `404`.
- **Avoid route collisions:** Storage config actions live at `/storages/{name}/{edit,delete,check,auth}`; file actions live at `/storages/{name}/{files,upload,mkdir,download,download-bulk}` and `/storages/{name}/files/delete`.
- **`Form<T>` vs `RawForm`:**
  - Use `Option<Form<T>>` when a `POST` route may receive an empty body without `Content-Type` (e.g. `POST /storages/{name}/check`).
  - **Caution:** Do not use `Form<T>` with `Vec<String>` for HTML checkboxes (`name="targets"`). A single checked box sends a scalar (`targets=a`) while multiple boxes send repeated keys (`targets=a&targets=b`), which can fail `Form<T>` deserialization with `400 Bad Request`. Use `RawForm(raw)` + `crate::url_encode::decode_form_pairs(&raw)` instead.
- **`BodyLimit`:**
  - Keep Topcoat's default 2 MiB `BodyLimit` on normal `Form<T>` routes.
  - Streaming upload routes (`POST /storages/{name}/upload`) MUST declare `with(BodyLimit::disable())` and enforce `app_state(cx).config.max_upload_bytes()` (default 10 GiB, `u64`) dynamically while streaming chunks.
- **CSRF (`OriginPolicy`):** Topcoat checks `Origin` / `Sec-Fetch-Site` on state-changing requests by default. Never call `OriginPolicy::dangerous_disable()` for browser routes, and never perform state mutations in `GET` handlers.
- **PRG pattern:** Browser form submissions (`POST`) should redirect via `303 See Other` (`ui::redirect_with_notice` / `ui::redirect_with_error`) rather than rendering HTML directly.

## Topcoat `view!` & `#[component]` Cautions
- **Boolean HTML attributes require explicit values:** Write `required=(true)`, `multiple=(true)`, `disabled=(true)`, `autofocus=(true)`, `defer=(true)`. Bare HTML attributes like `required` fail macro parsing (`expected '='`).
- **Control flow inside `view!`:**
  - Inside `match`, emit markup directly inside `{ ... }` arms — do **not** wrap arms in nested `view! { ... }`:
    ```rust
    match banner {
        FlashMessage::Notice(msg) => { <div>(msg)</div> }
        FlashMessage::Error(msg) => { <div>(msg)</div> }
    }
    ```
  - Inside `for` loops, delegate complex rows/cards to a helper `#[component]` instead of writing `{ let ...; view! { ... } }`.
- **Async `impl View` lifetimes:** `view!` moves captured bindings into an async view future. Prefer owned `String` / `Option<String>` props on `#[component]` (like `app_shell`) and borrow via `.as_str()` inside `view!` rather than creating temporary `&str` bindings before `Ok(view! { ... })` (avoids `E0505` / `E0515` / `E0716`).
- **Component vs module name collisions:** `#[component]` defines a type with the same name as the function. Never name a module file identically to a re-exported component (e.g. `app_shell` lives in `src/ui/layout.rs`, not `src/ui/app_shell.rs`).
- **Client-side JavaScript:** Do not embed non-trivial JS inline inside `view!` `<script>` tags. Place JS in a standalone file (e.g. `src/routes/files_client.js`), embed with `include_str!`, and serve via `topcoat::router::content::Js`. Always build dynamic DOM text with `textContent`, never `innerHTML`.
- **No nested HTML `<form>` elements:** Use HTML5 `form="<form-id>"` on inputs/buttons (as done for `#bulk-download-form` checkboxes and `#upload-form` confirm button) instead of nesting forms inside table rows that already contain delete forms.

## Auth, Sessions & Security
- **Do not use Topcoat's built-in `CookieTokenStore` directly:** It hardcodes `Secure=true` and the `__Host-` cookie prefix, which browsers drop over plain HTTP in local/Docker setups. Always use `auth::AppCookieTokenStore::new(config.cookie_secure)` controlled by `MYDAL_WEB_COOKIE_SECURE`.
- **Explicit auth guards on every handler:** Topcoat uses handler-level guards rather than global auth middleware. Every protected page/form must call `require_page_auth(cx).await?` (redirects to `/login?next=...`), and every raw download/API endpoint must call `require_api_auth(cx).await?` (returns `401`). Only `/healthz`, `/login`, `/logout`, and static JS assets are public.
- **Open-redirect defense:** Always sanitize `next` and `return_to` redirect targets with `auth::sanitize_next_path`.
- **Secret handling:**
  - Never render raw storage secrets (`secret_access_key`, `app_secret`, `refresh_token`) or `MYDAL_WEB_LOGIN_PASSWORD` into HTML, JSON, logs, or `Debug` output. Use `mydal_core::config::RedactedStorageSummary` for display and keep edit-form password inputs blank ("leave blank to keep existing").
  - Verify passwords only via `auth::PasswordVerifier` (constant-time SHA-256 compare) and guard `/login` with `auth::LoginRateLimiter`.
- **Cookie sealing:** Mutate cookies/sessions before returning a streaming response; touching the cookie jar after response headers are sealed panics in Topcoat.

## Streaming Uploads, Downloads & Temp ZIP Archives
- **Multipart field order:** `Multipart::next_field()` yields fields in HTML wire order. Always place metadata fields (`<input type="hidden" name="prefix">`) **before** `<input type="file">` in upload forms.
- **Backend write capabilities:** Stream uploads into `mydal_core::ops::upload_stream`, which handles both multipart backends (S3, 8 MiB parts, constant RAM up to 10 GiB+) and single-shot backends (Dropbox `OneShotWriter`, buffered up to 150 MiB). Never assume every OpenDAL backend supports multi-write `Operator::writer` loops.
- **Streaming HTTP downloads:** Convert `mydal_core::ops::ByteChunkStream` via `Body::new(StreamBody::new(stream.map_ok(Frame::data)))`, set `X-Content-Type-Options: nosniff`, and format `Content-Disposition` with `file_format::content_disposition_attachment` (blocks header injection and supports UTF-8 filenames via RFC 5987).
- **Temp ZIP streaming & cleanup:** In `src/archive/zip_archive.rs`, keep sync `ZipWriter` inside `tokio::task::spawn_blocking` fed by a bounded `mpsc::channel` (never block Tokio workers or buffer entire files in RAM), sanitize archive paths against `..` (zip-slip), and move `TempDir` into the response stream's `try_unfold` state so the temp archive is deleted automatically on EOF or client disconnect.
- **Read-only config mounts (`:ro`):** Check `manager.is_config_dir_writable()` for UI badges and translate `ManagerError::ReadOnlyConfigDir` into user-friendly flash banners rather than 500 errors.

## Testing `mydal-web`
- Test HTTP handlers in-process without binding sockets using `router.handle(Request)` and `topcoat::router::to_bytes`.
- Put unit tests in sibling `*_test.rs` files; keep RustFS end-to-end tests in `tests/web_rustfs.rs` gated by `#![cfg(feature = "rustfs-tests")]`.
- Run verification serially:
  ```sh
  cargo fmt --all -- --check
  cargo clippy --all-targets --all-features -- -D warnings
  cargo nextest run --test-threads 1 --fail-fast
  cargo test --doc
  cargo check --locked -p mydal
  ```
- For live RustFS E2E tests (override port if `9000` is in use):
  ```sh
  MYDAL_TEST_S3_ENDPOINT=http://127.0.0.1:9000 cargo nextest run --test-threads 1 --fail-fast --features rustfs-tests
  ```
