---
title: Never let two jobs overlap after a daemon crash
status: done
milestone: 1. Agreed behaviour
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-daemon-crash-overlap
rejections: 1
blocked-by: 2026-12-24-typed-pueue-client.md, 2026-12-24-daemon-reduced-priority.md
---

## Problem

When the daemon dies without stopping its jobs (SIGKILL, out of memory, a panic), the job
it was running may live on. The next daemon takes it for dead and starts the next job, so
two heavy jobs overlap ("Must never happen" in `docs/goals.md`). What really happens is
in `docs/research/2026-12-24-built-in-daemon-proof.md`; what has to happen is in
`docs/features/daemon.md` ("After a crash").

## Acceptance criteria

- [x] The daemon is killed with SIGKILL while one job runs and another waits. The first
      job has started a child process of its own. The waiting job does not start before
      all processes of the first job are gone, that is, the ones `cancel` would end.
- [x] The first job is reported as killed, exit 137, both to a `run` that was blocked on
      it and to a `wait` that comes later. The waiting job then runs and is reported as
      usual.
- [x] The same holds when both jobs came from `submit` and nobody was waiting: the next
      command puts it right.
- [x] A process that has nothing to do with qrun is never ended, also when it has been
      given the process id of an old job.
- [x] Each behaviour above has a test on a private daemon, and each fails on the commit
      before the change. What cannot be provoked is unit-tested (`docs/goals.md`,
      "Quality bar").
- [x] The "not yet built" note is gone from "After a crash" in `docs/features/daemon.md`.
- [x] When `daemon/` was deleted under a live daemon and a second one was started, the
      "another daemon is running" message names the pid of the process to end (for
      example kept in `daemon.lock`).
- [x] The same holds when the daemon ends by a panic. pueue then removes `pueue.pid` and
      the socket itself and leaves the jobs running. To provoke it: `chmod 500` on
      `daemon/task_logs` while a job runs in one group, then queue a job in another.
- [x] A process left behind by a job that had already ended well does not keep the next
      daemon from running jobs.
- [x] When a restarted daemon has jobs left to start, every group has the limit from the
      config file (1 if it is not in the file) before any command lets its jobs go on. That
      holds for `status`, `wait`, `log`, `cancel` and a `run` in another group too, not only
      for `run` and `submit` in that group. What these commands do when the config file is
      bad is decided and written in `docs/features/groups.md`; jobs never overlap because
      of it.

## Notes

- `docs/decisions/2026-12-24-crash-fix-in-milestone-1.md`.
- Two building blocks to weigh: a lock on a file that every job inherits from the daemon
  is free only when the last process of the job is gone, and needs no process ids;
  ending those processes needs a record of their process group.
- This is checked on macOS. Linux, with and without systemd, follows in milestone 2.

## Log

- 2026-12-24: filed for milestone 2, together with the upgrade of the daemon.
- 2026-12-24: the human moved it into milestone 1.
- 2026-12-24: from the review of `2026-12-24-built-in-daemon.md`: with `daemon/` deleted
  under a live daemon, the next command starts a second one, and when the old one stops,
  the new one's socket and `pueue.pid` are gone. Every command then fails with "another
  daemon is running", exit 2, until that process is found and killed by hand.
- 2026-12-24: two criteria added from the research on job queues
  (`docs/research/2026-12-24-pueue-faults-that-reach-qrun.md`, parts 3 and 5). The panic was
  run: a new job started in the group of a job that was still alive. The process left
  behind matters if jobs inherit a lock: it holds that lock too. That was not run.
- 2026-12-24: one criterion added (the limit of every group after a restart), passed on by
  the orchestrator from the review of `2026-12-24-config-sets-group-limit.md`, because it is
  the same code. Steps that show the fault: `t = 2` in the config; submit two `sleep 30.N`
  and two different 2-second jobs to `t`; SIGTERM the daemon; set `t = 1`; run
  `qrun status`, `qrun wait 3` or `qrun run -g u -- echo hi`. Each time both 2-second jobs
  start within 10 ms of each other. With `qrun submit -g t -- true` they run one after the
  other.
- 2026-12-24 (implementer): done. Each job writes down its process group before it starts
  (`shell_command`, `src/jobs.rs`), and `qrun daemon` ends the groups of a dead daemon's jobs
  under `daemon.lock`, before pueue starts. Decisions, both to review:
  `2026-12-24-end-jobs-of-a-dead-daemon.md`, `2026-12-24-limit-before-resume.md`.
  - `scripts/q run -g heavy -- cargo test`, rebased on 696a3b7: exit 0, 77 integration tests
    passed, and all unit tests and `tests/q.rs`. `cargo build`,
    `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
  - The new integration tests on the code of 696a3b7: 7 of 7 fail (crash with a blocked `run`,
    crash after `submit`, panic, started but not saved, process left behind, daemon named,
    limits). The one on the process left behind fails there because the crashed job lives on,
    not because of that process: before the change nothing waited for it.
  - `a_process_of_somebody_else_is_never_ended` cannot fail for its own reason on the old code,
    which ended nothing. With the check of the family taken out of `is_job` it fails. The other
    cases of a number that was given out again are unit-tested.
  - Trial: 40 jobs in a group with limit 1, the daemon killed with SIGKILL 40 times at random
    moments, its binary deleted while it ran. First version: no overlap, but 43 starts for 40
    jobs, because a daemon can die between starting a job and saving that. Now such a job is
    noted as killed: 40 starts, no overlap, 12 jobs ok and 28 killed.
  - Not run: anything on Linux. Only `src/jobs.rs` was compiled for it, with clippy, against
    stand-ins for the types of `pueue-lib`. The trial above was run before the rebase.
- 2026-12-24: rejected in review. The reasons, as passed on by the orchestrator:
  1. Any i32 is accepted as the name of a record, so one named `1` can end in `kill(-1)`. Only
     the process check stands in between, and `platform::group` silently drops members it
     cannot read. A job that did `setpgid(0,1)` shared group 1 with launchd, and only the job
     was seen.
  2. Refuse `pgid <= 1` and the daemon's own group, in `Record::read` and right before `kill`. A
     group with a live member that cannot be read is not the job's. Unit-test `0`, `1`, `-1`,
     `-2147483648`, the daemon's own group, and an unreadable member.
  3. `boot()` gives "unknown" when it fails, which matches itself after a restart.
  4. A failed `proc_listpids` reads as "group gone", so the next job starts.
  5. The comment on `family` is wrong: the coalition stays the same across restarts of one
     launchd job.
  6. With `SHELLOPTS=xtrace` exported, the recording lines show up in the job's output.
  7. Nobody has tried what happens when `jobs/` is deleted under a live daemon.
- 2026-12-24 (implementer): what was done about each reason, all in `src/jobs.rs`. The rule now:
  when something cannot be read, no signal is sent and no job starts.
  - 1 and 2: `may_end` refuses 1 and below and the daemon's own group, in `Record::read`, in
    `whose` and in `kill_group`, the only function that sends a signal. A member that cannot be
    read stays in the list, and a group with one, or with a foreign process in it, is not the
    job's. Unit tests: `no_record_names_a_group_that_must_not_be_ended` (0, 1, -1, -2,
    -2147483648, own group), `a_group_that_cannot_be_read_is_not_the_job`,
    `a_process_that_cannot_be_read_is_not_taken_for_a_gone_one` (reads launchd, sends nothing).
  - 3: a boot or family that is not known is `None`, and matches nothing
    (`nothing_is_known_of_a_daemon_whose_boot_is_not`). The session no longer stands in for a
    coalition that cannot be read.
  - 4: an empty list counts as "gone" only if `kill(-pgid, 0)` says so too. `proc_listpids` gave
    0 and no error number for a call that cannot work, so its return value is not enough. No
    test provokes a failing list. A record that cannot be opened is an error too (tested).
  - 5: comment and decision corrected. Nothing rested on it: the coalition is only used to tell
    qrun's processes from those of others.
  - 6: not fixed, named in the decision. `set +x` would change the `SHELLOPTS` that the job
    inherits, and sending the trace elsewhere cannot cover the last line, the `exec`.
  - 7: tried. New jobs end with exit 125 and now say what to do
    (`a_job_does_not_run_when_the_records_were_deleted`). A job that was running is no longer
    known: when the daemon was then killed as well, the next job overlapped with it. That is in
    the decision, and not fixed.
  - Rebased on b024f89. `scripts/q run -g heavy -- cargo test`: exit 0, 44 unit, 80 integration
    and 6 `q.rs` tests passed. `cargo build`, clippy with `-D warnings` and `cargo fmt --check`
    pass. The Linux half passes clippy for `x86_64-unknown-linux-gnu` against stand-ins for the
    types of `pueue-lib`; it was not run. The trial with 40 SIGKILLs was not repeated.
- 2026-12-24 (merger): closed. A new daemon ends the jobs of a dead one before it starts any, and a job whose start was not saved is not run a second time. Review verdict: approve with changes, in the second review (the first rejected it). In the second review 40 SIGKILLs over 60 short jobs and 12 SIGKILLs over 24 jobs of about 20 s, 22 of them ended while they ran, gave no overlap, no double start and no lost job. Not run on Linux; no test provokes a failing `proc_listpids`. After rebase onto `main`: `cargo build`, exit 0; `scripts/q run -g heavy -- cargo test`, `qrun: task 30 ok (exit 0), waited 0.1s, ran 31s`; `cargo clippy --all-targets -- -D warnings && cargo fmt --check`, exit 0.
