---
title: Keep the jobs of two containers that share one QRUN_HOME apart
status: done
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-containers-that-share-a-queue-overlap
rejections: 2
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

- [x] A decision says what qrun does there: refuse to use a queue of another PID namespace, name what it cannot end, or hold the next job until that is gone.
- [x] A command never gets the result of a job that ran with the files of another container, or the decision says what is told to the user instead. A sandbox with the same files at the same paths goes on working.
- [x] After `cancel` from the other container, and after a crash with the next command in the other container, no job starts beside the old one without a word. Tried with
      two containers, and the log has the commands.
- [x] A container that was started again after a crash, or replaced by a new one on the same volume, does not stop for good: the jobs of the old one are gone, and the next
      job runs, or one line says what to do.
- [x] The other cases above are covered as well, or the decision says why not. A job whose namespace has ended still holds nothing up.
- [x] For a job of another PID namespace no line says `kill`.
- [x] `docs/features/daemon.md` says what holds for containers that share a `QRUN_HOME`, and "Where `/proc` hides processes" there no longer names cases that are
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
- 2026-12-30, implementer. The text and the criterion of the research turn are taken over from its branch.
  **Decision**: [containers share a queue only with the same folder](../../docs/decisions/2026-12-30-containers-share-a-queue-only-with-the-same-folder.md). In short: `run` and `submit` are refused if the folder is another
  one at the daemon; `cancel` from elsewhere has the daemon end the job; after a crash a lock on the output file of the job, which its processes inherit with stdout and stderr, holds the next job, also across containers.
  New `src/place.rs`; changed `src/jobs.rs`, one call in `src/results.rs`, and `queue` in `src/cmd.rs`. `src/daemon.rs` is not touched.
  **By hand, Docker in OrbStack** (`ubuntu:24.04`, `--init`, one volume with `QRUN_HOME=/q/h`; `a` and `c` have the same volume at `/work`, `b` a folder of its own; 57 s for all). The job is the
  one of "Problem", `submit -- sh -c "timeout 60 sh -c 'while ...' & sleep 50"`, the next one `run -- sh -c 'wc -l </q/tr; sleep 0.7; wc -l </q/tr'`:
  - `docker exec -w /work b qrun run -- cat name`, daemon in `a`: refused, exit 125. In `c`: the right file, and the line about other programs. In `b` from `/`: refused.
  - `cancel 3` in `c`, next job in `c`: 6 and 6 lines.
  - `kill -9` of the daemon in `a`, next job in `c`, then `status` in `b`: both exit 125 with the line. `status` in `a`: exit 0. Next job in `c`: 73 and 73.
  - Crash, then `docker kill a`, next job in `c`: runs, 80 and 80.
  - `docker kill a; docker start a` with a job running, next job in `a`, 2 of 2: runs at once (5 and 5, both times). `docker rm -f a` and a new container on the volume: runs (5 and 5).
  - Which jobs hold the lock (`python:3-slim`, daemon in `a` killed, next command in `c`; the same with `dash` and with `bash` as `sh`): `sleep`; Python that closes descriptors 3 to 1023; Python with a child of
    `subprocess`; `sh -c 'sleep 40 >FILE 2>&1'`, also with `; true`; `exec sleep 40 >FILE`: exit 125 each. A finished job that left `setsid sleep 40 >/dev/null 2>&1`: exit 0.
  - Fourth case of "On one machine": `/proc` with `hidepid=ptraceable`, job under `setpriv --reuid 1000`, command as root without `CAP_SYS_PTRACE` under `unshare --pid --fork`, `/proc/1/stat` readable: exit 125, line
    `run qrun status outside of this namespace`; that `status` then ended the job.
  - A folder of the Mac (virtiofs) in two containers: the lock of one is seen in the other, and `QRUN_HOME` works there.
  **On a plain Linux machine** (`qrun-linux`, no container; 30 calls of `run -- true`, twice each): 608 and 610 ms a call with `main`, 606 and 621 ms with this branch. No new line. The
  daemon's folder in `jobs/` has three more files, all with mode 0600. macOS: no file, no thread, no lock.
  **Tests**: 4 integration tests with namespaces that stand for containers, and 6 unit tests. With `src/` of `main` all 4 integration tests fail (exits 8, 7 and 8 of their scripts, and a line with `kill -s KILL -- -16`), 3.9 s.
  **Full suites, first run** (commit 370c2b2): macOS green, 1m47s. Linux: 302 of 303 integration tests, `a_job_does_not_notice_that_it_is_recorded` failed, 1m35s. It was right: the lock was then on a descriptor of its own, which
  every job could see. The lock moved to the output of the job, which it has anyway; the test is as it was. All trials above are with the new form.
  **Full suites, final code** (commit 1306550): `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, ran 1m57s, waited 0.2s. `scripts/q run -g qrun-linux -- orb -m qrun-linux ... timeout 600 cargo test`: exit 0,
  ran 1m36s, waited 0.2s (303 integration tests). `cargo clippy --all-targets -- -D warnings` on both and `cargo fmt --check`: clean.
- 2026-12-30, implementer, after the reject. Reasons to deal with, from the review:
  1. A queued job still runs with another container's files after the daemon of its container has ended and one elsewhere has taken over the queue.
  2. The saved `mounts` goes stale after `mv p p-old; mkdir p` on the host.
  3. Words: a daemon of the host runs in no "other container"; and a volume inside the shared folder is the daemon's own.
  4. Jobs that do not need their folder are refused as well. The decision says so.
  **Changed**: the command asks the daemon what it finds at the path, instead of reading its saved mounts, which are gone with their thread (2). A job brings along what its folder is known by (`QRUN_FOLDER`), and
  a daemon that takes over gives up the queued jobs whose folder is another one there (1). One check at the start of a job was considered and is in the decision under "Alternatives considered". Words and docs: 3 and 4.
  **By hand, Docker in OrbStack**, containers `a` and `c` with one volume at `/work`, `b` with another, `QRUN_HOME` in a third:
  - `a`: `submit -- sleep 100`, `submit -- cat name`; `docker kill a`; `status` in `b`; `docker start a`; `wait 1` in `a`: `cannot start in /work: ...`, exit 125. With `status` in `c` instead: `FILE-OF-A`, exit 0.
  - `run -- cat name` blocked in `a`, `kill -9` of the daemon, `status` in `b`: `run` ends with the same line, exit 125.
  - `a` alone, killed and started again, jobs queued from `/work`, from two folders of its own `/` (`/proj` and `/` itself) and from a `--tmpfs`: all four ran. A new container in its place: the job from the volume ran, the one from `/proj` was refused.
  - `mv p p-old; mkdir p` in a volume and in a folder of the Mac, then a new container on `p`: `run -- cat name` there is refused, exit 125.
  - `cancel` from `c`: 3 and 3 lines. Crash, then `status` in `c`: exit 125, in `a`: exit 0, next job in `c`: 38 and 38.
  - 10 calls of `run -- true`: 6.0 s in `a` with the daemon, 6.1 s in `c`.
  **In `qrun-linux`, no container**: folders deleted and made anew while their jobs were queued, on the disk and in `/tmp` (tmpfs), then `kill -9` of the daemon: both ran. In a sandbox with a `/tmp` of its own beside a daemon
  outside: the project folder ran without a word, `/tmp/x` was refused, `/` ran. The daemon started in that sandbox, job from its `/tmp/x`, `kill -9`, next daemon outside: refused. 615 and 626 ms a call of `run -- true`.
  **Not tried**: a real bubblewrap (not installed there; a unit test has its mounts), a restart of the whole machine (unit test), and `fuse-overlayfs`.
  **Tests**: 2 new integration tests, `a_queued_job_never_runs_with_the_files_of_another_container` and `a_folder_that_was_replaced_is_not_that_of_the_daemon`. With `src/` from before this change both fail (exit 7 of their scripts, the first after it
  printed `B`). In `src/place.rs` the unit tests are new but for the one on locks and the one on hidden mounts.
  **Full suites, final code** (commit 91e9b5f, on main 5b12851): `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, ran 1m49s, waited 0.2s (297 integration tests).
  `scripts/q run -g qrun-linux -- orb -m qrun-linux ... timeout 600 cargo test`: exit 0, ran 1m36s, waited 0.2s (312 integration tests). `cargo clippy --all-targets -- -D warnings` on both and `cargo fmt --check`: clean.
- 2026-12-30, second review: rejected at 42d9757, for one hole; the rest held (the cases of the first reject, restarts, upgrades, `-C`, links, speed).
  - **The hole.** A btrfs snapshot keeps the inode and birth time of each folder. Subvolume `p` with snapshots `p1` and `p2` in a Docker volume, `a` with `p1` at `/work`, `b` with `p2`: after `docker kill a`, `status` in `b`, `docker start a`, the queued
    `cat name` of `a` printed the file of `p2`, `ok (exit 0)` (2 of 2 jobs, one run). In `Folder::is_other` (`src/place.rs`) an equal `made` overrules a different `at` and container; `Folder::new` drops `made` for `overlay` only. ZFS clones and LVM snapshots: the same by reasoning, not tried.
  - **Proposed.** Always record the boot. Within one boot count `made` only if the source is the same and the file system has no snapshots (not btrfs, zfs, bcachefs). After a reboot, on btrfs, count it only if the path in the file system is the same too. Dropping it for btrfs altogether
    would lose jobs on a plain machine whose disk gets another name at a reboot. A test with equal `made` and different `at`; the decision names what stays open.
  - **`docs/features/daemon.md`:** (a) "goes on with all of its queued jobs" contradicts the decision: name `fuse-overlayfs` under "Not covered". (b) The last point there leaves out an older `qrun` command and jobs that an older qrun has queued, which carry no mark.
    (c) Links and paths that lead out of the shared folder: `run -- cat link/name` in `b` printed the file of `a`, `ok`, with only the "other programs" line.
  - A follow-up ticket: under `fuse-overlayfs` a restarted container gives up queued jobs with a reason that is not true there.
  - Not tried: a reboot, `systemd --user`, real bubblewrap, `fuse-overlayfs`.
- 2026-12-30, implementer, after the second reject. Reasons to deal with: the snapshot hole, the points (a), (b) and (c) in `docs/features/daemon.md`, and the follow-up ticket.
  **Changed**: `Folder::is_other` in `src/place.rs`. The boot is always recorded, and beside the source also the kind and the device of the file system. An equal inode and time prove something only where no copy can have both. The table is in the
  decision ("When the inode proves that a folder is the same"). It goes further than the proposal in three points:
  - Within one boot the device decides, not the name of the source. If the path in the file system is the same too, the inode also counts on btrfs. Otherwise only file systems known to have no snapshots count, not all but three: a network or virtiofs folder can lie on btrfs or ZFS.
  - After a restart of the machine a disk with another name is the same one only on a plain machine. Between containers it can be an LVM snapshot or a copy.
  - After a restart of the machine, folders of the Mac (virtiofs) and folders in memory were taken for the same in any two containers, whatever their path. Now the source and the path count, and memory is never shared.
  What is given up or stays open because of that is in the daemon doc ("Queued jobs that are given up", "Not covered") and in the decision. Follow-up: 2026-12-30-a-queued-job-is-given-up-with-an-untrue-reason.
  **Docker in OrbStack** (btrfs volume with subvolume `p`, snapshots `p1` for `a` and `p2` for `b` by `volume-subpath`, `/work` and `/work/deep` with the same inode and time in both; an ordinary volume at `/plain`; 32 s for both versions):
  - `a`: `submit` of a `sleep` and of `cat name` in `/work`, `/work/deep` and `/plain`; `docker kill a`; `status` in `b`; `docker start a`; `wait` in `a`. Before (2a47834): `FILE-OF-p2`, `ok (exit 0)`, 2 of 2, seen in 2 runs. After: both `cannot start in ...`, exit 125, and the one in `/plain` ran, seen in 2 runs.
  - `a` alone, killed and started again: the jobs from the snapshot, the ordinary volume and its own `/` all ran. A new container on the same volumes: those from the snapshot and the volume ran.
  **`qrun-linux`, no container** (`/` is btrfs, `/tmp` is tmpfs): jobs queued from both, `kill -9` of the daemon, `status`: all ran.
  **Tests**: `an_inode_and_its_time_prove_nothing_where_a_copy_can_have_them` has 18 pairs of folders, each in the same boot and after the next, in both directions. Also new: a disk with another name on a file system that does not know the time, and a sandbox that shows one folder of `/tmp`.
  These unit tests need the new fields, so they were not run against the old code; that it was wrong before is shown with Docker.
  **Not tried**: a real restart of the machine, LVM, ZFS, `fuse-overlayfs` and a real bubblewrap (unit tests only).
  **Full suites, final code** (commit af210bd, on main f6e28e4): `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, ran 1m46s, waited 0.1s (297 integration tests).
  `scripts/q run -g qrun-linux -- orb -m qrun-linux ... timeout 600 cargo test`: exit 0, ran 1m35s, waited 0.1s (312 integration tests). `cargo clippy --all-targets -- -D warnings` on both and `cargo fmt --check`: clean.
- 2026-12-30, implementer, after the third review (approved with changes). Two cases more in `docs/features/daemon.md`, one in the decision under "Open", and the follow-up 2026-12-30-containers-with-a-boot-id-of-their-own-look-like-one-machine.
  Only tests changed in `src/place.rs`: lines for a renamed folder on tmpfs and on xfs, and `another_path_on_another_disk_is_another_folder_if_the_time_is_not_known`. With `tmpfs` or `xfs` taken out of `NO_SNAPSHOTS` the line of each fails, and
  with `same_path` taken out of the case with an unknown time the new test fails (1 of 15 each time).
  `cargo test --lib place`: 15 passed, 0.2 s. `cargo test --test docs`: 5 passed, 0.8 s. `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` on macOS: clean. No full suite, as the review asked; the merger runs it.
- 2026-12-30, merger: closed. Containers that share one QRUN_HOME no longer run two jobs at once or a job with the files of another container. Review: approved with changes, which are made. Checks: build, clippy, fmt and the full suite on macOS and Linux, on the top of the stack this was merged with.
