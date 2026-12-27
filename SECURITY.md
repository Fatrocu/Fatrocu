# Security Policy

Fatrocu Desktop handles potentially sensitive financial documents and taxpayer
information. Security reports are treated seriously and handled privately.

## Supported versions

Security fixes are made on the latest published release line and on `main`
where practical. Older release lines and prereleases are superseded by newer
releases and do not receive fixes; see the releases page for the current
version line.

| Version | Supported |
| --- | --- |
| Latest published release line (see the releases page) | Yes |
| Superseded release lines and prereleases | No |

## Reporting a vulnerability

**Do not open a public issue, discussion, pull request or comment for a security
vulnerability.** Do not attach real documents, screenshots of private data,
credentials, API keys, tokens or database files.

Report privately using GitHub's private vulnerability reporting for this
repository:

1. Go to the repository's **Security** tab and choose **Report a vulnerability**
   (private vulnerability reporting is enabled for `Fatrocu/Fatrocu`), or use
   the repository security advisory link:
   `https://github.com/Fatrocu/Fatrocu/security/advisories/new`.
2. If private reporting is unavailable to you, contact the maintainer through a
   verified channel listed on their GitHub profile (`Nec0ti`) and ask for a
   private channel before sending details.

Please include, without real taxpayer data:

- A description of the issue and the affected version/commit and platform;
- Steps to reproduce, ideally with synthetic or sanitized data;
- Impact and any affected safety/privacy guarantee;
- Any suggested fix or mitigation.

Do not test against other people's data, workspaces or systems. Do not perform
denial-of-service testing, spam, or use real financial credentials.

## What to expect

- The maintainer will acknowledge the report as soon as practical and coordinate
  a fix and disclosure timeline with you.
- Please keep the report private until a fix or mitigation has been released
  and the advisory is published.
- Credit is given to reporters who wish to be named, unless you prefer to remain
  anonymous.

## Security and privacy guarantees in scope

These properties are intentional and reports that show they can be bypassed are
security issues. Do not weaken any of them in a change:

- **No silent document transfer.** Non-loopback inference requires the exact
  destination disclosure and explicit per-request consent. Model requests
  disable redirects and HTTP proxies. There is no automatic upload or telemetry
  upload.
- **Human approval.** Documents are never auto-approved. Missing values remain
  null and flagged; approval requires correction or explicit per-field
  acknowledgement; acknowledgement never invents values.
- **No guessing missing financial values.** Unreadable/absent data is not
  inferred from totals, context or other documents.
- **Revision checks.** Edits, approval, reopen and delete require the current
  revision; stale writes are rejected. Approved records must be reopened before
  editing.
- **Credentials.** Credentials are read from a named environment variable and
  are never persisted in settings, logs, UI output, backups or command-line
  arguments. The ChatGPT browser sign-in stores session secrets in memory only
  and never in workspace backups.
- **Local data and repository exclusion.** Retention, deletion, backup and
  restore must stay outside Git checkouts; backups verify database integrity
  and retained-source checksums; restore requires a new destination; private
  data must never be written into the repository.
- **Export restrictions.** Only approved records can be exported; outputs never
  overwrite an existing file; CSV neutralizes formula-like values; OCR evidence
  is stripped from approved JSON export.
- **Update verification.** Updates come only from published stable GitHub
  Releases and are verified by digest and publisher identity (Authenticode with
  a confirmed publisher fingerprint on Windows; minisign with a confirmed key on
  Linux). Missing or mismatched trust information must refuse installation, not
  install unchecked. Do not invent or commit trust anchors.
- **Assistant boundaries.** The assistant cannot approve, export, post or send
  messages; skills cannot execute code or browse the filesystem; folder access
  is granted once per taxpayer/folder and returns only a verified inventory.
- **Database safety.** A newer schema must be refused, not downgraded; upgrades
  must preserve records; deletion must not silently lose retained sources.
- **Private vulnerability reporting and no secrets in the repository.** Reports
  stay private; builds use read-only `contents` permissions in workflows; no
  secrets or private data are committed.

## Out of scope

- Issues that require the attacker to already have full control of the user's
  operating system or workspace files.
- Unsupported or prerelease versions that no longer receive fixes.
- Social engineering, physical access, or third-party provider account
  compromises.
- Missing hardening that does not violate a documented guarantee (please report
  it as a regular issue or technical debt if it is not sensitive).

## Dependency and supply-chain security

- `Cargo.lock` is committed and builds use `--locked`. Dependency updates are
  separate reviewed PRs.
- Do not add unnecessary dependencies or a second runtime/HTTP stack. See
  [`AGENTS.md`](AGENTS.md) §3.3.
- Release packaging and update verification must keep using the pinned
  publisher/signature checks. Do not bypass them for convenience.
- If you believe a dependency is compromised or has a critical advisory, report
  it privately using the channel above rather than opening a public issue with
  exploit details.
