---
title: Decide whether the daemon refuses callers that are inside a sandbox
status: done
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-write-down-how-the-loop-queues-and-lands
rejections: 0
---

## Problem

An agent in a sandbox that can reach qrun's daemon can have it run anything with your full access. In Codex
with network access on, nobody has to allow that. You asked for a study of whether the daemon can refuse such
callers. It can. The result is in `docs/research/2026-12-24-refusing-sandboxed-callers.md`.

- **On the Mac it works.** In every trial the sandboxed caller was refused and the ordinary one was not. It
  depends on a function that Apple does not document and may change.
- **On Linux it helps little.** The same agent can ask systemd, in place of qrun, to run its command outside
  the sandbox. This was tried with an imitated sandbox.
- **It is not cheap.** pueue has no place for such a check, so qrun would have to start pueue's daemon with
  code of its own. That is the code that restores the queue and ends the daemon cleanly, where a mistake can lose jobs.
- The sandboxes of Claude Code, Codex and Cursor were imitated, not used.

## Question

Should qrun refuse callers that are inside a sandbox?

1. **Leave it as it is** (recommended). The README already says what is open and that Docker's daemon has the
   same gap. Costs nothing. On a Mac, an agent in Codex with network access on can still leave its sandbox through
   qrun. The reason: the gap is in one setting of one harness, and closing it puts new code where jobs can be lost.
   Your order of priorities has correctness first and "a thin layer over pueue" third.
2. **Build it for the Mac only.** This is the part that really closes something. About 150 lines and tests,
   and a comparison with pueue's own code at every new pueue version. Whoever let `qrun` out of the sandbox
   notices nothing. Whoever opened the socket instead has to write `allow_sandboxed = true` into the config. A build
   step that runs in a sandbox of its own is refused too. Choose this if Codex with network access on is a way
   you or your users work.
3. **Build it for the Mac and Linux.** About 200 lines. On Linux it also refuses callers in containers and in
   some packaged terminals by mistake, and the way through systemd stays open.

Whichever you choose, one free step is possible: ask pueue's author for a place to put such a check. With
that, option 2 would be small.

## Answer

Option 1: leave it as it is. (The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the milestone 3 review pack.)

## Notes

- `docs/decisions/2026-12-24-review-pack-recommendations.md`, 8: the study was your choice.
- If it is built, it touches `src/daemon.rs`, `src/config.rs`, `docs/features/daemon.md` ("Sandboxed agents") and the
  README. The details that made the check hold are in the finding: check after the request is read, count a caller
  that is gone as sandboxed, read the config in the daemon.

## Log

- 2026-12-24: filed from the research turn that did the study `2026-12-24-study-refusing-sandboxed-callers`.
- 2026-12-26: still open. In the review of milestone 2 the human asked back: "is this related to a queued item wanting to use permissions
  (like screen recording or keyboard watching, which on mac launches a prompt and requires giving blanket permissions to 'qrun' (not the
  thing that is running via qrun". No, it is not. That is about what macOS lets a job do, and has its own ticket now,
  `2026-12-26-study-permission-for-the-jobs-own-program.md`. The question here is about who may give qrun a job: an agent that its own
  harness (such as Codex) keeps in a sandbox, with few rights, can hand qrun a command, and qrun runs it with all of the user's rights.
  Should qrun turn such an agent away? The answer to one does not settle the other.
- 2026-12-31: option 1, nothing is built. [Decision](../../../docs/decisions/2026-12-31-sandboxed-callers-are-not-refused.md); `docs/knowledge.md` and `docs/features/daemon.md` ("Sandboxed agents") say that it is decided.
- 2026-12-31: checks on `7285894`, for all five tickets of this branch: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast --test docs --test release --test ci --test integration`, task 1974, exit 0, 317 passed, 0 failed, waited 0.2 s, ran 1 min 36 s. Not run: the unit tests, the other test files, clippy, fmt, and Linux; no code changed.
- 2026-12-31: closed. nothing is built; decision record written. Review: approved with changes, all made. The merger's checks on `c6fcab0`: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` passed; on macOS `cargo test --no-fail-fast` (task 1983) 540 passed, 0 failed, ran 1 min 58 s; on Linux, clippy passed (16 s) and `cargo test --no-fail-fast` (task 1982) 548 passed, 0 failed, the job ran 2 min 15 s.
