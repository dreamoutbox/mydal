# PLAN: mydal

A Rust CLI wrapping [Apache OpenDAL](https://opendal.apache.org/) (`opendal = "0.59.5"`) to list,
upload, download and delete files across storage backends. Initial backends: S3 (incl.
S3-compatible such as RustFS) and Dropbox. Stable Rust only, edition 2024.

## Target UX

```sh
mydal init # interactive config wizard
mydal mys3 list /remote/dir/ --recursive
mydal mys3 upload ./local/file.txt /remote/file.txt
mydal mydropbox download /remote/file.txt ./local/
mydal mydropbox delete /remote/file.txt
mydal mydropbox auth # Dropbox-only: OAuth flow, stores refresh token
```

`mys3` / `mydropbox` are user-chosen storage names defined in config, not built-in keywords.

## Config design

### Locations

Scanned in order (later overrides earlier **by storage name**):

1. Global: `$XDG_CONFIG_HOME/mydal/` (fallback `~/.config/mydal/`), only if it exists.
2. Project: current directory, or `--config-dir <path>` if given.

Within one directory, a storage name defined in two files is an error (names both files).
Across directories, project wins over global (logged at `debug`). `mydal init` and
`mydal <name> auth` write back to the file the storage came from.

### Files

Any of `mydal.toml` or `mydal.<label>.toml` (e.g. `mydal.dev.toml`, `mydal.prod.toml`). The
`<label>` is only for the user's grouping; it has no meaning to mydal. Every file uses the same
format and may hold multiple storages. `mydal.example.toml` is always skipped.

```toml
# mydal.dev.toml
[storage.devs3]
type = "s3"
bucket = "mydal-dev"                  # required
region = "us-east-1"                  # required
access_key_id = "rustfs"              # required
secret_access_key = "rustfs"          # required
endpoint = "http://localhost:9000"    # optional; blank = AWS

[storage.mydropbox]
type = "dropbox"
app_key = "..."                       # required (OAuth client_id)
app_secret = "..."                    # required (OAuth client_secret)
refresh_token = "..."                 # required; obtain via `mydal mydropbox auth`
```

Dropbox short-lived access tokens are never stored: OpenDAL exchanges `refresh_token` +
`app_key` + `app_secret` for access tokens automatically at runtime.

### Rules

- Storage names: `[a-z0-9_-]+`, not a reserved top-level command (`init`, `help`).
- `mydal.*.toml` is the "local / secret" pattern: repo `.gitignore` has `mydal.*.toml` plus
  `!mydal.example.toml`; `mydal init` offers to add the pattern to the user's `.gitignore`.
- Config files written by mydal get `0600` permissions on Unix. Secrets stay plaintext (agreed).

## Repository layout (target)

```
Cargo.toml                    # workspace, edition 2024, opendal = "0.59.5"
crates/mydal-core/            # lib: config, discovery, operator factory, file ops, dropbox oauth (thiserror)
crates/mydal/                 # bin: clap CLI, init wizard, prompts, tracing setup (anyhow)
docker-compose.yml            # rustfs + bucket bootstrap
mydal.example.toml
scripts/create-dev-bucket.sh  # used by compose and CI
scripts/package-release.sh    # used by release workflow
.github/workflows/ci.yml
.github/workflows/release.yml
docs/manual-testing-dropbox.md
```

---

### Phase 1: Workspace scaffold [STATUS: DONE]
- Goal: Empty-but-building Cargo workspace with stable-toolchain lint/format/test tooling.
- Tasks:
  - [x] Root `Cargo.toml` workspace (resolver 3, edition 2024), `[workspace.dependencies]`:
        `opendal = { version = "0.59.5", default-features = false, features = ["services-s3", "services-dropbox"] }`
        (plus whatever TLS/runtime feature 0.59 requires), tokio, clap, serde, toml, toml_edit,
        thiserror, anyhow, tracing, tracing-subscriber, inquire, reqwest, dirs, tempfile (dev).
  - [x] `crates/mydal-core` (lib) and `crates/mydal` (bin `mydal`) with stub `main` that
        initializes `tracing_subscriber` with `EnvFilter`.
  - [x] `rust-toolchain.toml` pinned to `stable` with `rustfmt`, `clippy` components.
  - [x] `rustfmt.toml` with stable-only options (no `imports_granularity`; module-granular
        imports are kept by convention/review).
  - [x] Workspace clippy lints (`dbg_macro = "deny"`, `unwrap_used = "deny"`).
  - [x] `.gitignore`: `/target`, `mydal.*.toml`, `!mydal.example.toml`.
- Done when: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build`,
  `cargo nextest run --test-threads 1 --fail-fast` all succeed on stable.

### Phase 2: CI workflow [STATUS: DONE]
- Goal: Every push/PR is checked automatically.
- Tasks:
  - [x] `.github/workflows/ci.yml` on `push` + `pull_request`: checkout, stable toolchain,
        rust cache, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
        `cargo nextest run --test-threads 1 --fail-fast` (via `taiki-e/install-action`).
  - [x] Matrix: ubuntu, macos, windows for the unit test job.
  - [x] Each `run:` step is a single command (multi-command logic goes in `scripts/`).
- Done when: workflow is green on the scaffold commit.

### Phase 3: Dev S3 via docker compose [STATUS: DONE]
- Goal: One command brings up RustFS with a ready-to-use dev bucket.
- Tasks:
  - [x] `docker-compose.yml` with `rustfs/rustfs:latest` (ports 9000/9001, `rustfs_data` volume,
        `rustfsadmin`/`rustfsadmin` creds, console enabled) per project rules.
  - [x] `rustfs` healthcheck as a single inline command.
  - [x] `bucket-init` one-shot service (`amazon/aws-cli`) running mounted, executable
        `scripts/create-dev-bucket.sh` (shebang, retry loop, idempotent bucket creation),
        `depends_on: rustfs: condition: service_healthy`.
  - [x] `mydal.example.toml` with `[storage.devs3]` pointing at `http://localhost:9000` and a
        commented Dropbox example.
- Done when: `docker compose up -d` leaves bucket `mydal-dev` present; re-running is a no-op;
  console reachable at `http://localhost:9001`.

### Phase 4: Config model and parsing [STATUS: DONE]
- Goal: Parse one config file into validated storage definitions.
- Tasks:
  - [x] Under `config/`, one type per file: `StorageKind` enum (`S3`, `Dropbox`), `S3Config`,
        `DropboxConfig`, `StorageConfig` (`#[serde(tag = "type")]`), `StorageName` newtype
        (charset + reserved-name validation), `ConfigFile` (`storage: BTreeMap<StorageName, StorageConfig>`).
  - [x] Required keys enforced by serde (no `Option` for required fields); `endpoint` optional;
        `deny_unknown_fields` so typos fail loudly.
  - [x] `ConfigError` (thiserror) with file path + TOML span context.
  - [x] Unit tests (`*_test.rs`): multi-storage file, each missing required key per backend,
        unknown `type`, unknown field, invalid/reserved name.
- Done when: unit tests pass; every error message names the file and key.

### Phase 5: Config discovery and merge [STATUS: DONE]
- Goal: Build a `StorageRegistry` from global + project directories.
- Tasks:
  - [x] Resolve global dir (`$XDG_CONFIG_HOME/mydal` -> `~/.config/mydal`, via `dirs`); skip if absent.
  - [x] Scan a directory for `mydal.toml` and `mydal.<label>.toml` (skip `mydal.example.toml`,
        ignore other files); deterministic order (sorted).
  - [x] Merge: duplicate name within a dir -> error naming both files; project overrides global.
  - [x] Registry records each storage's source file path (needed by `init` and `auth` write-back).
  - [x] Unit tests with `tempfile` dirs: global only, project only, both with override,
        same-dir duplicate, labelled files (`dev`/`prod`), example file skipped, missing global dir.
- Done when: unit tests pass.

### Phase 6: Operator factory [STATUS: TODO]
- Goal: Turn a `StorageConfig` into an OpenDAL `Operator`.
- Tasks:
  - [ ] S3: bucket, region, optional endpoint, credentials; disable env/profile credential
        loading so behavior comes only from mydal config.
  - [ ] Dropbox: `client_id` = `app_key`, `client_secret` = `app_secret`, `refresh_token`.
  - [ ] Map OpenDAL errors into core error type with storage-name context.
  - [ ] Unit tests: operators build for valid configs (no network).
- Done when: unit tests pass; manual `Operator::check()` against RustFS succeeds.

### Phase 7: CLI skeleton with dynamic storage dispatch [STATUS: TODO]
- Goal: `mydal <storage> <action> ...` parses and routes.
- Tasks:
  - [ ] clap derive: top-level `Init` + `#[command(external_subcommand)]` capturing
        `<storage> <args...>`, re-parsed into `StorageAction`:
        `List { path, recursive }`, `Upload { local, remote }`, `Download { remote, local, force }`,
        `Delete { remote, force }`, `Auth` (Dropbox only).
  - [ ] Global `--config-dir <path>`.
  - [ ] Unknown storage: error listing available names + source files. `auth` on a non-Dropbox
        storage: clear error.
  - [ ] Actions stubbed ("not implemented") so the phase ships.
  - [ ] Parsing tests per action, unknown storage, reserved names, `auth` on S3.
- Done when: tests pass; `mydal nosuch upload a b` prints a helpful error, non-zero exit.

### Phase 8: File operations (list / upload / download / delete) [STATUS: TODO]
- Goal: Real file CRUD against S3 and Dropbox.
- Tasks:
  - [ ] `list [path]` (default `/`): one entry per line, directories with trailing `/`;
        `--recursive` walks the tree.
  - [ ] `upload`: stream local file via `Operator::writer` (no full-file buffering). Remote path
        ending in `/` -> append local file name. Overwrites (covers "update").
  - [ ] `download`: stream via `Operator::reader`. Existing local directory -> append remote file
        name. Refuse to overwrite an existing local file unless `--force`.
  - [ ] `delete`: `stat` first, error on NotFound unless `--force`.
  - [ ] Shared path-join helpers in one module, unit-tested.
  - [ ] `tracing` span per operation; concise success line on stdout.
  - [ ] Integration tests `crates/mydal/tests/s3_rustfs.rs` behind cargo feature `rustfs-tests`:
        upload -> list shows it -> download -> byte compare -> delete -> list no longer shows it.
  - [ ] CI: add a job that runs `docker compose up -d --wait` then nextest with `--features rustfs-tests`.
- Done when: integration tests pass locally and in CI.

### Phase 9: `mydal init` wizard [STATUS: TODO]
- Goal: Interactive setup that writes a valid config entry.
- Tasks:
  - [ ] Flow (`inquire`):
    1. Select storage type (`S3`, `Dropbox`).
    2. Storage name (default `mys3` / `mydropbox`, validated by `StorageName`).
    3. S3: select region (AWS region list + "Custom..."), endpoint (optional, blank = AWS),
       bucket, access key id, secret access key (masked).
    4. Dropbox: app key, app secret (masked), then choose: "Authorize in browser now"
       (runs the Phase 10 flow; until Phase 10 ships, this option is hidden) or "Paste existing refresh token".
    5. Save location: project dir or global `~/.config/mydal/`.
    6. File name: default `mydal.toml`; suggest existing `mydal*.toml` files in that dir;
       validate pattern `mydal.toml` / `mydal.<label>.toml`.
    7. If the name already exists in the target file: confirm overwrite.
    8. If location is project and file matches `mydal.*.toml` and `.gitignore` lacks the
       pattern: offer to append it.
    9. Optional connectivity check (`Operator::check()`).
  - [ ] Pure logic separated from prompts: `InitAnswers` -> `StorageConfig` -> TOML edit.
        Insert/replace `[storage.<name>]` via `toml_edit`, preserving existing comments/entries.
  - [ ] `.gitignore` helper: detect pattern, append idempotently, create if missing.
  - [ ] Written files get `0600` on Unix; create global dir if needed.
  - [ ] Unit tests: answers -> TOML per backend, insert into existing multi-storage file
        preserving comments, overwrite path, gitignore idempotency, file-name validation.
- Done when: tests pass; `mydal init` against RustFS produces a config that
  `mydal devs3 upload` uses successfully.

### Phase 10: Dropbox `auth` subcommand [STATUS: TODO]
- Goal: `mydal <dropbox-storage> auth` guides the user to obtain/renew a refresh token and saves it.
- Tasks:
  - [ ] OAuth 2 code flow (no redirect URI, so no local server): print + try to open
        `https://www.dropbox.com/oauth2/authorize?client_id=<app_key>&response_type=code&token_access_type=offline`,
        prompt user to paste the code.
  - [ ] Exchange code at `https://api.dropboxapi.com/oauth2/token` (reqwest, `app_key`/`app_secret`)
        -> `refresh_token`; surface Dropbox error bodies clearly.
  - [ ] Write `refresh_token` back into the storage's source file via `toml_edit` (keep other content).
  - [ ] Verify by building the operator and calling `Operator::check()`; print result.
  - [ ] Wire the "Authorize in browser now" option into `init`.
  - [ ] Help text explains: access tokens are short-lived and auto-refreshed; re-run `auth` if
        the refresh token is revoked or the app's permissions change.
  - [ ] Unit tests: authorize-URL construction, token-response parsing (success + error JSON),
        write-back into a multi-storage file. Network exchange verified manually.
  - [ ] `docs/manual-testing-dropbox.md`: create Dropbox app (scopes `files.content.read`,
        `files.content.write`, `files.metadata.read`), run `init` -> `auth` -> list/upload/download/delete
        checklist.
- Done when: unit tests pass; manual checklist completed by the user against a real Dropbox app.

### Phase 11: Release workflow [STATUS: TODO]
- Goal: Pushing a `v*` tag builds binaries and publishes a GitHub Release.
- Tasks:
  - [ ] `.github/workflows/release.yml` on `push: tags: ["v*"]`, `permissions: contents: write`.
  - [ ] Verify tag matches `crates/mydal` version (single command step, fail fast).
  - [ ] Build matrix (`--release --locked`): `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`,
        `aarch64-unknown-linux-gnu` (via `cross`), `x86_64-apple-darwin`, `aarch64-apple-darwin`,
        `x86_64-pc-windows-msvc`.
  - [ ] `scripts/package-release.sh`: archive binary + README + LICENSE as
        `mydal-<version>-<target>.tar.gz` (`.zip` on Windows) and write `.sha256`.
  - [ ] Final job collects artifacts and creates the release (`softprops/action-gh-release`) with
        auto-generated notes.
- Done when: pushing a test tag (e.g. `v0.1.0-rc.1`) on a fork produces a release with all
  archives + checksums, and a downloaded binary runs `mydal --help`.

### Phase 12: Docs and polish [STATUS: TODO]
- Goal: Usable by someone who has not read this plan.
- Tasks:
  - [ ] `README.md`: install (release binaries / `cargo install`), `mydal init`, config locations
        and precedence, file naming, gitignore advice, Dropbox `auth`, dev RustFS setup,
        `RUST_LOG=mydal=debug`.
  - [ ] Exit-code enum: success, usage error, config error, storage error, auth error.
  - [ ] Add LICENSE (needed by release archives - choose license).
- Done when: README walkthrough works end to end on a clean checkout.

---

## Unknowns, risks, assumptions

- **OpenDAL 0.59.5 specifics:** exact feature names (TLS backend, Dropbox refresh-token support,
  S3 "disable env credentials" option) to be confirmed against the 0.59 docs in Phase 1/6.
- **Dropbox testing:** no emulator; Dropbox paths are tested by the user via
  `docs/manual-testing-dropbox.md`, not in CI.
- **Override semantics:** project config fully replaces a global storage of the same name (no
  per-key merging).
- **Plaintext secrets:** accepted; mitigated by gitignore pattern and `0600` permissions.
- **Release cross-compilation:** musl/aarch64 builds depend on a pure-Rust TLS stack (rustls);
  if a dependency pulls OpenSSL, those targets need extra setup.
- **License:** not specified yet; needed before the first release.
- **Formatting:** stable rustfmt can't enforce module-granular imports; that rule is enforced by
  review only.
