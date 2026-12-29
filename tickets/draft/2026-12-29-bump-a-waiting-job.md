---
title: Add qrun bump, which moves a waiting job to the front of its group
status: draft
milestone: the one after 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: human
owner: unassigned
branch:
rejections: 0
---

## Problem

Several projects share one queue, so a short urgent job can sit behind hours of others. Today the only way to the front is to cancel what stands before it.

Asked for and approved by the human on 2026-12-29, for right after 0.2.0; it does not hold the first release up. It is a draft until the next milestone is in `ROADMAP.md`: the ticket then gets
its name and goes to `open/`.

`qrun bump ID` moves a queued job to the front of its group. It changes the order and nothing else, so jobs still do not overlap.

## Acceptance criteria

- [ ] After `qrun bump ID` the job is the next of its group to start. A job that is bumped later goes before one that was bumped earlier.
- [ ] The running job is not touched, and the limit of the group still holds.
- [ ] The job keeps its id, and a `run` or `wait` that waits for it gets its result as before. The other jobs keep their ids and their order.
- [ ] `status`, `--json` and `--watch`, and the notes that say how many jobs are ahead, show the new order.
- [ ] A job that runs, has ended or is not known gets one clear line and changes nothing. The exit code is written down in the docs.
- [ ] The order survives a restart and a crash of the daemon.
- [ ] A `bump` that is killed at any moment leaves the job in the queue, able to start.
- [ ] The help says that it is for a person. The block for agents (`qrun instructions`) does not name it: agents that bump their own jobs would make the order mean nothing.
- [ ] A feature doc says all this, and each behaviour has a test.

## Notes

By reading the code on 2026-12-29; nothing was tried:

- pueue starts the queued job of the highest priority first, then the lowest id. qrun gives every job priority 0. `mark_killed` in `src/jobs.rs` already looks at the priority.
- `ahead` in `src/pueue.rs` looks at the ids only, so it would be wrong after a bump.
- pueue's `switch` exchanges the ids of two tasks. qrun keeps numbers of its own, so check what that does to them before it is used.
- pueue's `edit` can set the priority, in two requests, and the task is locked between them. A client that is killed there could leave a job that never starts.
- "A low priority for long jobs" (`--low`) in `docs/knowledge.md` was chosen on 2026-12-26, also for after the release, and uses the same priorities. Plan the two together: a bumped `--low` job goes in front of ordinary ones.
- `2026-12-29-pause-and-resume-the-queue.md` changes the same lines of `status` and of the waiting commands: plan them together.
- [Moving a job to the front](../../docs/research/2026-12-29-moving-a-job-to-the-front.md) settles that the priority is the one mechanism, that `edit` in two requests can leave a job that never starts, so bump must mend that, and that `N ahead`, the order of the table and the repeated `status` check must follow.

## Log

- 2026-12-29: filed at the human's request.
