# Fatrocu Architecture

This document describes the current architecture of **Fatrocu Desktop** as
implemented in this repository and its relationship to the shared core. It is a
map for contributors and agents, not a roadmap. Keep it accurate when the code
changes.

## 1. System context

Fatrocu is a local-first document review application for Turkish invoices and
OKC documents (receipts, Z reports, UTTS fuel slips). It extracts suggested
values, requires a human to compare every value with the original, and exports
only approved records. It does not file returns, post accounting entries, or
send messages.

The product is split across repositories:

| Repository | Role |
| --- | --- |
| `Fatrocu/Fatrocu` (this repo) | Desktop application: Rust 2024, `eframe`/`egui` UI for Windows and Linux |
| `Fatrocu/fatrocu-cli` | Shared Rust core (`fatrocu_core`) and the CLI: extraction, OCR, storage, approvals, export, reconciliation, assistant tools, update verification, pricing/schema types |
| `Fatrocu/fatrocu-server` | Optional `llama.cpp` runtime installer/model manager; separate from the desktop, which uses independently managed model endpoints |
| `Fatrocu/fatrocu-docs` | Public user documentation (GitHub Pages) |

`core-revision.txt` is the sole source of truth for the pinned core commit.
`Cargo.toml` uses a path dependency `fatrocu-cli = { path = "../fatrocu-cli" }`.
CI and packaging scripts read `core-revision.txt`, check out the core at that
revision and build the pair. The pinned revision is part of the build contract:
do not change the desktop against an unpublished core change.

Version note: the desktop Cargo package is `fatrocu` (edition 2024, MIT; see
`Cargo.toml` for the current version). The core is the sibling `fatrocu-cli`
package whose library is `fatrocu_core`. The server repository is separate and
is not bundled or started by the desktop.

## 2. Desktop structure

The desktop is a single binary crate (`src/main.rs`) with sibling modules:

| Module | Owns |
| --- | --- |
| `main.rs` | `App` state, page navigation, presentation and user decisions, per-import remote-transfer consent prompt, delete confirmation, settings form |
| `worker.rs` | Background `Job`/`Event` channel, `Snapshot`, and all long-running operations (reload, prepare/import, preview rendering, export, backup, connection check, update check/install) |
| `batch.rs` | Import batch orchestration and pause/cancel gates between files |
| `recovery.rs` | Single local-only import journal (`local-import.json`) and its lock; resume/discard of interrupted local batches |
| `assistant.rs` | Assistant page state, scoped request/period selection, local skills/history integration, folder-grant UI |
| `account.rs` | Optional ChatGPT browser sign-in session state |
| `matching.rs` | Reconciliation page state and read-only ledger comparison presentation |
| `inbox.rs` | Folder watching/import inbox and preview/reading-status UI |
| `language.rs` | TR/EN strings, language persistence, static `TURKISH` flag, localized disclosure |
| `design.rs` | Theme, spacing, typography, color tokens, card and primary button helpers, navigation |

Data flow:

1. The `App` owns UI state and holds a `std::sync::mpsc` sender/receiver pair
   for `worker::Job` and `worker::Event`.
2. UI callbacks send a `Job` (for example `Job::Import`, `Job::Approve`,
   `Job::Export`, `Job::Backup`, `Job::ConnectionCheck`, `Job::CheckUpdate`) and
   never perform blocking work themselves.
3. `worker` performs the operation through `fatrocu_core` (storage, extraction,
   OCR, inference, export, update, workspace) and returns an `Event` with a
   `Snapshot` or a result/error.
4. `App` polls events on each frame, updates its snapshot and status/error
   fields, and renders.

This mirrors the contract in [`docs/api-reference.md`](docs/api-reference.md):
`worker.rs` owns background jobs; `main.rs` owns presentation state and user
decisions; UI callbacks never perform model requests, source decoding, database
operations or file dialogs.

## 3. Shared core boundary

All business rules live in `fatrocu_core` and are shared with the CLI:

- **Documents and schema**: `model::{Document, Field, TaxRow, Profile, Template, DocumentKind, ReviewStatus}`;
  `schema_version` 1; fields carry `value`, `source` (optional normalized
  region) and `needs_review`; dates are `YYYY-MM-DD`; decimals are decimal
  strings (not binary floats); original-language legal names and identifiers are
  preserved. See `docs/schema.md` in the core repository at the pinned revision
  ([fatrocu-cli schema docs](https://github.com/Fatrocu/fatrocu-cli/blob/main/docs/schema.md);
  the local sibling checkout at `core-revision.txt` is authoritative for this build).
- **Storage**: SQLite `fatrocu.sqlite3` with tables `profiles`, `templates`,
  `settings`, `documents`; retained originals under `sources/`; `PRAGMA user_version`
  for schema version. `storage::default_data_dir` uses `FATROCU_DATA_DIR` or
  the platform local data directory (`org.Fatrocu.Fatrocu` via `directories`).
  Private destinations inside Git repositories are rejected. Writes are atomic
  (temp file + rename/persist). A source lock serializes import, deletion,
  backup and recovery across sessions.
- **Extraction and OCR**: deterministic parsers for UBL XML, structured
  HTML/tables, and labeled text/PDF; local OCR via Tesseract (Turkish) with an
  optional RapidOCR second read (`FATROCU_RAPID_DIR`); optional model-assisted
  extraction through a configured endpoint. Nothing is auto-approved and OCR
  evidence never manufactures values.
- **Inference**: `inference::Endpoint` (protocol, URL, model, credential
  environment-variable name). Loopback endpoints are local; any non-loopback
  endpoint is remote and requires disclosure + explicit per-transfer consent
  (`--allow-remote-document-transfer` / desktop "Send these documents"). Model
  requests disable redirects and HTTP proxies.
- **Approval, revision and export**: every edit/approval/reopen/delete requires
  the current `revision`; approved records must be reopened before editing;
  missing required values block approval unless individually acknowledged by
  field path (which keeps the value null and `needs_review`); only approved
  records are exported (XLSX/CSV/JSON, never overwriting an existing path; CSV
  neutralizes formula-like values).
- **Assistant and workspace**: bounded offline tools, optional planner,
  scoped history and skills in `assistant.sqlite3`, folder backup/read-only
  inventory in `folder-backups/` (SQLite up to 32 files/8 MiB, otherwise ZIP).
  The assistant cannot approve, export, post or send messages; skills are data
  and cannot execute code or browse the filesystem.
- **Updates**: stable GitHub Releases only; SHA-256 digest and publisher checks
  (Windows Authenticode with trusted publisher fingerprint; Linux minisign with
  trusted key); staged install with rollback; missing trust configuration
  refuses install. `fatrocu-updater` is built from the core and bundled by
  release packaging.

Desktop-specific state that is not part of the core record:

- `language` file (TR/EN preference) in the workspace root;
- `local-import.json` and `local-import.lock` (single local-only import journal);
- `assistant.sqlite3`, `folder-backups/`, `chatgpt-registration.sqlite3` and
  `updates/` under the workspace data directory.

## 4. Threading and resource model

- The UI runs on the `eframe` main thread.
- Background work is single-worker orchestration through channel messages;
  batches process files one at a time and check pause/cancel between files.
- The core's source lock and atomic file operations protect cross-process
  consistency (Desktop and CLI can share a workspace).
- Large files and previews are bounded by the core (for example, Inbox/OCR
  file limits and page ranges). Do not bypass those limits in UI code.
- Credentials are read from the named environment variable by the core at call
  time and are never persisted or rendered.

## 5. Data flow and privacy invariants

The following invariants are architectural requirements, not optional behavior:

1. **Local by default.** Originals, records, backups, assistant history and
   exports stay on the device. No telemetry upload is implemented; the telemetry
   preference is stored but collection/upload/purge are deferred and the UI says
   so.
2. **Consent before remote transfer.** A non-loopback endpoint shows the exact
   destination and model; the user must explicitly choose to send. Consent is
   per import/request and is not persisted in settings or the import journal.
   Redirects and HTTP proxies are disabled for model requests.
3. **Human approval.** Documents remain in `review` until a human approves
   them individually. Missing values stay null and flagged; approval requires
   correction or explicit per-field acknowledgement; acknowledgement never
   invents a value.
4. **No missing-value invention.** Unreadable/absent values are never computed
   from totals, neighboring rows or assumptions. OCR confidence/image quality
   is advisory and never authorizes approval or export.
5. **Role separation.** Approve/delete/reopen/export are explicit user actions;
   the assistant and planner cannot perform them. Draft messages and previews
   are local and not sent.
6. **Recoverability.** Interrupted local imports leave a journal; resume skips
   completed job IDs and rejects changed inputs; discard removes only the
   journal entry, never originals or saved records. Backups verify database
   integrity and source checksums, and restore requires a new directory.
7. **No repository data.** Storage, backup, restore and export destinations
   inside Git checkouts are rejected by the core. Workspace selection in the UI
   must preserve the same rule.

## 6. Build, packaging and release

- Local build: sibling `fatrocu-cli` checkout at `core-revision.txt`; commands in
  [`README.md`](README.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md).
- CI (`.github/workflows/checks.yml`): on pull requests and pushes to `codex/**`
  on Windows and Ubuntu 24.04 — core checkout at pin, `cargo fmt --check`,
  `cargo test --locked --all-targets`, `cargo clippy --locked --all-targets -- -D warnings`,
  plus Linux build and Xvfb native smoke test via `scripts/check-linux.sh`.
- OCR pilot (`.github/workflows/ocr-pilot.yml`): Windows and Linux synthetic OCR
  build/smoke package artifacts on selected branches and manual dispatch. It is
  not the release pipeline.
- `scripts/package-windows.ps1`: signs and packages Windows binaries with an
  Authenticode certificate, verifies the core pin and signature, and refuses to
  overwrite an existing archive. It requires publisher fingerprint confirmation.
- Linux archives require a detached minisign signature; the core's updater
  verifies publisher identity and digest. Trust-anchor configuration and signed
  production installation validation are tracked in the core release docs; this
  repository does not invent trust anchors.
- Check `README.md` and the release notes for the signing status of published
  downloads. Do not describe an unsigned build as signed or verified.

## 7. Extension points

- **Core features** are added in `fatrocu-cli` and consumed through `fatrocu_core`;
  then the pin is bumped here with a separate PR.
- **UI features** belong in the owning module and must use `language::tr` /
  `local_format!`, `design` helpers and the worker channel.
- **Templates** are data-driven and validated by the core; custom labels are
  data, not executable code.
- **Local OCR engines**: Tesseract (required dependency for image OCR) and
  optional RapidOCR second pass configured outside the repository via
  `FATROCU_RAPID_DIR`.
- **Model backend**: any OpenAI-compatible or Anthropic-compatible endpoint
  configured by the user. No model runtime is bundled with the desktop.

## 8. Known boundaries and non-goals

- The desktop does not implement accounting-software integrations, filing,
  e-invoice submission, messaging or bank/payment actions.
- Scanned multi-document PDFs and unsupported layouts are out of scope; the app
  instructs users to split or select a type, and never fabricates values.
- Multi-user or cloud sync is not implemented. The workspace is local; all
  records are unencrypted on disk (the user is told to keep backups private).
- Windows update controls are Windows-only; Linux has no bundled updater and
  verifies updates through the core CLI/minisign flow.
- Coverage percentages and arbitrary velocity metrics are not architectural
  goals. Correctness, privacy and reproducible verification are.
