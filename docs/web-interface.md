# `mydal-web` Interface

`mydal-web` is a standalone Rust web interface crate built with [Topcoat](https://github.com/tokio-rs/topcoat) and `mydal-core` for managing multiple storage backends (S3 / S3-compatible and Dropbox) and browsing/uploading/downloading/deleting files from a browser.

## Features

- Single-password login enforced via `MYDAL_WEB_LOGIN_PASSWORD` with constant-time verification, in-memory sessions, login rate limiting, and `HttpOnly` / `SameSite=Lax` cookies.
- Mount any host directory containing `mydal.toml` and/or `mydal.<label>.toml` files into `/config` (or pass `MYDAL_CONFIG_DIR` / `--config-dir`).
- Reload mounted configs without restarting the server.
- Add, edit, delete, and connectivity-check multiple S3 and Dropbox backends from the UI (secret values are never rendered back into HTML, and blank secret inputs during edit preserve existing credentials).
- Guided Dropbox OAuth offline refresh-token exchange right from the browser.
- File browser with breadcrumb navigation, folder creation, streaming multipart uploads (default max 10 GiB), streaming downloads, and file/recursive-directory deletion.
- Unauthenticated `GET /healthz` endpoint for Docker health checks and load balancers.

## Running Locally

Requires Rust stable (1.99+ for `mydal-web`; `mydal-core` and `mydal` CLI remain at MSRV 1.91):

```sh
./scripts/run-web-local.sh
# Or with custom settings:
MYDAL_WEB_LOGIN_PASSWORD=secret MYDAL_CONFIG_DIR=./localtest ./scripts/run-web-local.sh
```

Open `http://127.0.0.1:3000` and sign in with `MYDAL_WEB_LOGIN_PASSWORD`.

## Running with Docker

### `docker run`

Build the image:

```sh
./scripts/build-web-image.sh
# Or with custom image name/tag:
IMAGE_NAME=myuser/mydal-web IMAGE_TAG=0.2.0 ./scripts/build-web-image.sh
```

Run with a mounted config directory:

```sh
docker run -d --name mydal-web \
  -p 3000:3000 \
  -v /path/to/mydal-configs:/config \
  -e MYDAL_WEB_LOGIN_PASSWORD=change-me \
  mydal-web
```

### Docker Compose

Use `scripts/run-web-docker.sh` to start `mydal-web` together with the bundled local RustFS service (`docker-compose.yml` + `docker-compose.web.yml`):

```sh
./scripts/run-web-docker.sh
# Or with custom settings / detached:
MYDAL_CONFIG_DIR=./localtest MYDAL_WEB_LOGIN_PASSWORD=secret ./scripts/run-web-docker.sh -d
```

Inside the Compose network, configure your RustFS storage endpoint as `http://rustfs:9000`.

To run `mydal-web` standalone without RustFS:

```sh
MYDAL_CONFIG_DIR=./localtest \
MYDAL_WEB_LOGIN_PASSWORD=change-me \
  docker compose -f docker-compose.web.yml up --build
```

## Mounted Config Directory Permissions (`:rw` vs `:ro`)

- **Read-only mount (`-v /host/configs:/config:ro`):** All configured storages load normally and file operations (browse, upload, download, mkdir, delete) work normally. The UI shows a `read-only` indicator and blocks config mutations with a clear error message.
- **Read-write mount (`-v /host/configs:/config`):** The container runs as non-root user `mydal` (`UID 1000`, `GID 1000`). Ensure the mounted host directory is writable by UID `1000` (or pass `--user "$(id -u):$(id -g)"` to `docker run`) so `mydal-web` can create or update `mydal*.toml` files with `0600` permissions.

## Environment Variables

| Variable | Required | Default | Description |
| --- | --- | --- | --- |
| `MYDAL_WEB_LOGIN_PASSWORD` | Yes | - | Admin password required to sign in. Server refuses to start if unset or blank. |
| `MYDAL_CONFIG_DIR` | No | `.` (`/config` in Docker) | Directory scanned for `mydal.toml` and `mydal.<label>.toml`. Overridden by `--config-dir`. |
| `MYDAL_WEB_USE_GLOBAL_CONFIG` | No | `false` | Set to `true` to also merge `~/.config/mydal` below `MYDAL_CONFIG_DIR`. |
| `MYDAL_WEB_LISTEN` | No | `127.0.0.1:3000` (`0.0.0.0:3000` in Docker) | Listen address (`host:port`). Overridden by `--listen`. |
| `MYDAL_WEB_SESSION_TTL_SECS` | No | `86400` | Session lifetime in seconds (24 hours). |
| `MYDAL_WEB_COOKIE_SECURE` | No | `false` | Set to `true` when served behind HTTPS so the session cookie uses `Secure` and the `__Host-` prefix. |
| `MYDAL_WEB_MAX_UPLOAD_MB` | No | `10240` | Maximum streaming upload size in MiB (default 10 GiB). |
| `RUST_LOG` | No | `mydal_web=info,mydal_core=info` in Docker | Tracing log filter. |

## Reverse Proxy & Large Uploads (HTTPS)

When exposing `mydal-web` behind Caddy, Nginx, or Traefik:

1. Terminate TLS at the reverse proxy and set `MYDAL_WEB_COOKIE_SECURE=true`.
2. Forward `Host`, `Origin`, and `X-Forwarded-For` headers so Topcoat's built-in `OriginPolicy` CSRF check and login rate limiter work accurately.
3. Match your proxy's upload body limit and request timeouts to `MYDAL_WEB_MAX_UPLOAD_MB` (for example in Nginx: `client_max_body_size 10G; proxy_request_buffering off;`).

## Docker Hub Publishing on Release Tags

`.github/workflows/release.yml` includes an independent `docker-release` job triggered on `v*` tags that pushes `<DOCKERHUB_USERNAME>/mydal-web` tagged with `<major>.<minor>.<patch>`, `<major>.<minor>`, and `latest`.

Configure these GitHub repository secrets before tagging a release:

- `DOCKERHUB_USERNAME`: your Docker Hub username.
- `DOCKERHUB_TOKEN`: a Docker Hub access token with Read & Write permissions.

## Architecture & Removing `mydal-web`

The workspace enforces a strict one-way dependency boundary:

- `crates/mydal-core`: shared library (`config`, `dropbox`, `operator`, `ops`, `manager`).
- `crates/mydal`: CLI binary depending only on `mydal-core`.
- `crates/mydal-web`: web UI binary depending on `mydal-core` and `topcoat` (with all web-only dependencies and MSRV `1.99` isolated in `crates/mydal-web/Cargo.toml`).

If you ever want to remove the web interface while keeping the `mydal` CLI completely intact:

1. Delete `crates/mydal-web`, `Dockerfile`, `.dockerignore`, and `docker-compose.web.yml`.
2. Remove `"crates/mydal-web"` from `[workspace].members` in `Cargo.toml`.
3. Remove the `docker-build` job from `.github/workflows/ci.yml` and the `docker-release` job from `.github/workflows/release.yml`.
