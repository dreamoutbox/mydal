# mydal

A Rust CLI wrapping [Apache OpenDAL](https://opendal.apache.org/) to list, upload, download, and delete files across configured storage backends. Currently supports **S3** (including S3-compatible services like RustFS) and **Dropbox**.

## Installation

### Prebuilt binaries

Download an archive for your platform from the GitHub Releases page, verify its `.sha256` checksum, and place `mydal` on your `PATH`.

### From source

Requires Rust stable (MSRV 1.91, edition 2024):

```sh
cargo install --path crates/mydal --locked
```

## Quick Start

Run the interactive wizard to create your first storage config:

```sh
mydal init
```

Then manage files using the storage name you configured (for example `devs3` or `mydropbox`):

```sh
mydal devs3 check
mydal devs3 upload ./local/report.txt /reports/report.txt
mydal devs3 upload ./local/report.txt /reports/            # keeps local file name
mydal devs3 upload ./local/mydir /mydir                    # uploads directory recursively
mydal devs3 list /reports/ --recursive
mydal devs3 download /reports/report.txt ./downloads/      # writes ./downloads/report.txt
mydal devs3 download /mydir/ ./dl                          # downloads directory recursively
mydal devs3 download /reports/report.txt ./out.txt --force # overwrite existing file
mydal devs3 delete /reports/report.txt
mydal devs3 delete /mydir/                                 # deletes directory recursively
mydal devs3 delete /reports/report.txt --force             # ignore if missing
```

Pass `--config-dir <DIR>` to load project configs from a directory other than the current working directory.

## Configuration

### Discovery & Precedence

`mydal` scans two locations in order:

1. **Global:** `$XDG_CONFIG_HOME/mydal/` (fallback `~/.config/mydal/`), skipped if absent.
2. **Project:** current working directory (or `--config-dir <DIR>`).

Within each directory, `mydal` loads `mydal.toml` and any `mydal.<label>.toml` files (for example `mydal.dev.toml`, `mydal.prod.toml`). `mydal.example.toml` is always ignored.

- Every file uses the same `[storage.<name>]` format and can contain multiple storages.
- Defining the same storage name twice within a single directory is an error.
- If both global and project directories define the same storage name, the project entry replaces the global entry.
- Storage names must match `[a-z0-9_-]+` and cannot collide with built-in commands (`init`, `help`).

### Example

See [mydal.example.toml](mydal.example.toml):

```toml
[storage.devs3]
type = "s3"
bucket = "mydal-dev"
region = "us-east-1"
endpoint = "http://localhost:9000"    # optional; omit for AWS S3
access_key_id = "rustfsadmin"
secret_access_key = "rustfsadmin"

[storage.mydropbox]
type = "dropbox"
app_key = "your-dropbox-app-key"
app_secret = "your-dropbox-app-secret"
refresh_token = "obtain-via-mydal-mydropbox-auth"
```

### Keeping Secrets Out of Git

Store credentials in a labelled file such as `mydal.dev.toml` or `mydal.prod.toml` and add `mydal.*.toml` to `.gitignore` (the `mydal init` wizard offers to append this automatically). Config files written by `mydal` are created with `0600` permissions on Unix.

## Dropbox OAuth (`auth`)

Dropbox short-lived access tokens expire after a few hours, so `mydal` stores a long-lived `refresh_token` alongside `app_key` and `app_secret` and lets OpenDAL refresh access tokens automatically.

To obtain or renew a refresh token for a configured Dropbox storage:

```sh
mydal mydropbox auth
```

This prints (and attempts to open) the Dropbox offline OAuth URL, exchanges the authorization code you paste back, updates `refresh_token` in place inside the storage's source config file, and runs a connectivity check. Re-run `auth` if your refresh token is revoked or after updating your Dropbox app scopes.

For a full step-by-step manual test checklist, see [docs/manual-testing-dropbox.md](docs/manual-testing-dropbox.md).

## Web Interface (`mydal-web`)

<img src="web-screenshots/index.png" alt="web dashboard index page" width="600">

An optional web interface crate (`crates/mydal-web`, built with Topcoat and `mydal-core`) is included for managing multiple storage backends and browsing/uploading/downloading/deleting files in a browser.

Example `docker-compose.yml`:

```yaml
services:
  mydal-web:
    image: dreamoutbox/mydal-web:latest
    ports:
      - "3000:3000"
    volumes:
      - ./config:/config # mount directory containing mydal.toml / mydal.<label>.toml (add :ro for read-only)
    environment:
      - MYDAL_WEB_LOGIN_PASSWORD=change-me
      - MYDAL_CONFIG_DIR=/config
      - MYDAL_WEB_LISTEN=0.0.0.0:3000
      - MYDAL_WEB_COOKIE_SECURE=false # set true behind HTTPS reverse proxy
      - MYDAL_WEB_MAX_UPLOAD_MB=10240
    healthcheck:
      test: ["CMD", "curl", "-sf", "http://127.0.0.1:3000/healthz"]
      interval: 10s
      timeout: 3s
      retries: 3
      start_period: 5s
    restart: unless-stopped
```

Or build and run directly from this repository:

```sh
MYDAL_CONFIG_DIR=./local-docker-config \
MYDAL_WEB_LOGIN_PASSWORD=change-me \
  docker compose -f docker-compose.web.yml up --build
```

`mydal-web` is strictly decoupled from the `mydal` CLI (both depend only on `mydal-core`), so removing `crates/mydal-web` leaves the CLI unaffected. See [docs/web-interface.md](docs/web-interface.md) for environment variables, read-only vs read-write config mounts, reverse-proxy HTTPS setup, and Docker Hub release secrets (`DOCKERHUB_USERNAME`, `DOCKERHUB_TOKEN`).

## Local Development with RustFS

A Docker Compose setup with [RustFS](https://docs.rustfs.com/) and an idempotent bucket bootstrapper (`mydal-dev`) is included:

```sh
docker compose up -d --wait rustfs && docker compose run --rm bucket-init
```

- S3 API: `http://localhost:9000` (override with `RUSTFS_PORT`)
- Console: `http://localhost:9001` (override with `RUSTFS_CONSOLE_PORT`)
- Credentials: `rustfsadmin` / `rustfsadmin`

Run unit tests and RustFS integration tests with `cargo-nextest`:

```sh
cargo nextest run --test-threads 1 --fail-fast
cargo nextest run --test-threads 1 --fail-fast --features rustfs-tests
```

## Diagnostics & Exit Codes

Enable structured diagnostic logs with `RUST_LOG`:

```sh
RUST_LOG=mydal=debug,mydal_core=debug mydal devs3 list /
```

| Exit code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | General error |
| `2` | CLI usage / invalid invocation |
| `3` | Configuration error or unknown storage |
| `4` | Storage or local I/O error |
| `5` | Authentication error (e.g. Dropbox OAuth / missing refresh token) |

## License

Licensed under the [MIT License](LICENSE).
