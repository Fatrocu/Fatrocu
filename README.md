# Fatrocu Desktop

Review invoices, receipts, fuel slips and Z reports beside their originals. Watch one local folder per taxpayer, correct the suggested fields, and export only the records you approve.

[Download 3.1.2](https://github.com/Fatrocu/Fatrocu/releases/tag/3.1.2) · [Desktop guide](https://fatrocu.github.io/fatrocu-docs/desktop/) · [Watch the 18-second demo](https://github.com/Fatrocu/Fatrocu/releases/download/3.1.0/Fatrocu-3.1.mp4) · [Release notes](docs/releases/3.1.2.md)

[![A synthetic coffee receipt with the editable totals and tax breakdown in Fatrocu Desktop](https://fatrocu.github.io/fatrocu-docs/media/desktop.webp)](https://github.com/Fatrocu/Fatrocu/releases/download/3.1.0/Fatrocu-3.1.mp4)

## Recover an interrupted import

Local OCR and parser batches save a private queue in the workspace after fingerprinting the selected files. If the app closes mid-batch, check the taxpayer and pending files on restart. **Resume** skips saved job IDs and rejects changed inputs. **Discard pending** removes the journal without deleting originals or saved records. Model-assisted imports require a new manual request. Keep the source files in place and avoid modifying the workspace with another process during import.

Backups contain saved records and their retained originals. They exclude unfinished imports. Restore a trusted backup with `fatrocu-cli restore BACKUP NEW_DIRECTORY` and inspect the restored workspace before switching. The destination must be new.

## Assistant

Start offline or select **Continue with ChatGPT** to sign in via the browser. Choose chat or model-assisted checks and authorize each online request. Keep client information out of prompts. The last chat exchange can be included explicitly. Scoped history and named checks live locally in SQLite.

Use **Skills** to save a supported task as a shortcut. **Back up and inspect folder** is built in. Select one taxpayer and grant a single folder once. The assistant only gets a verified inventory after local SQLite or ZIP backup. Skills cannot execute code or browse the filesystem. See [storage and privacy](docs/releases/3.1.1.md).

Open **Asistan / Assistant**. Select taxpayers and a month, then check Z report gaps and unreadable receipts. Allow drafts to generate a separate editable request per taxpayer. Select a source to review the original. Copy edits before changing the task or data.

For ledger checks, load a CSV under Reconciliation and attach it to a task for its owner only. For an approved-only preview, choose Prepare import and grant preview permission.

Offline matching recognizes supported Turkish and English phrases. The selected profiles and month define scope. Check undated documents separately. Optional model planning sends the task text and permitted tool names to the configured endpoint. Keep sensitive details out of the prompt. The assistant cannot approve, export, post or send messages. Verify each suggestion.

## Monthly checks

The app starts in Turkish. Switch between **TR** and **EN** at the top right. The preference is saved locally for this workspace. On Documents, select a taxpayer and template, then open Reading options for OCR and model settings.

**Mutabakat / Reconciliation** compares saved records for the taxpayer selected on Documents. Choose a month (YYYY-MM). Open or drop a single UTF-8 ledger CSV in this tab for a read-only comparison. The file stays on your device. Disconnect removes it from the comparison. The mapping preview shows recognized columns.

Use one row per document, with the taxpayer ID on every row. See [CSV columns and examples](https://github.com/Fatrocu/fatrocu-cli/blob/3.1.0/README.md#reconcile-a-month). This is a normalized ledger format, not a connection to accounting software. A per-tax-line export must be grouped first.

Check both sources for potential duplicates, amount differences or taxpayer mismatches. Verify the device serial and number on each Z report before relying on possible gaps. Counters can restart. Missing or unreadable fields can prevent matching. Undated documents are outside the month filter.

**Draft message** suggests a request for missing copies or possible Z gaps. Edit and copy it before changing taxpayer, month or ledger. Drafts are temporary. The application never sends these messages or changes the source ledger.

## Choose your download

| System | First run |
| --- | --- |
| Windows x86_64 | Extract the whole ZIP. Run **Fatrocu.cmd** to select both included OCR engines. |
| Linux x86_64 | Extract the tarball. Run **./fatrocu**. Install the [local OCR dependencies](#linux) separately. |

This unsigned package uses the same Rust core as [Fatrocu CLI](https://github.com/Fatrocu/fatrocu-cli). Start with the [synthetic examples](https://fatrocu.github.io/fatrocu-docs/inbox/). Real-data accuracy validation remains pending.

## Try a receipt

1. In Settings create a test taxpayer, then choose that profile on Upload.
2. Leave **Local OCR drafts** on. Select Auto. Start with a single-page synthetic PNG or JPEG. Local image import does not require an endpoint.
3. In Inbox use **Read text** for a temporary preview or **Import** to retain a draft. A duplicate file for the same profile is refused. The batch summary is independent of approvals.
4. Compare each proposed value with the original. Check the second-read status, correct disagreements by hand, and verify the printed date and total. Below 85, the image warning leaves the editable draft blank. Review the original VAT breakdown even if the aggregate is legible.
5. Save corrections and resume later or approve that individual document. Export only approved records. A failed approval leaves the current revision available for correction.

The pilot workflow builds the exact core pin, checks downloaded engine files by SHA-256 and exercises a synthetic receipt and Z report in a temporary workspace. It tests first and second readings, reload, duplicates, approval guards and three exports, then opens the native window. It does not simulate a human clicking every control or validate an import to third-party accounting software.

## Mixed documents

Under Documents choose **Auto**. Drop UBL Invoice XML or invoice PDFs for local review. Scans use the first page. Choose multiple images or single-page PDFs for one taxpayer. Review finished drafts while the next file runs. Pause and cancel apply between files. Recover unfinished local work at restart.

If detection fails, check **Import errors** and retry just that file with a better photo or select the type manually. Review shows the detected type, printed line and engine score when available. The score describes the original reading, even after an edit. Inspect conflicts and enter individual VAT rows from the source.

For an optional vision model, choose the type manually and turn off **Local OCR drafts**. Check the configured endpoint and transfer disclosure before proceeding. Local OCR does not send images to a model automatically.

## Linux

Use a recent Rust toolchain with Wayland or X11 (including `libxkbcommon-x11-0` on Ubuntu), a Vulkan driver, and an XDG portal for file selection. For local image OCR install Tesseract with Turkish language data. For selective region checks, follow the [core runtime instructions](https://github.com/Fatrocu/fatrocu-cli#readme) and set `FATROCU_RAPID_DIR` before starting the app. Without that runtime the app reports Tesseract-only mode. No Windows updater runs on Linux.

On NixOS, `nix-shell` in the desktop checkout supplies the native libraries, Tesseract, Poppler and build tools. Use a directory outside Git for the Inbox and data. Set `FATROCU_DATA_DIR` to a fresh directory for an isolated trial.

## Build

Keep Fatrocu and fatrocu-cli as sibling checkouts. Use the exact core revision in core-revision.txt. Then run

```text
cargo build --locked
cargo run --locked
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
```

PDF rendering requires Poppler pdftoppm on PATH; PDF text extraction is built into the Rust core. Optional pdftotext adds exact source-word coordinates. PNG/JPEG previews require no helper. The learning example in the parent workspace uses the same pinned eframe version and interaction APIs.

**Windows — missing pdftoppm.** Install Poppler separately if you need PDF previews or imports that render pages for OCR or model extraction. Add the folder containing pdftoppm.exe to your user PATH. Open a new PowerShell window and run `pdftoppm -v` to verify that Windows can find it. Restart Fatrocu and retry. Reading embedded PDF text alone does not require this tool.

For local inference, start your preferred OpenAI-compatible provider separately. In Settings, enter its loopback URL (for example `http://127.0.0.1:8080/v1`) and exact model ID. Clear any unused credential variable, save and check the saved endpoint. The check queries `/models`. Image input requires a vision model. Existing settings and model files are untouched.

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

## Updates

Use the release page for manual downloads. Desktop update controls are Windows-only. The OCR pilot skips automatic checks when launched with Fatrocu.cmd. Back up your data before testing a new version.

## Local Inbox preview
On Upload, select a taxpayer and choose **Watch local folder**. While the application is open, the watcher checks top-level file names, timestamps and sizes every five seconds. Changes trigger a local scan. Labels indicate file history and possible visual similarity only. Use Stop watching to end monitoring. Check the selected taxpayer and template before importing any supported source. Inbox does not add extraction templates for unsupported documents. Standard remote consent and human approval still apply.

Inbox also shows an advisory quality score for PNG and JPEG files. **Read text** opens a temporary preview on a background thread. Install Tesseract with Turkish language data on PATH for images and Poppler for scanned PDFs. PDFs with embedded text can be read directly. The preview shows suggested dates, document numbers, amounts and VAT alongside the matching text line. A straightened preview uses a temporary image. Check the original before using any value. This feature does not write fields or approve records.
