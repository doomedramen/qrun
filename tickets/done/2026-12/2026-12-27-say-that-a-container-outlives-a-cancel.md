---
title: Say that a container goes on after a cancel, and how to end it
status: done
milestone: 3. Released
priority: P2
area: docs
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-say-that-a-container-outlives-a-cancel
rejections: 0
---

## Problem

`qrun cancel` on `docker run ...` prints `cancelled task ID` and frees the group, but ends only Docker's client. The container works on beside the
next job, for ever if it hangs. The same after a crash of the daemon. `docs/features/cancel.md` says that none of the job's processes "is alive
when the next job of the group starts", and neither the feature docs nor the README mention that this leaves out containers. Benchmarks and
test suites in containers are ordinary, and the wrong number looks like any other. qrun cannot end what another daemon runs, so it has to say so.

To see it: with a `QRUN_HOME` of your own, `qrun submit -- docker run --rm --name t ubuntu:24.04 sleep 60`, then
`qrun submit -- sleep 5`, then `qrun cancel` with the first id. While the second job runs, `docker ps` still shows `t`. End it with `docker kill t`.

P2 because it breaks what the README promises first, one job at a time, in an everyday case, and whoever does not know it cannot notice it. The
change is text only.

## Acceptance criteria

- [x] `docs/features/cancel.md` ("Behaviour") and `docs/features/daemon.md` ("The processes of a job", and "After a crash") say that work done by a server that is
      not part of the job, such as a container, goes on, and give the way out: name the container (`--name`) and `docker kill NAME`.
- [x] The README says it in one sentence, in the behaviour notes.
- [x] The README says that `timeout 600 docker run ...` may not end a container whose first process ignores SIGTERM, and what does.
      The advice was tried, with and without `--init`; the log has the commands.
- [x] Whether the block for agents gets a line on it is decided and noted in the log. It is read in every session, so by default it does not.
- [x] No code is changed. That `cancel` says it by itself is only proposed (`docs/knowledge.md`, "Ideas").

## Notes

- `docs/research/2026-12-27-where-two-jobs-still-overlap.md`, part 1, with what was tried.
- `tickets/open/2026-12-26-readme-for-a-newcomer.md` rewrites the README. Whichever comes second keeps the sentence.
- SIGTERM first was decided against: `docs/decisions/2026-12-24-which-processes-belong-to-a-job.md`.

## Log

- 2026-12-27: filed by the research turn on races and identity.
- 2026-12-27, implementer: changed `README.md` (two behaviour notes), `docs/features/cancel.md` ("Behaviour") and `docs/features/daemon.md`
  (new "Work that a server does for a job" under "The processes of a job", "After a crash", "Not tested"). No code.
  - **The block for agents stays as it is.** It is read in every session, containers matter in few of them, and the README has it.
  - **Limits, tried** on macOS with OrbStack, `ubuntu:24.04`, one run each, `QRUN_HOME` of its own, `target/release/qrun` of `main`. Each line was
    `qrun run -- ...` with `--rm --name qrun-trial-N`; then `docker ps` was asked for that name. `IGN` is `sh -c 'trap "" TERM; sleep 12; true'`.

    | Command | Result line | Container after it |
    |---|---|---|
    | `timeout 3 docker run IMAGE sleep 12` | `failed (exit 124)`, ran 14s | gone, but the limit did not hold |
    | `timeout 3 docker run --init IMAGE sleep 12` (GNU `timeout`, and `/usr/bin/timeout` of macOS) | `failed (exit 124)`, ran 3.3s | gone |
    | `timeout 3 docker run --init IMAGE sh -c 'sleep 12; true'` | `failed (exit 124)`, ran 3.3s | gone |
    | `timeout 3 docker run --init IMAGE IGN` | `failed (exit 124)`, ran 12s | gone, but the limit did not hold |
    | `timeout -k 2 3 docker run IMAGE sleep 12` | `killed (exit 137)`, ran 5.1s | **still running** |
    | `timeout -k 2 3 docker run --init IMAGE sleep 12` | `failed (exit 124)`, ran 3.3s | gone |
    | `docker run IMAGE timeout 3 sleep 12` | `failed (exit 124)`, ran 3.3s | gone |
    | `docker run IMAGE timeout -k 2 3 IGN` | `failed (exit 137)`, ran 5.4s | gone |

    The last two, with the limit inside, are not in the README: they need a `timeout` in the image, and that of BusyBox (Alpine) was not tried.
  - **The way out, tried** the same way, with `sleep 60` in the container and a second job queued behind it:
    - `qrun submit -- docker run --init --rm --name N IMAGE sleep 60`, `qrun cancel ID`: `cancelled task 9`; the next job ran and `docker ps` showed
      the container `running`. `docker kill N`: gone.
    - `docker kill N` with no cancel: the job was `failed (exit 137)`, and the next job, which ran `docker ps` first, saw no container.
    - `docker exec N sleep 41`, `qrun cancel`, `docker kill N`: gone. That the `sleep` went on is from the finding; my look at it failed.
    - SIGKILL to the trial's own daemon: `killed (exit 137)`, the container still `running` with the next job queued. `docker kill N`: gone.
  - Checks: `cargo test --test docs`: 5 passed. No others, as the brief says: only text changed.
  - The trial's daemon, its launchd job, its folder and all `qrun-trial-` containers are gone. OrbStack was left running.
  - `docs/features/daemon.md` links to this ticket in `tickets/done/2026-12/`, where the merger puts it.
- 2026-12-27, implementer: wording as the review asked, in the README, `cancel.md` and `daemon.md`: a job that is still queued needs the `cancel`, and `--rm` frees the name (both found by the reviewer, not tried again here). `cargo test --test docs`: 5 passed.
- 2026-12-27: review approved, the asked changes made. Merged: the docs and the README say that a container goes on after a cancel and how to end it.
  Rebased on `42af1a8`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run`: exit 0.
  `scripts/q run -g heavy -- cargo test` on macOS: task 897 exit 0, 119 + 5 + 233 + 3 + 4 passed. No Linux run: only text changed.
