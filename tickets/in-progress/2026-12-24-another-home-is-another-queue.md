---
title: Keep one queue for a user when a command has another HOME
status: in-progress
milestone: 2. Hardened
priority: P1
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-another-home-is-another-queue
rejections: 1
---

## Problem

Without `QRUN_HOME`, qrun finds its queue through `HOME` (`home` in `src/config.rs`). A command with another
`HOME`, such as one in a test script that sets it to a temporary folder, or of an agent with a home of its own,
starts a second daemon with a second `heavy`. Its jobs run beside those of everybody else, and both
reports look normal. `docs/goals.md` lists overlap past the limit under "Must never happen", and
`docs/features/daemon.md` promises one daemon for each `QRUN_HOME` without a word about `HOME`.

It takes an unusual caller, but nothing tells anyone that it happened.

To see it, in an empty folder, with `QRUN_HOME` not set and `qrun` a copy of the release build:

```
mkdir a b
HOME=$PWD/a ./qrun run -- sh -c 'date; sleep 3; date' &
HOME=$PWD/b ./qrun run -- sh -c 'date; sleep 3; date'; wait
```

Both print the same times. Afterwards stop the two daemons: the process id is in
`{a,b}/.local/state/qrun/pueue.pid`, the launchd label in `launchd.plist` beside it.

Evidence: `docs/research/2026-12-24-what-names-the-queue.md`, part 1.

## Acceptance criteria

- [ ] It is decided, by the procedure in `docs/decisions/README.md`, what names the queue when `QRUN_HOME` is not
      set, and recorded.
- [ ] Two commands of one user with different `HOME`s and no `QRUN_HOME` do not run two jobs of a group with
      limit 1 at once. If the decision is to allow it, the command says on stderr that it uses another queue.
- [ ] `docs/features/daemon.md`, `docs/architecture.md` ("Where data lives") and the README say what names the queue.
- [ ] A test shows it without touching the queue of the user who runs the tests.

## Notes

- Proposed: take the folder from the user database (`getpwuid`), and `HOME` only where the user has no entry
  there. `QRUN_HOME` stays the way to a queue of one's own.
- Consider: whoever sets `HOME` to keep a trial apart then lands in the real queue; a sandbox may allow
  writing only below its own `HOME`; the config file and the logs may follow `HOME` or not; and an older
  qrun beside the new one still goes by `HOME` (`docs/architecture.md`, "Two versions at once").
- The test cannot use the real folder of the user. A function that is given `HOME` and the entry of the user
  database can be unit-tested.

## Log

- 2026-12-24: filed from the research turn on job queues.
- 2026-12-24 (orchestrator): area `queue` instead of `daemon`: it changes how a command finds and reaches the queue.
