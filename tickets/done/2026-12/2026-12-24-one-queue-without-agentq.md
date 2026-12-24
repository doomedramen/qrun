---
title: Queue this project's heavy commands in qrun alone, without agentq
status: done
milestone: 2. Hardened
priority: P1
area: tests
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-one-queue-without-agentq
rejections: 0
---

## Problem

The human wants every project on this machine to use qrun in place of agentq and pueue
now that milestone 1 is signed off. `scripts/q` still runs the built qrun inside agentq's
queue as long as an `agentq` is on `PATH`.

From the switch on, `agentq` on this machine is a short stand-in that calls the installed
`qrun`, so that old branches and running agents of other projects end up in the same
queue. With it, today's `scripts/q` would queue a qrun job that queues a second job in the
same group of the same daemon: it would wait for itself for ever
([known fault](2026-12-24-job-that-calls-qrun-hangs.md)).

The first decision foresaw this end state: "the outer queue goes, and the built and the
installed `qrun` share one daemon"
([dogfood the queue](../../docs/decisions/2026-12-24-dogfood-the-queue.md)).

## Acceptance criteria

- [x] `scripts/q run ARGS...` runs `QRUN run ARGS...` directly. It never looks for or
      starts `agentq`, also when one is on `PATH`.
- [x] Which qrun it uses stays as it is: the one built from `main` when it works, else, or
      with `QRUN_DOGFOOD=0`, the `qrun` on `PATH`. With neither: one line on stderr that
      does not name agentq, exit 125.
- [x] `tests/q.rs` shows both, with a stand-in `agentq` on `PATH` that must not be called.
      The tests of the nested case are gone.
- [x] `.loop/config.toml`: `queue = "qrun"`, and the comments beside `queue` and `prefix`
      name qrun. The prefix itself stays.
- [x] "Dogfooding" in `docs/architecture.md` and the first and third rule in
      `.loop/local.md` describe one queue: a job is cancelled with the built
      `qrun cancel ID` and the id that `run` printed.
- [x] `.loop/local.md` also says that this one daemon serves every project on the machine:
      no agent stops it, restarts it or tries things out on it. A trial gets a `QRUN_HOME`
      of its own.
- [x] `rg agentq scripts .loop docs/architecture.md` finds nothing.

## Notes

- This is merged at the moment the other projects switch, not before: until then their
  jobs are in agentq's queue. The orchestrator says when.
- Until then, queue this ticket's own test runs with the wrapper of the main checkout, not
  with the one in the worktree.
- `2026-12-24-dogfood-the-queue.md` is a decision record and stays as it was written.

## Log

- 2026-12-24: filed by the orchestrator, from the human's request to move all projects to
  qrun.
- 2026-12-24: worked by an implementer. `scripts/q` lost its agentq branch and runs the qrun it
  picked directly. `tests/q.rs`: every test has an `agentq` on `PATH` that leaves a file when it
  is started, and fails if that file is there; the two tests of the nested case are gone.
  `.loop/config.toml`, `.loop/local.md` and "Dogfooding" in `docs/architecture.md` describe one
  queue. Evidence, from the worktree:
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: pass.
  - `cargo test` through the wrapper of the main checkout: exit 0, 80 integration tests and the
    4 of `tests/q.rs` pass. An earlier run at 16:11 had 4 failures in `tests/integration.rs`: a
    clean-up script of the coordinator unloaded the launchd jobs of test daemons while it ran
    (the coordinator said so). That run is not used as evidence, and the suite was repeated once.
  - `cargo test --test q` with the `scripts/q` of `main`: exit 101, 3 of 4 fail, as they should.
  - Tried for real with a `QRUN_HOME` of its own and the real `agentq` on `PATH`:
    `scripts/q run -g heavy -- sh -c 'echo trial; exit 3'` printed qrun's report only, exit 3
    (`sh -x` shows the direct `exec` of the built qrun). With `QRUN_DOGFOOD=0` and no `qrun` on
    `PATH`: the one line, exit 125. The trial daemon was stopped.
  - `rg agentq scripts .loop docs/architecture.md`: nothing.
  - For the merge: no `qrun` is on `PATH` on this machine yet, so until one is installed there is
    no fallback when the built one does not work.
- 2026-12-24: closed by the merger. The loop queues its heavy commands in qrun alone, through `scripts/q`, without agentq. Review: approve, no follow-ups. After the rebase onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0; `cargo test` through the queue exit 0, 56 unit, 114 integration and 4 `scripts/q` tests passed. What happens after the merge is left to the coordinator.
- 2026-12-24 (orchestrator): the switch on this machine is made, with the human's yes. `qrun` is installed
  from `main` at c7453b3 (`cargo install --path . --locked`), so `scripts/q` has its fallback. The old
  command name passes everything on to `qrun`, and the stopgap service is removed. Five jobs started at the
  same moment, from different projects and one of them through the old name, ran one after the other, each
  with its own exit code (exit 3 five times).
- 2026-12-24 (orchestrator): the old command is gone from this machine, on the human's word; every branch
  that still called it was changed first. `qrun` is installed again from `main` (the code of 81d02d1).
