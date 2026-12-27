# Contributing to Fatrocu Desktop

Thank you for helping improve Fatrocu Desktop. This guide covers the practical workflow for humans and AI-assisted contributors. Agent-specific rules, including trust boundaries and the future external-orchestrator multi-agent model, are in [`AGENTS.md`](AGENTS.md). Architecture and security details are in [`ARCHITECTURE.md`](ARCHITECTURE.md) and [`SECURITY.md`](SECURITY.md).

By participating, you agree to follow the [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md). For security issues, do **not** open a public issue; follow [`SECURITY.md`](SECURITY.md).

## Before you start

- Search existing issues and pull requests first. If an issue already describes the problem, add evidence there instead of opening a duplicate.
- For anything larger than a trivial fix or an explicitly maintainer-requested direct change, open a focused issue (use the issue forms) so scope and acceptance criteria are agreed before implementation. Note the request in the PR when no issue exists.
- Do not include real invoices, receipts, Z reports, taxpayer names, tax IDs (VKN/TCKN), credentials, tokens, raw telemetry or personal information in issues, pull requests, commits, screenshots, logs or test fixtures. Use synthetic or irreversibly sanitized data only.

## Repository layout and core dependency

This repository contains the **Desktop** application only. It is a Rust (`eframe`/`egui`) frontend over the shared core owned by [`Fatrocu/fatrocu-cli`](https://github.com/Fatrocu/fatrocu-cli).

- [`core-revision.txt`](core-revision.txt) is the sole source of truth for the pinned core revision. Do not hard-code its value in documentation, examples or issue text; read the file.
- `Cargo.toml` references the core as `fatrocu-cli = { path = "../fatrocu-cli" }`.
- CI and packaging scripts check out `fatrocu-cli` at the pinned revision.

To build locally, create two sibling checkouts with the exact pinned core.

POSIX shell:

```sh
git clone https://github.com/Fatrocu/Fatrocu.git
git clone https://github.com/Fatrocu/fatrocu-cli.git
git -C fatrocu-cli checkout "$(cat Fatrocu/core-revision.txt)"
```

Windows PowerShell:

```powershell
git clone https://github.com/Fatrocu/Fatrocu.git
git clone https://github.com/Fatrocu/fatrocu-cli.git
git -C fatrocu-cli checkout (Get-Content Fatrocu/core-revision.txt -Raw).Trim()
```

Core behavior changes belong in `fatrocu-cli`, not here. Authorized backend work may require separate, coordinated changes in `Fatrocu/fatrocu-cli`: open and verify the core change in its own repository, branch and PR there, then update `core-revision.txt` and `Cargo.lock` in a separate Desktop PR once the core revision is approved. Never commit sibling-repository changes from this checkout.

## Development workflow

1. **Investigate and reproduce** the problem, or justify the improvement with a user/maintainer problem statement. For bugs, reproduce with synthetic data.
2. **Open or confirm an issue**. One issue per problem; add expected and actual behavior and (for internally generated engineering tasks) acceptance criteria. A bug report needs reproduction steps, environment and sanitized evidence. Trivial or explicitly maintainer-requested direct changes may proceed without a new issue; record the request in the PR.
3. **Claim ownership** by commenting on the issue (or, for agent work, through the external orchestrator's ownership record). Do not work the same issue in parallel without agreement.
4. **Create a branch from an up-to-date `main`** in a dedicated worktree. Never commit directly to `main`.
   - Branch names: `feat/<topic>`, `fix/<topic>`, `docs/<topic>`, `chore/<topic>`, `release/<version>`, or `agent/<role>/<issue>-<topic>`.
   - Use lowercase ASCII kebab-case; include the issue number when available.
5. **Implement a focused change**. Avoid unrelated refactoring, formatting churn and speculative abstractions. Keep the diff reviewable.
6. **Add tests**. Every bug fix needs a regression test that fails before and passes after the fix wherever technically feasible. If an automated test is impractical (for example a native GUI behavior on a platform unavailable in CI), explain why in the PR and describe the manual verification. Use synthetic fixtures created in temporary directories, never real workspace data.
7. **Update documentation** if behavior, configuration, storage, compatibility or user-visible text changed. Keep English and Turkish UI strings in sync.
8. **Run the quality gates** (below) and record the actual commands and results.
9. **Open a pull request** using the template, linked to the issue. Use `Closes #N` only if the PR fully resolves the issue; otherwise use `Refs #N` or `Part of #N`.
10. **Request independent engineering review** from a different person or agent who did not author the change. Authors do not approve their own work.
11. **Resolve findings and confirm CI** is green. Do not bypass, disable or re-run-until-green a failing required check.
12. **Merge only when** applicable checks pass, independent engineering review is complete, blocking review threads are resolved, and any required maintainer approval (see [`AGENTS.md` §7](AGENTS.md#7-maintainer-approval-required)) has been obtained. Before merge, the branch must be appropriately up to date with `main`.
13. **Verify `main`** after merge and report any failure promptly.

## Commits and attribution

Use Conventional Commits prospectively for new commits: `type(scope): concise imperative summary`

Types: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`, `revert`, `security`. Example scopes: `ui`, `worker`, `storage`, `assistant`, `reconciliation`, `inbox`, `language`, `updater`, `ci`, `docs`, `release`, `governance`.

- Imperative mood, no trailing period, concise subject. Explain **why** in the body and reference issues. Existing history is not required to conform retroactively.
- Use accurate attribution for genuine contributions. Verified-human co-authorship may use the maintainer's verified GitHub identity. For genuine Codex contributions, use exactly `Co-authored-by: codex <codex@openai.com>`. Do not automatically attribute DeepSeek or Pi-generated work to Codex, and never fabricate co-author identities or email addresses.
- Do not add co-author trailers to issues.
- **Disclose material AI assistance** in the PR description (tool/model and what it did) when an AI agent or assistant materially contributed. Do not invent an AI co-author identity.
- Do not commit secrets, private data, build artifacts, databases or generated executables. `*.exe`, `*.dll`, `*.zip`, `*.msi`, `*.gguf`, `.env`, `/private-data/` and `/benchmark-results/` are ignored and must stay out of Git.

## Quality gates

Run from the repository root with the pinned sibling core available:

```text
cargo fmt --check
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
```

(Optional interactive launch after building: `cargo run --locked`. Use a temporary `FATROCU_DATA_DIR` outside Git for trials.)

Linux native smoke test (what CI runs on Ubuntu; requires Xvfb, xauth, xdotool and a Mesa Vulkan driver):

```text
xvfb-run -a -s "-screen 0 1440x900x24" bash scripts/check-linux.sh target/debug/fatrocu
```

Platform and optional-tool facts:

- `cargo fmt --check`, tests, clippy and build run on Windows and Ubuntu in CI (`.github/workflows/checks.yml`). The Linux job also installs X11/Vulkan dependencies and runs the Xvfb smoke test.
- The Windows/Linux OCR pilot (`.github/workflows/ocr-pilot.yml`) is optional and CI-only; it is not required for every PR.
- PDF previews and scanned PDFs need Poppler (`pdftoppm`) on `PATH`; optional `pdftotext` adds word coordinates. Local image OCR needs Tesseract with Turkish (`tur`) language data. Optional second-read OCR needs an isolated RapidOCR runtime configured with `FATROCU_RAPID_DIR` (not part of this repository).
- NixOS users can use `nix-shell` for native libraries, Tesseract and Poppler.

If a gate cannot run in your environment, state exactly which command was not run and why. Do not report an unavailable check as passed. Do not invent benchmark results: the private extraction accuracy gate belongs to the core/workspace workflow and is not runnable from this repository alone.

## Pull request expectations

- Keep one logical change per PR; link the issue and describe verification.
- Include a regression test for every bug fix, or explain why an automated test is impractical.
- Disclose security/privacy impact, compatibility/migration impact and AI assistance.
- Do not add arbitrary metrics or coverage gates without justification.
- Your PR must not weaken consent, human approval, revision checks, data-loss protections or publisher verification. See [`AGENTS.md` §2](AGENTS.md#2-non-negotiable-guarantees).

## Review identity and formal approvals

Independent engineering review is distinct from a formal GitHub approval (details in [`AGENTS.md` §5.3](AGENTS.md#53-review-and-github-identity)).

- A reviewer records the reviewed commit SHA, findings and outcome in the PR or handoff. Material changes after review require renewed review.
- Reviewers using the same authenticated GitHub identity cannot provide independent GitHub approvals for their own PRs. When formal GitHub approvals are required, they must come from an eligible identity.
- Never fabricate approval, impersonate a reviewer, falsely claim human verification or bypass GitHub review requirements.

## Enforcement status

Some rules are technically enforced by CI or GitHub, and others are documented process requirements. At the last governance audit, `main` had no branch protection or rulesets, secret scanning and push protection were disabled, and CI ran on pull requests and `push` to `codex/**` only. Verify current settings instead of assuming enforcement; contributors must not change repository settings. The detailed split is in [`AGENTS.md` §9](AGENTS.md#9-enforcement-status).

## Maintainer approval required

Obtain explicit maintainer approval before destructive operations, breaking changes, on-disk format or database migrations, major architectural decisions, licensing changes, credential/signing/trust-anchor changes, production releases, repository settings/branch protection/permissions changes, or launching autonomy. The full list is in [`AGENTS.md` §7](AGENTS.md#7-maintainer-approval-required).

## Reviewing and merging

- Reviewers check correctness, scope, tests, privacy/security, compatibility, localization and maintainability.
- Authors must not approve their own PRs. They may not dismiss required reviews or bypass failed checks.
- Only the maintainer or an explicitly delegated orchestrator may merge. If a required check is flaky or blocked, escalate rather than disable it.

## Reporting problems

- Bugs, features, technical debt and performance work: use the issue forms under `.github/ISSUE_TEMPLATE/` (blank issues are also enabled for maintainers and quick notes).
- Security vulnerabilities: report privately as described in [`SECURITY.md`](SECURITY.md).
- Conduct concerns: see [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).
