---
title: Keep the jobs of two containers that share one QRUN_HOME apart
status: in-progress
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-containers-that-share-a-queue-overlap
rejections: 0
---

## Problem

Two containers with PID namespaces of their own, as Docker makes them, can share one `QRUN_HOME` in a volume, and then share a queue: the socket works from both.
But the process ids of a job count only in the container of its daemon, so two jobs overlap without a word:

- **After `cancel` from the other container.** The daemon ends the process group of the job. What the job runs in a group of its own (`timeout` below a shell) goes on.
- **After a crash.** The next command, in the other container, starts a daemon there. It takes the jobs of the dead one for those of an earlier boot and starts the
  next job beside them.

Found by the review of 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on: 16 of 16, on `main` as well. Repeated for this ticket with `main` and with that branch
(1 of 1 each for `cancel` and crash): the old job wrote 7 lines during the 0.7 s of the next one.

A command under `unshare --pid --fork` that still sees the `/proc` from outside has the first fault too, on `main` as well (1 of 1). After a crash it stops
with exit 2.

On one machine, without a container, the same happens after a crash in these cases, on `main` as well (found by the second review of that ticket):

- The daemon itself was started inside `unshare --pid --fork`, and is killed there while its job lives. The numbers in its records are those of that namespace. A
  command outside looks for them in its own, finds nobody or somebody else, and starts the next job (1 of 1, 6 lines of the old job during the next one).
- The same, and the command runs inside too. The `/proc` it reads has the numbers from outside. If a process group outside has the number of the job, the next job starts
  (1 of 1, 6 lines). If none has it: exit 2, `cannot tell whether process group 16 is a job`. The `pgrep` of that line shows nothing there. Its `kill` ends the group of the
  job, but not what `timeout` in the job runs, and the next job then starts beside that (1 of 1, 7 lines). Tried with the branch of that ticket only, which does not touch
  this path.
- The command runs under `unshare --pid --fork --mount-proc`, the daemon ran outside. The first process in the new `/proc` started later, so the records
  count as those of an earlier boot (1 of 1, 5 lines).
- `/proc` hides the job from the command, but not `/proc/1/stat`: root without `CAP_SYS_PTRACE` under `hidepid=ptraceable`, and a job that has given up root's rights. An
  empty list then counts as complete, and the next job starts beside the old one (third review of that ticket, 1 of 1, on `main` as well).

The other way round, a job that is gone holds up the queue, and the line tells the user to `kill` somebody else's processes (the same review, 1 of 1, on `main` as well): with
`hidepid`, the daemon and its job died with a PID namespace that had a `/proc` of its own, and outside a hidden process group of another user has the job's number.

**A job also runs with the wrong files** (added 2026-12-30, [finding](../../docs/research/2026-12-30-a-shared-job-and-later-edits.md), part 4). Every job runs in the container of the daemon. Containers `a` and `b`
each have a project of their own at `/work`, and the daemon was started from `a`: `qrun run -- cat name` in `b` printed the file of `a`, `ok (exit 0)`, also with nothing else in the queue (3 calls from `b`, 2 of them with a folder
that both have: 2 of 2). The same command in both is attached as well. A test suite so passes or fails for another project, without a word. This takes no cancel and no crash.

To see it, with a Linux `qrun` that the image can run in `$PWD/in`:

```
docker volume create v
for c in a b; do docker run -d --init --name $c -v v:/q -v $PWD/in:/in:ro -e QRUN_HOME=/q/h ubuntu:24.04 sleep 900; done
docker exec a /in/qrun submit -- sh -c "timeout 60 sh -c 'while :; do echo A >>/q/tr; sleep 0.1; done' & sleep 50"
docker exec b /in/qrun cancel 0          # or: docker exec a sh -c 'kill -9 $(cat /q/h/daemon/pueue.pid)'
docker exec b /in/qrun run -- sh -c 'wc -l </q/tr; sleep 0.7; wc -l </q/tr'     # the two numbers differ
```

**What the docs promise today.** `docs/features/daemon.md`:

- "The processes of a job": when a job is cancelled or killed, all of its processes are ended, and none is alive when the next job takes its place. "After a crash": no
  queued job starts before the processes of that job are gone, so jobs never overlap. Neither excepts containers.
- "How it is launched" knows of containers that share the directory: the `pueue.pid` of a daemon in another one counts only there, a lost daemon there is not found,
  and a second one starts. It does not say that jobs then overlap.
- `docs/goals.md` puts no overlap first.

## Acceptance criteria

- [ ] A decision says what qrun does there: refuse to use a queue of another PID namespace, name what it cannot end, or hold the next job until that is gone.
- [ ] A command never gets the result of a job that ran with the files of another container, or the decision says what is told to the user instead. A sandbox with the same files at the same paths goes on working.
- [ ] After `cancel` from the other container, and after a crash with the next command in the other container, no job starts beside the old one without a word. Tried with
      two containers, and the log has the commands.
- [ ] A container that was started again after a crash, or replaced by a new one on the same volume, does not stop for good: the jobs of the old one are gone, and the next
      job runs, or one line says what to do.
- [ ] The other cases above are covered as well, or the decision says why not. A job whose namespace has ended still holds nothing up.
- [ ] For a job of another PID namespace no line says `kill`.
- [ ] `docs/features/daemon.md` says what holds for containers that share a `QRUN_HOME`, and "Where `/proc` hides processes" there no longer names cases that are
      covered now.

## Notes

- [Decision](../../docs/decisions/2026-12-29-a-boot-is-also-known-by-its-pid-namespace.md): the name of the directory in `jobs/` holds the machine's boot id and the number of the PID
  namespace (`SPACE`). The same machine and another namespace means another container, or the same one after a restart. The third criterion is the hard part: from
  inside one container nobody sees whether the other still runs.
- An idea, not tried: every process of a job could hold a lock on its record (`flock` on a descriptor that it inherits), which counts across containers on one machine.
- An idea, not tried: `getsid(N)` also answers for a hidden group leader. If it is not the session of the dead daemon, the group is somebody else's.
- Code: `family_of`, `Running::at` and `take_over` in `src/jobs.rs`.

## Log

- 2026-12-30: the research turn on races and identity added that jobs run with the files of the daemon's container, and a criterion for it. The priority was left at P2; a wrong result with exit 0 speaks for more.
