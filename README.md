# Fatrocu Desktop 3.1

Native Windows and Linux Rust application using egui/eframe 0.37. Document extraction, validation, taxpayer direction, storage, approval and exports are owned by the shared fatrocu_core library in the sibling fatrocu-cli repository. There is no Tauri, web frontend or dependency on a CLI installed on PATH.

## Local OCR pilot

On Windows x64, extract the complete test archive to a local directory outside Git. Run **Fatrocu.cmd**. This selects the bundled Turkish Tesseract data and Latin RapidOCR model for this process, and skips the startup update check. This archive is an unsigned pilot. It does not include the optional model server, Poppler or updater.

On Linux, follow the build instructions below and start `fatrocu`. Both platforms use the same review flow.

1. In Settings create a test taxpayer, then choose that profile on Upload.
2. Leave **Local OCR drafts** on. Choose OKC and either Receipt or Z report. Start with a single-page synthetic PNG or JPEG. Local image import does not require an endpoint.
3. In Inbox use **Read text** for a temporary preview or **Import** to retain a draft. A duplicate file for the same profile is refused. The batch summary is independent of approvals.
4. Compare each proposed value with the original. Check the second-read status, correct disagreements by hand, and verify the printed date and total. Below 85, the image warning leaves the editable draft blank. Review the original VAT breakdown even if the aggregate is legible.
5. Save corrections and resume later or approve that individual document. Export only approved records. A failed approval leaves the current revision available for correction.

The pilot workflow builds the exact core pin, checks downloaded engine files by SHA-256 and exercises a synthetic receipt and Z report in a temporary workspace. It tests first and second readings, reload, duplicates, approval guards and three exports, then opens the native window. It does not simulate a human clicking every control or validate an import to third-party accounting software.

## Linux

Use a recent Rust toolchain with Wayland or X11 (including `libxkbcommon-x11-0` on Ubuntu), a Vulkan driver, and an XDG portal for file selection. For local image OCR install Tesseract with Turkish language data. For selective region checks, follow the [core runtime instructions](https://github.com/Fatrocu/fatrocu-cli#readme) and set `FATROCU_RAPID_DIR` before starting the app. Without that runtime the app reports Tesseract-only mode. No Windows updater or companion process runs on Linux.

On NixOS, `nix-shell` in the desktop checkout supplies the native libraries, Tesseract, Poppler and build tools. Use a directory outside Git for the Inbox and data. Set `FATROCU_DATA_DIR` to a fresh directory for an isolated trial.

## Build

Keep Fatrocu and fatrocu-cli as sibling checkouts. Use the exact core revision in core-revision.txt. The optional Windows companion uses server-revision.txt. Then run

```text
cargo build --locked
cargo run --locked
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
```

PDF rendering requires Poppler pdftoppm on PATH; PDF text extraction is built into the Rust core. Optional pdftotext adds exact source-word coordinates. PNG/JPEG previews require no helper. The learning example in the parent workspace uses the same pinned eframe version and interaction APIs.

On Windows, for integrated model management, build fatrocu-server.exe and place it next to fatrocu.exe. The signed production package also includes fatrocu-updater.exe built from fatrocu-cli. The desktop directly links the core; the CLI executable is unnecessary. Local model setup downloads the runtime, default Qwen model and visual projector outside the installation. The model starts with loopback access only. Advanced models and hosting are available through the server terminal onboarding.

## Workflow

1. Settings / About: create a taxpayer with legal name and VKN/TCKN, then choose it on Upload.
2. Choose e-Archive or OKC, select Z report/UTTS for OKC, and choose the tax merge preference.
3. Drop multiple documents or choose files. Model work, parsing, database operations, file dialogs, image decoding and network calls run on a background worker.
4. Review the actual source on the left and editable fields/original tax rows on the right. Select a field to highlight its extracted region. No highlight is fabricated when evidence is unavailable. PDF pages can be navigated.
5. Correct extracted values, resolve review issues or individually acknowledge missing source values, then approve that document. Nothing is automatically approved.
6. Approved: select records, export to Excel/CSV/JSON, send a record back to review, or delete its retained original and record after the application's confirmation.

Source legal names remain in their original language. Unreadable fields remain blank/null with needs_review; missing numbers and taxes are never guessed. e-Archive direction follows the active taxpayer match. OKC displays Z number, and only UTTS requires a plate. Original rows survive changing the merge setting.

Settings also expose export defaults, custom templates, local/remote model connections, connection checks, backups and version checks. Credentials are read from a named environment variable, never saved in settings. Non-loopback inference shows the exact external destination and requires the user to choose Send these documents before transmission. Redirects cannot silently transfer a document to another endpoint.

Originals and records live in application data until deletion. FATROCU_DATA_DIR can select a separate workspace outside Git; the CLI uses the same format. Backups create a fresh directory with SQLite plus retained sources.

Telemetry preference defaults to enabled, but package contents and purge behavior remain undecided. Collection, upload and purge are deferred; the UI says so explicitly.

## Releases and current gates

Startup release checks are asynchronous; Settings / About provides Check for updates. Stable releases come from Fatrocu/Fatrocu on GitHub. Release notes and version are shown before the user chooses Update. The helper verifies GitHub's SHA-256 digest and the independently confirmed publisher certificate, stages files, closes the desktop, installs with rollback and relaunches. User data stays outside the replaceable installation. The project publisher identity and signed installation validation remain pending; missing trust causes a safe refusal. See the core repository's docs/releases.md for the portable ZIP contract.

Windows native UI validation exercised Upload, source/field review, correction, individual approval, Approved actions and a JSON export using isolated synthetic data. Core tests cover all three output formats. Real Standard model installation and local API connectivity were also exercised. **Extraction benchmark: NOT RUN (dataset pending)**. No feature PR opens until both private template gates pass, and no PR is merged.

## Local Inbox preview
On Upload, select a taxpayer and choose **Watch local folder**. While the application is open, the watcher checks top-level file names, timestamps and sizes every five seconds. Changes trigger a local scan. Labels indicate file history and possible visual similarity only. Use Stop watching to end monitoring. Check the selected taxpayer and template before importing any supported source. Inbox does not add extraction templates for unsupported documents. Standard remote consent and human approval still apply.

Inbox also shows an advisory quality score for PNG and JPEG files. **Read text** opens a temporary preview on a background thread. Install Tesseract with Turkish language data on PATH for images and Poppler for scanned PDFs. PDFs with embedded text can be read directly. The preview shows suggested dates, document numbers, amounts and VAT alongside the matching text line. A straightened preview uses a temporary image. Check the original before using any value. This feature does not write fields or approve records.
