# Implementation Plan: `mydal-web` Interface & Dockerization

## Architecture Overview

```
crates/
├── mydal-core/   # Shared library: config, discovery, writer, manager, operator, streaming ops
├── mydal/        # Existing CLI binary (depends ONLY on mydal-core; unaffected if mydal-web is removed)
└── mydal-web/    # New Topcoat SSR web UI binary (depends on mydal-core + topcoat)
```

**Removal-safety guarantee:**
- Dependency graph is strictly `mydal -> mydal-core` and `mydal-web -> mydal-core`. Neither `mydal-core` nor `mydal` ever references `mydal-web`.
- Web-only dependencies (`topcoat`, session/crypto helpers) and `rust-version = "1.99"` (required by Topcoat) live exclusively in `crates/mydal-web/Cargo.toml` rather than root `[workspace.dependencies]` / `[workspace.package]`.
- Removing `crates/mydal-web` and deleting `"crates/mydal-web"` from `[workspace].members` in `Cargo.toml` leaves `mydal-core` and `mydal` compiling, testing, and releasing cleanly with zero orphaned dependencies.

---

### Phase 1: Core Config Management & Shared Helpers (`mydal-core` + `mydal` CLI) [STATUS: DONE]
- Goal: Move reusable config validation, redaction, deletion, and connectivity-check logic into `mydal-core` so `mydal`, `mydal-web`, and future crates share one source of truth.
- Tasks:
  - [x] Move `validate_config_file_name`, `suggested_file_names`, and `is_secret_config_file` from `crates/mydal/src/init/init_answers.rs` into `crates/mydal-core/src/config/discovery.rs` and update `crates/mydal` to call them.
  - [x] Add `StorageRegistry::load_from_dir(dir)` for isolated single-directory loading (used by mounted container config dirs without merging host global config).
  - [x] Add `writer::remove_storage_from_toml` and `writer::delete_storage_entry` to remove `[storage.<name>]` from a TOML file while preserving comments, sibling storages, and `0600` permissions.
  - [x] Add `StorageConfig::validate()` to check required non-empty fields before persisting configs (reused by CLI and web forms).
  - [x] Add `RedactedStorageSummary` (`crates/mydal-core/src/config/redacted_storage_summary.rs`) exposing storage name, kind, source path, and non-secret fields (bucket/region/endpoint or Dropbox app key + whether refresh token is set) so callers never accidentally serialize secrets into HTML or logs.
  - [x] Extract non-printing `verify_storage_connectivity(name, config)` into `mydal-core` (building operator + running `ops::check_connectivity`) and make `crates/mydal/src/connectivity.rs` a thin CLI wrapper that prints the confirmation line.
  - [x] Add unit tests in `*_test.rs` files for single-dir loading, TOML deletion, config validation, and secret redaction.
- Done when: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run --test-threads 1 --fail-fast`, and `cargo test --doc` pass, and existing `mydal` CLI behavior is unchanged.

---

### Phase 2: Core Rich Listing & Streaming I/O (`mydal-core`) [STATUS: DONE]
- Goal: Add structured directory metadata and disk-free streaming upload/download primitives to `mydal-core::ops` for web and future non-CLI consumers.
- Tasks:
  - [x] Add `RemoteEntry` (`crates/mydal-core/src/ops/remote_entry.rs`) containing `path`, `name`, `is_dir`, `size: Option<u64>`, `last_modified`, and `content_type: Option<String>`.
  - [x] Add `ops::list_entries(op, remote, recursive) -> Result<Vec<RemoteEntry>, OpsError>` (preserving the existing `opendal-service-dropbox` level-by-level traversal workaround) and delegate `ops::list_files` to it so listing logic lives in one place.
  - [x] Add `ops::stat_entry(op, remote) -> Result<RemoteEntry, OpsError>` and `ops::create_directory(op, remote) -> Result<(), OpsError>`.
  - [x] Add `DownloadStream` (`crates/mydal-core/src/ops/download_stream.rs`) and `ops::open_download_stream(op, remote) -> Result<DownloadStream, OpsError>` returning entry metadata plus an async byte stream without writing to local disk.
  - [x] Add `ops::upload_stream(op, remote, stream) -> Result<u64, OpsError>` streaming chunks directly into `op.writer(&remote_path)` (verifying OpenDAL's S3 multipart chunk buffering supports uploads up to 10 GiB without exceeding S3's 10,000-part limit or buffering the full file in RAM) with abort-on-error and `close()`, returning bytes written.
  - [x] Add unit tests in `crates/mydal-core/src/ops/file_ops_test.rs` and `paths_test.rs`, plus RustFS integration coverage in `crates/mydal/tests/s3_rustfs.rs` (under `rustfs-tests`) for `list_entries`, `stat_entry`, `create_directory`, `upload_stream`, and `open_download_stream`.
- Done when: All existing disk-based CLI ops keep their exact signatures and behavior, and `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo nextest run --test-threads 1 --fail-fast` (and RustFS integration tests) pass.

---

### Phase 3: Core `StorageManager` Multi-Storage Service (`mydal-core`) [STATUS: DONE]
- Goal: Provide a reusable, thread-safe `StorageManager` in `mydal-core` for long-lived multi-storage applications (`mydal-web` and future extension crates).
- Tasks:
  - [x] Create `crates/mydal-core/src/manager/` (`mod.rs`, `storage_manager.rs`, `storage_manager_options.rs`, `error.rs`, `storage_manager_test.rs`).
  - [x] Implement `StorageManager` managing a `config_dir` (and optional `include_global: bool`, defaulting to `false`) with an internal `RwLock<StorageRegistry>` snapshot.
  - [x] Support explicit `reload()` (to pick up external changes in a mounted config dir), `list_storages() -> Vec<RedactedStorageSummary>`, `get_storage(&StorageName)`, `config_files()`, `operator(&StorageName)`, and `check_connectivity(&StorageName)`.
  - [x] Support config mutations with automatic reload and strict path validation (target filename must pass `discovery::validate_config_file_name` and live directly under `config_dir`):
    - `upsert_storage(file_name, name, config)` (rejecting duplicate storage names across different files in `config_dir`)
    - `update_storage(name, updated_config)` (preserving existing secrets when callers indicate unchanged credentials)
    - `delete_storage(name)`
    - `update_dropbox_refresh_token(name, refresh_token)`
  - [x] Detect and report read-only config directories via a dedicated `ManagerError::ReadOnlyConfigDir` variant so callers can render clear UX when `/config` is mounted `:ro`.
  - [x] Add unit tests in `storage_manager_test.rs` covering multi-file load/reload, upsert/edit/delete, duplicate-name rejection, path-traversal filename rejection, and read-only directory handling.
- Done when: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, and `cargo nextest run --test-threads 1 --fail-fast` pass with full coverage of `StorageManager`.

---

### Phase 4: `mydal-web` Crate Scaffold, Runtime Config & Health Endpoint [STATUS: DONE]
- Goal: Add `crates/mydal-web` using `tokio-rs/topcoat`, enforce required startup configuration, and expose an unauthenticated `/healthz` endpoint while keeping `mydal` CLI decoupled.
- Tasks:
  - [x] Create `crates/mydal-web/Cargo.toml` (with `rust-version = "1.99"`, `mydal-core.workspace = true`, pinned `topcoat = "=0.12.1"` without the `tailwind` feature, and web-only deps scoped to this crate) and add `"crates/mydal-web"` to root `Cargo.toml` `[workspace].members`.
  - [x] Implement `WebConfig` (`crates/mydal-web/src/config/web_config.rs` + `web_config_test.rs`) parsing env vars (plus optional `--config-dir` / `--listen` CLI args):
    - `MYDAL_WEB_LOGIN_PASSWORD` (required, non-empty; fail fast with clear error on startup if unset or blank)
    - `MYDAL_CONFIG_DIR` (defaults to `.`; Dockerfile sets `/config`)
    - `MYDAL_WEB_USE_GLOBAL_CONFIG` (default `false`)
    - `MYDAL_WEB_LISTEN` (default `127.0.0.1:3000`; Dockerfile sets `0.0.0.0:3000`)
    - `MYDAL_WEB_SESSION_TTL_SECS` (default `86400`)
    - `MYDAL_WEB_COOKIE_SECURE` (default `false`)
    - `MYDAL_WEB_MAX_UPLOAD_MB` (default `10240`, i.e. 10 GiB, converted with `u64` byte math for Topcoat's `BodyLimit`)
  - [x] Implement `AppState` (`crates/mydal-web/src/app_state.rs`) holding `Arc<StorageManager>` and `WebConfig`, injected into Topcoat request context (`Cx`).
  - [x] Wire `crates/mydal-web/src/main.rs` with `tracing_subscriber` + `EnvFilter`, Topcoat `module_router!()`, and `GET /healthz` returning `200 OK`.
  - [x] Verify `cargo check -p mydal` and `cargo nextest run --test-threads 1 --fail-fast -p mydal-core -p mydal` pass independently of `mydal-web`.
- Done when: `mydal-web` compiles, refuses to start when `MYDAL_WEB_LOGIN_PASSWORD` is missing/empty, serves `200 OK` on `GET /healthz` when configured, and all workspace tests + clippy pass.

---

### Phase 5: Authentication & Session Management (`MYDAL_WEB_LOGIN_PASSWORD`) [STATUS: DONE]
- Goal: Protect the web interface with password login backed by `MYDAL_WEB_LOGIN_PASSWORD`, constant-time verification, and Topcoat cookie sessions.
- Tasks:
  - [x] Add `crates/mydal-web/src/auth/password_verifier.rs` (+ `_test.rs`) performing constant-time comparison against SHA-256 digests of `MYDAL_WEB_LOGIN_PASSWORD` and submitted password.
  - [x] Add `crates/mydal-web/src/auth/session_store.rs` (+ `_test.rs`) implementing an in-memory `topcoat-session` token store (storing hashed session tokens with TTL expiration and periodic pruning).
  - [x] Add `crates/mydal-web/src/auth/login_rate_limiter.rs` (+ `_test.rs`) with a bounded sliding window to throttle repeated failed login attempts.
  - [x] Add `crates/mydal-web/src/auth/guard.rs` (`require_auth(cx)`) that validates the active session via Topcoat cookies/sessions, redirects unauthenticated page visits to `/login?next=...` (validating relative-only `next` targets to prevent open redirects), and returns `401` on raw download/API endpoints.
  - [x] Build `GET /login`, `POST /login`, and `POST /logout` Topcoat routes with `HttpOnly`, `SameSite=Lax`, and configurable `Secure` cookie attributes.
  - [x] Add tests covering valid/invalid passwords, session expiry, logout invalidation, rate limiting, open-redirect rejection, and unauthenticated route blocking.
- Done when: Unauthenticated requests to `/` redirect to `/login`, valid `MYDAL_WEB_LOGIN_PASSWORD` establishes a session cookie, logout clears the session, and all tests + clippy pass.

---

### Phase 6: Base Layout, Styling & Multi-Storage Dashboard [STATUS: DONE]
- Goal: Build the Topcoat SSR layout shell and storages overview dashboard displaying all backends discovered from the mounted config directory.
- Tasks:
  - [x] Set up styling via Tailwind CDN (`<script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4"></script>` in the document `<head>`, avoiding any Tailwind CLI download or `build.rs` asset bundling) and build the shared `#[layout]` shell with persistent storage switcher sidebar, active config directory badge, reload button, and logout button.
  - [x] Build `GET /` dashboard listing all configured storages from `StorageManager::list_storages()` (showing name, backend kind `s3`/`dropbox`, source TOML filename, non-secret connection details, and empty-state prompt when no storages exist yet).
  - [x] Add `POST /storages/{name}/check` connectivity check action using `StorageManager::check_connectivity` with clear inline status feedback (reusing the same core check logic as `mydal <storage> check`).
  - [x] Add `POST /storages/reload` action to re-scan `MYDAL_CONFIG_DIR` for externally edited `mydal.toml` / `mydal.<label>.toml` files without restarting the server.
  - [x] Add tests verifying dashboard rendering, multi-storage display, connectivity check handling, and asserting that raw secret values never appear in rendered HTML.
- Done when: Signed-in users see all storages from `MYDAL_CONFIG_DIR`, can test connectivity per storage, can reload configs on demand, and all tests + clippy pass.

---

### Phase 7: Storage Backend Management UI (Create, Edit, Delete, Dropbox OAuth) [STATUS: DONE]
- Goal: Allow creating, editing, deleting, and authorizing multiple S3 and Dropbox storage backends directly from the web UI.
- Tasks:
  - [x] Build `GET /storages/new` and `POST /storages/new` supporting both S3 (`bucket`, `region`, optional `endpoint`, `access_key_id`, `secret_access_key`) and Dropbox (`app_key`, `app_secret`, optional `refresh_token`), plus target config file selection (`mydal.toml`, existing `mydal.<label>.toml`, or new validated `mydal.<label>.toml`).
  - [x] Build `GET /storages/{name}/edit` and `POST /storages/{name}/edit` showing non-secret fields and blank password inputs ("leave blank to keep existing secret") so editing non-secret fields preserves stored secrets safely.
  - [x] Build `POST /storages/{name}/delete` with confirmation UI removing `[storage.<name>]` from its source file via `StorageManager::delete_storage`.
  - [x] Build `GET /storages/{name}/auth` and `POST /storages/{name}/auth` for Dropbox storages: displays the `mydal_core::dropbox::build_authorize_url` link, accepts the pasted authorization code, calls `exchange_authorization_code`, persists the new `refresh_token`, and runs a connectivity check.
  - [x] Handle read-only mounted config directories (`:ro`) gracefully: show a read-only indicator in the UI and return a clear error banner on config mutation attempts.
  - [x] Add unit/handler tests covering S3 & Dropbox create/edit/delete across multiple TOML files, secret preservation on partial edit, invalid config filename rejection, and `:ro` config directory handling.
- Done when: Users can manage multiple S3/Dropbox backends across `mydal*.toml` files from the browser, Dropbox OAuth code exchange persists `refresh_token`, `:ro` mounts degrade cleanly, and all tests + clippy pass.

---

### Phase 8: Web File Browser & CRUD Operations [STATUS: DONE]
- Goal: Provide full file and directory browsing, streaming upload/download, folder creation, and deletion per storage backend.
- Tasks:
  - [x] Build `GET /storages/{name}/files` (with optional `path` prefix query param) using `mydal_core::ops::list_entries`:
    - Breadcrumb navigation (`/` -> nested folders) with safe path normalization.
    - Folder-first table listing name, size, last-modified timestamp, download link (files), and delete action.
  - [x] Build `POST /storages/{name}/upload` using Topcoat's `Multipart` extractor streaming directly into `mydal_core::ops::upload_stream`, supporting single/multiple files (and optional relative paths) up to `MYDAL_WEB_MAX_UPLOAD_MB` (default 10 GiB) with bounded constant memory.
  - [x] Build `POST /storages/{name}/mkdir` calling `mydal_core::ops::create_directory`.
  - [x] Build `GET /storages/{name}/download` streaming directly from `mydal_core::ops::open_download_stream` into a streaming Topcoat `Response<Body>` with `Content-Type`, `Content-Length` (when available), and sanitized `Content-Disposition: attachment`.
  - [x] Build `POST /storages/{name}/files/delete` calling `mydal_core::ops::delete_path` for both files and recursive directories (with confirmation UI; refusing root `/` deletion).
  - [x] Add `crates/mydal-web/tests/web_rustfs.rs` (gated by `rustfs-tests` feature) testing end-to-end login, adding an S3 storage pointing at RustFS, mkdir, upload, list, download (byte-for-byte check), and delete.
- Done when: All file CRUD operations work across configured storage backends via streaming I/O, and unit + RustFS integration tests + clippy pass.

---

### Phase 9: Dockerization & Mounted Config Directory Setup [STATUS: TODO]
- Goal: Containerize `mydal-web` cleanly with mounted `mydal.toml` directory support, healthcheck, and non-root runtime.
- Tasks:
  - [ ] Add `.dockerignore` excluding `target/`, `.git/`, `localtest/`, `dist/`, and `mydal.*.toml` so local secrets never enter the Docker build context.
  - [ ] Add multi-stage `Dockerfile`:
    - Builder stage (Rust `1.99+` bookworm image) compiling `cargo build --release --locked --bin mydal-web` (no external Node/Tailwind CLI download required).
    - Minimal runtime stage (`debian:bookworm-slim` + `ca-certificates` + `curl`), non-root user (`mydal`), `VOLUME /config`, `EXPOSE 3000`, `ENV MYDAL_CONFIG_DIR=/config`, `ENV MYDAL_WEB_LISTEN=0.0.0.0:3000`.
    - Single-command `HEALTHCHECK` calling `curl -sf http://127.0.0.1:3000/healthz`.
  - [ ] Add `docker-compose.web.yml` (kept separate from `docker-compose.yml` so existing RustFS CI stays fast and unchanged):
    - Mounts `${MYDAL_CONFIG_DIR:-./localtest}:/config` (works with both `:rw` and `:ro`).
    - Requires `MYDAL_WEB_LOGIN_PASSWORD` (`${MYDAL_WEB_LOGIN_PASSWORD:?set MYDAL_WEB_LOGIN_PASSWORD}`).
    - Maps `${MYDAL_WEB_PORT:-3000}:3000`.
    - Supports combining with `docker-compose.yml` (`docker compose -f docker-compose.yml -f docker-compose.web.yml up`) for local testing against RustFS.
  - [ ] Verify locally: `docker build` succeeds, container exits fast if `MYDAL_WEB_LOGIN_PASSWORD` is omitted, starts cleanly with mounted config dir, passes healthcheck, and serves login + storage management + file ops.
- Done when: Docker image builds cleanly, mounts a host directory of `mydal*.toml` files into `/config`, authenticates with `MYDAL_WEB_LOGIN_PASSWORD`, and passes healthcheck.

---

### Phase 10: CI Integration, CLI Removal-Safety Verification & Docs [STATUS: TODO]
- Goal: Wire CI checks for the full workspace, standalone CLI, and Docker image, and document web usage and architecture.
- Tasks:
  - [ ] Update `.github/workflows/ci.yml`:
    - Keep `check` and `test` covering all workspace members (`mydal-core`, `mydal`, `mydal-web`).
    - Add a standalone CLI verification step (`cargo check --locked -p mydal` and `cargo nextest run --test-threads 1 --fail-fast -p mydal-core -p mydal`) confirming CLI independence.
    - Add a `docker-build` job on `ubuntu-latest` validating `docker build .`.
    - Fix the latent `docker compose up -d --wait` one-shot `bucket-init` race in `rustfs-integration` by starting `rustfs` with `--wait` and running `bucket-init` via `docker compose run --rm bucket-init`.
  - [ ] Update `.github/workflows/release.yml` with a decoupled `docker-release` job (depending only on `verify`, running in parallel with CLI binary builds) that builds and pushes the `mydal-web` image to Docker Hub (`${{ secrets.DOCKERHUB_USERNAME }}/mydal-web`, tagged `<version>` and `latest`) using `DOCKERHUB_USERNAME` and `DOCKERHUB_TOKEN` GitHub secrets, without affecting CLI releases if `mydal-web` is removed.
  - [ ] Add `docs/web-interface.md` and update `README.md` covering local run, Docker/Compose usage, mounting config dirs (`:rw` vs `:ro`) and UID/permission setup, all `MYDAL_WEB_*` env vars, HTTPS reverse-proxy setup (`MYDAL_WEB_COOKIE_SECURE=true`), required Docker Hub GitHub secrets (`DOCKERHUB_USERNAME`, `DOCKERHUB_TOKEN`), and how to remove `crates/mydal-web` cleanly if desired.
  - [ ] Run full verification: `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo nextest run --test-threads 1 --fail-fast`, `cargo test --doc`, RustFS integration tests, and `docker build`.
- Done when: All CI checks, tests, RustFS integration tests, Docker build, and docs are complete and verified.

---

## Unknowns, risks, assumptions

- **Topcoat API & MSRV (`=0.12.1`, Rust `1.99`):** `tokio-rs/topcoat` is experimental (`0.x`) and sets `rust-version = "1.99"` (local toolchain is `1.100.0`). Pinning exact versions in `crates/mydal-web/Cargo.toml` isolates MSRV and breaking changes from `mydal-core` and `mydal` (`1.91`). Exact `topcoat-session`, `Multipart`, `BodyLimit`, and streaming `Response<Body>` signatures will be confirmed against installed docs at the start of Phase 4.
- **Tailwind via CDN:** Styling loads Tailwind from CDN (`@tailwindcss/browser@4`) in the HTML `<head>`, avoiding Tailwind CLI downloads and `build.rs` asset bundling. Trade-off: browsers need internet access to load CDN styles (the app remains functional without CSS in air-gapped networks).
- **Single-password auth model:** `MYDAL_WEB_LOGIN_PASSWORD` is a single shared admin password (multi-user accounts/RBAC are out of scope). Sessions are stored in memory, so restarting the container requires signing in again.
- **Mounted config directory permissions:** Host directories mounted into `/config` may be `:ro` or owned by a host UID different from the container's non-root user. Read/file operations continue working on read-only mounts; config edits surface a clear read-only message, and docs will note UID/permission setup for writable mounts.
- **Docker Hub publishing:** `.github/workflows/release.yml` pushes `${{ secrets.DOCKERHUB_USERNAME }}/mydal-web` on `v*` tags using `DOCKERHUB_USERNAME` and `DOCKERHUB_TOKEN` secrets (defaulting to `linux/amd64`, or multi-arch `linux/amd64,linux/arm64` via Buildx if desired). If those secrets are absent in forks, the job can be skipped or fails explicitly.
- **Large uploads (up to 10 GiB) & HTTPS:** Streaming uploads via `Multipart` -> `upload_stream` avoid buffering full files in RAM, bounded by `MYDAL_WEB_MAX_UPLOAD_MB` (default `10240`). For 10 GiB S3 uploads, `upload_stream` must verify OpenDAL's multipart chunk size (at least ~5-8 MiB per part so part count stays well below S3's 10,000-part limit). Reverse proxies (Nginx/Caddy/Traefik) also need matching body-size and request-timeout limits; TLS termination is handled by the reverse proxy with `MYDAL_WEB_COOKIE_SECURE=true`.
