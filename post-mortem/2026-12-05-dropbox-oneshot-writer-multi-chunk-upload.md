# Postmortem: Dropbox Multi-Chunk Upload Failure (`OneShotWriter`)

**Date:** 2026-12-05
**Severity:** Medium
**Status:** Resolved

## Summary
Uploading a file (`img1.png`) to Dropbox via `mydal-web` failed with `Unsupported (persistent) at write ... OneShotWriter doesn't support multiple write`. Both `upload_stream` and `upload_file` in `crates/mydal-core/src/ops/file_ops.rs` assumed every OpenDAL backend supports multiple `writer.write(...)` calls, whereas `opendal-service-dropbox` (`0.59.5`) only implements single-shot writes.

## Impact
- Any multi-chunk web upload to Dropbox (files split into 2+ HTTP multipart frames, even small files like ~27 KiB) failed completely.
- Any CLI upload to Dropbox larger than `TRANSFER_CHUNK_SIZE` (256 KiB) would fail with the same error.
- S3 / S3-compatible backends (RustFS, AWS S3, DigitalOcean Spaces) were unaffected.

## Timeline
- `19:29` — User reported web upload failure for `img1.png` on Dropbox (`size: 773, written: 26864`, `OneShotWriter doesn't support multiple write`).
- `19:30` — Inspected `opendal-service-dropbox-0.59.5` and confirmed `DropboxBackend::Writer = oio::OneShotWriter<DropboxWriter>` (`write_can_multi == false`).
- `19:31` — Fixed `upload_stream` and `upload_file` in `crates/mydal-core/src/ops/file_ops.rs` to check `op.info().capability().write_can_multi`, added `OpsError::OneShotSizeLimit`, added unit tests, and verified with `fmt`, `clippy`, `nextest`, and doctests.

## Root Cause
1. `opendal-service-dropbox` (`0.59.5`) implements `oio::OneShotWrite` (`write_can_multi == false`) and wraps writes in `oio::OneShotWriter`, which rejects any second `writer.write(...)` call.
2. `upload_stream` checked `write_can_multi` only to decide whether to attach `.chunk(8 MiB)` on `op.writer_with(...)`, then still looped over stream chunks calling `writer.write(chunk)` multiple times.
3. `upload_file` similarly looped over 256 KiB file reads calling `writer.write_from(...)` without checking `write_can_multi`.
4. Existing automated tests exercised `Memory` with small single-shot payloads (and did not catch `OneShotWriter` on `upload_file` > 256 KiB) and RustFS (S3, where `write_can_multi == true`). Dropbox has no local emulator and was tested manually.

## Detection
Manual testing by the user uploading `img1.png` to a Dropbox backend through `mydal-web`.

## Resolution
- `crates/mydal-core/src/ops/file_ops.rs`:
  - Branch on `op.info().capability().write_can_multi` in both `upload_stream` and `upload_file`.
  - When `write_can_multi == false`, collect incoming `Bytes` chunks zero-copy into an `opendal::Buffer` (enforcing `write_total_max_size`, defaulting to 150 MiB to match Dropbox's `/files/upload` single-request limit) and write in a single `op.write(...)` call.
  - Keep true chunked streaming (`8 MiB` multipart parts, constant memory up to 10 GiB+) when `write_can_multi == true`.
- `crates/mydal-core/src/ops/error.rs`: added `OpsError::OneShotSizeLimit` for clear reporting when a one-shot upload exceeds the backend cap.
- `crates/mydal-core/src/ops/file_ops_test.rs`: added regression tests covering multi-chunk one-shot streams, size-limit enforcement, and > 256 KiB one-shot local file uploads.

## Lessons Learned / Action Items
- [x] Check `op.info().capability().write_can_multi` before using multi-write `Operator::writer` loops in both `upload_stream` and `upload_file`.
- [x] Add unit tests covering multi-chunk streams and > 256 KiB files on one-shot OpenDAL backends.
- [ ] Audit remaining OpenDAL backend capability assumptions (e.g. `create_dir`, `list_with_recursive`, `stat`) whenever adding a new backend service to `mydal-core`.
- [ ] Document the 150 MiB Dropbox single-shot upload limit in `docs/web-interface.md` and `docs/manual-testing-dropbox.md` (or add Dropbox upload-session chunking later if > 150 MiB Dropbox uploads are needed).
