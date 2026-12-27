---
title: Add `qrun status --watch`, a live table for a person at a terminal
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-26
raised-by: human
owner: loop-implementer
branch: 2026-12-26-status-watch-for-people
rejections: 0
blocked-by: 2026-12-24-gemini-cli-wait-and-status.md
---

## Problem

A person who wants to see the queue move runs `while true; do clear; date; qrun status; sleep 5; done`. It flickers, shows a
change late, and counts as a check each time: an agent that asks for the status meanwhile gets the "no change" line and never the table
(`docs/features/status.md`, "A repeated check").

The human asked for a live view on 2026-12-26 and agreed to this form: a flag of `status` and not a command `watch`, because an agent could take
`watch` for `wait`; for people only, because polling by agents is what qrun is there to end; and nothing more than the table.

## Acceptance criteria

- [ ] `docs/features/status.md` describes the flag, `docs/knowledge.md` has it under "In scope", and a decision record marked as made by the
      human gives the reasons above.
- [ ] At a terminal `qrun status --watch` shows the time and the table that `status` prints, and draws it again in place, without
      flicker, about once a second. It fits a window that is too small or changes its size.
- [ ] Ctrl-C ends it at once, with the last table and the cursor left on the screen as they should be, also after an error.
- [ ] If stdout is not a terminal, or `GEMINI_CLI` is `1`, it prints one line on stderr that points to `qrun wait ID`, and ends with
      the exit code of a usage error. The same with `--json`.
- [ ] It does not count as a previous call for "A repeated check": an agent that asks while somebody watches gets what it would get
      without that.
- [ ] It neither starts a daemon nor keeps an idle one alive. With no daemon it shows an empty queue; when one starts or is replaced it goes on.
- [ ] Watching costs next to nothing: the CPU time of a minute, for qrun and the daemon, is in the log. A benchmark may be running.
- [ ] `--help` says that it is for a person. The README's block for agents does not name it.
- [ ] No keys, no scrolling, no cancelling from the view.
- [ ] A test for each statement, with a pseudo-terminal where one is needed, named under "Works when".

## Notes

- `src/status_last.rs`; `docs/decisions/2026-12-24-status-repeat-check.md`; `docs/decisions/2026-12-24-gemini-cli-exceptions.md`;
  `docs/decisions/2026-12-24-daemon-ends-itself-when-idle.md`.
- `status` today may start the daemon. Whether the flag can ask without that is for the implementer to find out.

## Log

- 2026-12-26 (orchestrator): filed at the human's request.
