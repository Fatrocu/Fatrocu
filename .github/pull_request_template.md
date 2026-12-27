## Linked issue

Closes #<!-- use Closes #N only when this PR fully resolves the issue; otherwise Refs #N / Part of #N. If no issue exists, state the maintainer request or why a direct change is appropriate. -->

## Problem and motivation

<!-- What user or maintainer problem does this solve? Include reproduction/evidence for bugs. Why does it belong in Fatrocu Desktop rather than fatrocu-cli? -->

## Implementation

<!-- Focused summary and files/modules touched. For coordinated core changes, link the core repo PR and note the core revision consumed from core-revision.txt. -->

## Alternatives considered

<!-- Optional for straightforward fixes. -->

## Verification and test results

<!--
List commands actually run and their results. Include a regression test for bug fixes, or explain why automated testing is impractical and describe manual verification. Do not report an unavailable check as passed. Do not paste real document data, taxpayer IDs or logs with secrets.
-->

- Commands run / results:
- Not run or not applicable (with reason):

## Security, privacy and compatibility

<!--
Briefly state whether this touches consent, remote transfer, approval/revision guards, credentials, local storage, exports, assistant permissions, backup/restore, update verification, the shared workspace format or public behavior. If none, say so. Confirm no real taxpayer/financial data, credentials, tokens or raw telemetry appear in the diff, tests, logs or PR.
-->

- Notes:

## AI assistance disclosure

<!-- Required when an AI agent or assistant materially contributed. Do not invent AI co-author identities or fabricate co-author emails. -->

- AI assistance used (tool/model and what it did):
- Human/author verification and responsibility:

## Review checklist

Check only applicable items; explain any skipped item above.

- [ ] Scoped, focused diff; no unrelated churn or speculative abstractions
- [ ] Regression test added for bug fixes (or impractical; reason recorded)
- [ ] Tests use synthetic/sanitized data only; no secrets or private data
- [ ] Safety, consent, human-approval, missing-value and privacy guarantees preserved (or impact documented above)
- [ ] Compatibility/migration impact documented; core pin updated separately if changed
- [ ] Documentation and TR/EN UI strings updated where behavior changed
- [ ] Independent engineering review by a different agent/human is recorded with reviewed commit SHA and outcome (author did not approve own PR)
- [ ] Conventional Commit message, accurate attribution, and maintainer approval obtained for any section-7 change
