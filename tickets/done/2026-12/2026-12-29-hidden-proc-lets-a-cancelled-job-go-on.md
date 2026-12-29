---
title: End a cancelled job as a whole also where /proc hides other users' processes
status: done
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on
rejections: 2
---

## Problem

Shared and hardened Linux machines mount `/proc` with `hidepid=1` or `2`, so that a user sees only their own processes. There:

- **A cancelled job goes on beside the next one.** `qrun submit -- timeout 60 sh -c 'while :; do echo A >>~/tr; sleep 0.2; done'`, `qrun cancel ID` (says `cancelled`, exit 0), then another job: the loop writes during all of it. 3 of 3 with
  `hidepid=2` and an ordinary user, 0 of 1 without.
- **A crash closes the queue.** After `kill -9` of the daemon while a job runs, each command ends with exit 2, `cannot tell whether process group 32 is a job of a daemon that died; no job starts before it is gone`, until that job ends by itself or
  somebody kills it. 2 of 2; without `hidepid` the next command ends the job and goes on.

`boot` in the Linux part of `src/jobs.rs` reads `/proc/1/stat`, which is hidden. So the boot is `unknown`, `family_of` knows no family, `whose` says `Unknown`, and `Running::at` finds no job: `cancel` ends only the process group, and `take_over`
ends nothing. `docs/features/daemon.md`, "The processes of a job", promises the opposite, without a word about such machines.

P1: jobs overlap, each time, in a lasting setting of the servers that several people share.

## Acceptance criteria

- [x] With `hidepid=2` and an ordinary user, both cases behave as without it. Tried in a container; the log has the commands.
- [x] After a restart of the machine, and of a container, an old record is still not taken for a live job, and no process that is not the job's gets a signal.
- [x] Two processes of one user of which only one may read `/proc/1/stat` (`gid=` of the mount, `CAP_SYS_PTRACE`) do not take each other's records for those of an earlier boot. That would leave the job running and start the next one.
- [x] Unit tests for the name of the boot and for `family_of` with each form of it. `docs/features/daemon.md` says what holds where `/proc` cannot be used at all.

## Notes

- The hunter's idea: where `/proc/1/stat` cannot be read, use the boot id with the inode of `/proc/self/ns/pid`; both are open to everybody. By reading only: the kernel gives these inode numbers out again, so a restarted container could get the
  same one. Then only the start time in the record tells the processes apart (`whose`, `newer`).
- The name of the folder in `jobs/` is `BOOT.FAMILY.PID`, and `family_of` takes any difference in `BOOT` for a restart. That is the danger in the third criterion.
- No other ticket touches these functions (`boot`, `family_of`, `Running::at` in `src/jobs.rs`).

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29: done. `jobs/BOOT.FAMILY.PID` is now `jobs/BOOT.FAMILY.SPACE.PID` on Linux
  ([decision](../../docs/decisions/2026-12-29-a-boot-is-also-known-by-its-pid-namespace.md)). `BOOT` is as before, `SPACE` is the machine's boot id with the
  inode of `/proc/self/ns/pid`. Changed: `Boot`, `family_of`, `an_older_process_lives`, `Left::read`, `Running::at`, `take_over` and the Linux `space` in
  `src/jobs.rs`. macOS keeps its names.
  - **The two cases**, in a Debian container (`--init --cap-add SYS_ADMIN`, `mount -o remount,hidepid=N /proc`, user `bob`), debug build of the branch, `hidepid` 0,
    1, 2 and 4 (`ptraceable`), each with two jobs: `timeout 60 sh -c LOOP`, and `sh -c "timeout 60 sh -c 'LOOP' & sleep 50"`, where LOOP writes a line every 0.1 s.
    `qrun cancel ID`, then `qrun run` of a job of 0.7 s: 0 lines of the old job during the next one, 8 of 8. `kill -9` of the daemon, then the same: 0 lines, the
    next job ran, the old one `killed (exit 137)`, 8 of 8. Before the change: 5 lines (3 of 3) and exit 2 (2 of 2), as the hunter measured.
  - **A restart of the container** (`docker kill`, `docker start`; `hidepid` 0 and 2) with a process group of somebody else under the number of the old record,
    with and without its first process: never ended, 8 of 8. The kernel really gave the same inode again after some of these restarts. In the others the folder was
    renamed to the new number. With all of this together (`hidepid`, the same inode, a group whose first process has ended) the next command does
    not start a job and names the group: it cannot know. In the other 7 the next job ran.
  - **A restart of the machine**: not done. The boot id in the name of the folder was changed instead, while the job lived: it got no signal and the next
    job ran. The branch for the machine's own namespace (4026531836) is covered by a unit test only: OrbStack has no process in that namespace that I could use
    (`docker run --pid=host` shows 4026532145).
  - **Only one of two processes may read `/proc/1/stat`** (`hidepid=2,gid=4300`, `setpriv --groups=4300` against `--clear-groups`): daemon and command in all 4
    combinations, `cancel` and crash: 0 lines, the next job ran, 8 of 8. The integration test does the same with a cover over `/proc/1/stat`.
  - **Versions**: the `main` before this change and this one, daemon of the one and command of the other, both ways. Without `hidepid`: `cancel` and crash
    end the job, 4 of 4. With `hidepid=2` all is as before the change (overlap after `cancel`, exit 2 after a crash), so no harm and no help. An old qrun reads the
    first two parts and the last one. A name with `unknown` or another boot in the first part would have been worse, so `SPACE` stands beside it.
  - **What else in `src/` reads other processes under `/proc`**, with them hidden (by reading; tried where it says so):
    - `jobs.rs` `group`, `look`: a hidden process is not in the list (2, 4) or has no start (1). If the group exists and shows nobody: an error, nothing is
      signalled, after a crash no job starts. Tried with a root process in the job's group. `has_ended`, `tidy`: ask `kill(PID, 0)` too, so hidden is not gone.
    - `tree.rs` `all`, `look`, `state`: a hidden process is not found and gets no signal of its own. One of another user in a process group of its own is thus
      not named after a crash, and the next job starts beside it (tried, 1 of 1): in the docs, and a ticket,
      `2026-12-29-a-hidden-program-of-another-user-is-not-named.md`.
    - `lost.rs`: looks only for daemons of the same user, which stay visible. A hidden one is not found, which `docs/features/daemon.md` already says of sandboxes.
    - `sandbox.rs` `ancestors`: ends at the first hidden one, so a bubblewrap above that is not recognised. Sees less, signals nothing.
    - `launch.rs`: only `/proc/self/exe`. pueue: `/proc` only for a helper that asks whether a process exists.
  - Without `/proc` no daemon starts (`cannot find this program: no /proc/self/exe available. Is /proc mounted?`, exit 2): tried with a tmpfs over it.
  - **Each new test fails without the change**: with `space` returning nothing, `older_lives` ignored, `SPACE` in the place of `unknown` and the start that could
    not be read counted, on Linux: `a_hidden_boot_is_known_by_its_pid_namespace`, `an_older_qrun_reads_the_name_of_the_directory`, `the_pid_namespace_can_be_read`,
    `only_a_process_that_is_older_than_a_job_shows_that_nothing_was_restarted` and `a_job_is_ended_as_a_whole_where_the_first_process_is_hidden` (exit 5: the job
    lives after `cancel`) all failed.
  - **Checks**: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build` on macOS: clean. `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`:
    exit 0 (task 1385, 273 integration tests). On Linux in the OrbStack machine, `scripts/q run -g qrun-linux -- orb -m qrun-linux setsid -w bash ...` with
    `timeout 600 cargo test --no-fail-fast`: exit 0 (task 1383, 145 unit and 279 integration tests), the new test among them and not skipped.
  - Seen on the way: started with `orb` from a background command and without `setsid`, `no_record_names_a_group_that_must_not_be_ended` failed once, at
    `may_end(own + 1)`. The process group then most likely lies outside the machine and reads as 0. With `setsid -w` it passes. Not touched.
- 2026-12-29: the review rejected the branch. Its reasons, and what was done:
  1. *With the same `BOOT` and another `SPACE` the job counted as gone, so a crash followed by a command under `unshare --pid --fork` overlapped; and `stat` of
     `/proc/self/ns/pid` changes at each look in gVisor.* Such a job is now not known: no signal, exit 2. `space` reads the link. One step further than asked: with
     `hidepid` `BOOT` is hidden, and there the same command would still have overlapped. So another `SPACE` alone means "gone" only on another boot id, or if no process is
     older than the newest record. Rule 1 of the decision and the unit test are corrected.
  2. *Setuid programs are hidden too.* In the docs, for `cancel` and for a crash.
  3. *A hidden program of another user overlaps silently after a crash.* Done here, and the ticket is closed
     (`tickets/done/2026-12/2026-12-29-a-hidden-program-of-another-user-is-not-named.md`, which says why not by `kill(-GROUP, 0)`): some 60 lines that send no signal and run
     only after a crash. The next job waits, and the line names the group. It covers the setuid program of point 2 after a crash as well.
  4. *Two containers that share a `QRUN_HOME`.* Ticket `2026-12-29-containers-that-share-a-queue-overlap.md`.
  - **Tried** in `ubuntu:24.04` containers as before (user `bob`, `root` without a password), `hidepid` 0 and 2, 1 of 1 each:
    `cancel` and crash with the jobs of the entry above: 0 lines during the next job. Crash, then `unshare --pid --fork` as the next command: exit 2, `cannot tell whether
    process group 278 is a job of a daemon that died`; the next command without `unshare` ended the job and ran. Crash with
    `sh -c "timeout 60 su root --session-command='exec sleep 61'; true"`: exit 2 twice, naming the process (0) or the group (1 and 2); after the `kill` of the line the
    next job ran. A setuid program with `set -m; PROG & wait`: ended with 0; with 2 it goes on after `cancel`, and after a crash its group is named.
    A container with `hidepid=2` started again with a hidden process of root under the number of the record, and another inode: the next job ran, that process lived.
  - `cancel` from under `unshare --pid` ends the process group only, on `main` as well (tried with both): in the docs and in the new ticket.
  - **The new test and the changed one fail without the change** (Linux): `a_hidden_process_outside_the_group_of_the_job_is_named_by_its_group`,
    `a_hidden_boot_is_known_by_its_pid_namespace`.
  - **Checks, first run**: Linux (task 1407): exit 0. Mac (task 1406): exit 101, `what_hangs_while_it_ends_is_waited_for_in_all_of_the_time` and
    `a_chain_of_processes_is_ended_though_each_one_found_is_gone`, load average 140. To see whether that is this change: the unit tests 12 times each with the branch and with the
    `src/jobs.rs` and `src/tree.rs` of `main`, in turn (task 1409). Failed rounds: 6 with the branch, 5 with `main`, the same four tests. So not from this change; ticket
    `2026-12-29-four-unit-tests-fail-on-a-busy-mac.md`. Changed after that run: hidden processes are looked for only after a crash (`hold`), not also on `cancel`.
  - **Checks, on the final code**: `cargo build`, `cargo clippy --all-targets -- -D warnings` on both systems, `cargo fmt --check`: clean. `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast`:
    exit 0 (task 1414). Linux, `scripts/q run -g qrun-linux -- orb -m qrun-linux setsid -w bash -lc '... timeout 600 cargo test --no-fail-fast'`: exit 0 (task 1416). After them only this file changed.
    The trials in containers ran before the last small change (`hold` asked first), which changes nothing after a crash; the unit test ran with it.
- 2026-12-29: rejected for the second time. Rebased onto 4b7dddb of 2026-12-29-a-slow-start-of-any-program-silences-the-daemon, which lands before this one. In `end`,
  the look that this branch had before the signal to the job's group is the one in that branch's `kill_group`. The reasons, and what was done:
  1. *An ordinary user under `hidepid=2` still gets the silent overlap from `unshare --user --pid --fork`.* If `/proc/self` is not the own process number and `SPACE` is not
     that of the dead daemon, no number of the records can be used: exit 2, and the line says to run `qrun status` outside of the namespace, not to `kill`. If
     `/proc/1/stat` is hidden too, an empty list of the group proves nothing, and the job is held also then (`View` in `src/jobs.rs`). Where it can be read, the list
     is complete: an empty one is believed, so that a job that is gone does not stop a command from inside.
     `docs/features/daemon.md` names the cases that are not covered, and they are in `tickets/open/2026-12-29-containers-that-share-a-queue-overlap.md`, with a third one
     found while trying them.
  2. *A job that is gone closes the queue, and the line names somebody else's processes.* The family stays known in another namespace; only `Whose::Job` becomes `Unknown`.
  3. *`pidfd_open` refused by a filter*: in the docs.
  4. *The ticket on four unit tests*: load alone is not the cause, a plausible one is named, and it is to be measured again.
  - `Stays::is_there` for `Stays::Hidden` asks `exists(-pgid)`: a hidden group of another user answers EPERM, which counts as there. macOS: `space` is `None`, `from_inside`
    false, and no `SPACE` is in the names, so `family_of` never asks `an_older_process_lives`.
  - **Tried** in `ubuntu:24.04` containers (`--init --cap-add SYS_ADMIN`, `mount -o remount,hidepid=N /proc`), debug build. LOOP writes a line every 0.1 s, the next job
    counts them for 0.7 s. `U` is `unshare --user --map-user=1001 --pid --fork` for `bob`, `unshare --pid --fork` for root.
    - `bob`, `hidepid` 0, 1, 2, `timeout 60 sh -c LOOP`: `cancel`, then the next: 0 lines. `kill -9` of the daemon, then the next: 0 lines. Crash, then `U qrun run`: exit 2 twice, the
      new line; `qrun status` outside ended the job (exit 0), the next one ran. 1 of 1 each.
    - `bob`, crash, the job ends by itself, then `U qrun run`: `hidepid=0` runs; 1 and 2: exit 2 with the line, and the next command outside runs.
    - Root, crash, `U qrun run`, `hidepid` 0 and 2: exit 2, the new line; `qrun status` outside, then the next ran with 0 lines.
    - `U sh -c 'qrun submit -- sleep 30; sleep 1'` with a group of somebody else outside on the job's number (105): the next job ran and the 120 foreign processes lived: root with
      `hidepid` 0 and 2, `bob` with 2, 3 of 3 each. Control, the branch before this change: exit 2 and `kill -s KILL -- -108` (1 of 1).
    - Container started again (`docker kill`, `docker start`) with a group of root on the old number, its first process there or ended, `hidepid` 0 and 2: the next job ran, the group
      lived, 4 of 4. The inode was another one each time.
    - `hidepid=2`, crash, `timeout 60 su root --session-command='exec sleep 61'`: exit 2 twice, group 38 named; after the `kill` of the line, as root, the next job ran. From
      inside `U`: the new line, then `qrun status` outside names the group.
  - **Where qrun holds the queue now, and the way out**: `Outside`: a command outside, which then ends the job, names it, or finds it gone. `Unknown` and `Hidden`: the `kill` of the
    line; both numbers are those of the namespace that the command runs in. One exception, not changed here: daemon and command in the same `unshare --pid --fork` (in the ticket on containers).
  - **Each new test fails without its part** (Linux): `from_inside` always false: `a_command_in_a_pid_namespace_of_its_own_does_not_take_a_job_for_gone`; `Job` also in another
    namespace: that one and `a_job_of_another_pid_namespace_is_told_from_somebody_else`; never `Blind`: that one and
    `a_proc_from_outside_that_hides_processes_proves_nothing`; without the family: `a_hidden_boot_is_known_by_its_pid_namespace`.
  - The trials ran before the last change to the code: the end of the new line ("or says what to do"), comments, and one assertion in a test.
  - **Checks, on the final code**: `cargo fmt --check` on macOS, `cargo clippy --all-targets -- -D warnings` and `cargo build` on both systems: clean.
    Linux, `scripts/q run -g qrun-linux -- orb -m qrun-linux setsid -w bash -lc '... timeout 600 cargo test --no-fail-fast'`: exit 0 (task 1428, 285 integration tests).
    Mac, `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast`: **exit 101** (task 1425) by one test, `input::tests::a_pipe_is_whole_only_once_its_writer_is_gone`
    (`left: Fed, right: Whole`, load average about 80). All others passed, 278 integration tests among them. This is the known race in that test, which is being mended on a
    branch below this one; this branch does not touch `src/input.rs`. The suite was not run again. It has to pass on the Mac once that mend is in the base.
- 2026-12-29: approved with changes in words only: two more cases that are not covered, in `docs/features/daemon.md`, the decision and the ticket on containers, and one comment in `src/jobs.rs`.
- 2026-12-29, closed by the merger: a cancelled job is ended as a whole also where /proc hides processes. Review: approved with changes in words only. Added containers-that-share-a-queue-overlap to what blocks the rehearsal. On top of the stack of four branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 481 passed, 0 failed (task 1452); `timeout 600 cargo test --no-fail-fast` on Linux 488 passed, 0 failed, clippy exit 0 (task 1453).
