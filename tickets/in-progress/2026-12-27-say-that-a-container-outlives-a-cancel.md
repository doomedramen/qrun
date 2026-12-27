---
title: Say that a container goes on after a cancel, and how to end it
status: in-progress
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

- [ ] `docs/features/cancel.md` ("Behaviour") and `docs/features/daemon.md` ("The processes of a job", and "After a crash") say that work done by a server that is
      not part of the job, such as a container, goes on, and give the way out: name the container (`--name`) and `docker kill NAME`.
- [ ] The README says it in one sentence, in the behaviour notes.
- [ ] The README says that `timeout 600 docker run ...` may not end a container whose first process ignores SIGTERM, and what does.
      The advice was tried, with and without `--init`; the log has the commands.
- [ ] Whether the block for agents gets a line on it is decided and noted in the log. It is read in every session, so by default it does not.
- [ ] No code is changed. That `cancel` says it by itself is only proposed (`docs/knowledge.md`, "Ideas").

## Notes

- `docs/research/2026-12-27-where-two-jobs-still-overlap.md`, part 1, with what was tried.
- `tickets/open/2026-12-26-readme-for-a-newcomer.md` rewrites the README. Whichever comes second keeps the sentence.
- SIGTERM first was decided against: `docs/decisions/2026-12-24-which-processes-belong-to-a-job.md`.

## Log

- 2026-12-27: filed by the research turn on races and identity.
