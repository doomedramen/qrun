---
title: No script or test of the project can end the user's login session
status: in-progress
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-30
raised-by: human
owner: loop-implementer
branch: 2026-12-30-no-script-can-log-the-user-out
rejections: 0
---

## Problem

`launchctl bootout gui/UID/LABEL` unloads one service. With an empty `LABEL` it unloads the whole domain: macOS ends the login session, with every
app, every agent and the shared queue. A trial script of an agent did that on 2026-12-30 at 11:35, and probably on 2026-12-24 and 2026-12-27.

`scripts/overlap-demo.sh` and `scripts/release` had the same hole: they took the label out of a file with `sed` and used it unchecked. Both now unload only a label
`dev.qrun.daemon.HEX`, and `.loop/local.md` has the rule. Nothing yet keeps the next script from the same mistake.

## Acceptance criteria

- [ ] A test runs the clean-up of `scripts/overlap-demo.sh` and of `scripts/release` with a `launchctl` of its own first on `PATH`, which only records its calls: with an empty label, no label, `dev.qrun.daemon.` and a foreign label
      nothing is called; with a full label both domains are. It fails with the old lines put back. It never reaches the real `launchctl`.
- [ ] A test fails when a file in `scripts/`, `tests/`, `docs/` or `.github/` calls `launchctl bootout` without the check, or the log says why that cannot be told reliably.
- [ ] `unload` in `src/launch.rs` and `unload_jobs` in `tests/integration.rs` refuse a target that does not end with a label of qrun. Today the label is computed and cannot be empty; the check holds when somebody changes that.
- [ ] It is looked up which other commands in the repository could reach more than their own service or process when a variable is empty (`kill`, `rm -r`, `launchctl kickstart`), and what was found is mended or named here.

## Log

- 2026-12-30: filed on the human's word. The two scripts were mended at once on `main` by the orchestrator, without a review: tried with sh, bash and dash and a `launchctl` that only records, five labels each. The reviewer of this ticket looks at that commit too.
