---
title: On Linux, start the daemon in the user's systemd also when XDG_RUNTIME_DIR is not set
status: done
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-daemon-of-a-system-service-dies-with-it
rejections: 1
---

## Problem

In a systemd **system** service that runs as an ordinary user (a timer, a CI or agent runner with `User=me`), the daemon becomes part of that service. When the service ends or is restarted, systemd kills the daemon and all jobs, also those that the
same user queued from an ordinary login. `submit` has printed an id and ended with 0. This happens although a user manager runs (`loginctl enable-linger`), so the advice in `docs/installing.md` does not help.

`user_manager_answers` in `src/launch.rs` asks `systemctl --user`. A system service has no `XDG_RUNTIME_DIR`, so that fails, and `way` takes a detached process. `setsid` does not leave the service's cgroup.

To see it on Ubuntu 24.04 (systemd 255), user `u` with linger on and no daemon running:

1. `sudo systemd-run --collect --unit=agent -p User=u sh -c 'qrun status; sleep 600'`; `/proc/DAEMON/cgroup` says `/system.slice/agent.service`.
2. As `u` in a login: `qrun submit -- sleep 12`; 2 s later `sudo systemctl stop agent`.
3. `qrun wait ID`: `killed (exit 137)`, 3 of 3. A `Type=oneshot` service that does `qrun submit -- JOB; sleep 2` loses its job as well, 3 of 3.

With `Environment=XDG_RUNTIME_DIR=/run/user/UID` in the service the job ended with 0, 2 of 2.

## Acceptance criteria

- [x] If `XDG_RUNTIME_DIR` is **not set** and `/run/user/UID` exists and belongs to the caller, `systemctl` and `systemd-run` get it. A variable that is set stays as it is. Both cases above then end with exit 0.
- [x] The log says what was tried by hand on Linux with systemd: the steps above, `sudo -u u`, and cron.
- [x] It is decided, with a record, what happens **without linger**: a daemon that cron started today outlives a logout, and in the user manager it would end with the user's last session. No job that is safe today may be lost by the change.
- [x] Tests and trials that want a detached daemon still get one. They unset both variables today (`env_remove("XDG_RUNTIME_DIR")` in `tests/integration.rs`, and the last lines of `.loop/local.md`), which no longer does it on a machine with systemd.
- [x] Where no user manager runs it stays as it is. `docs/features/daemon.md` ("How it is launched", "Not recognised") and `docs/installing.md` say so in a sentence, with `loginctl enable-linger` as the way out, and that such a daemon also
      keeps the service's limits (by reading only).

## Notes

- A test can check the choice of the folder in a function of its own, given the variable, the uid and the owner.
- `src/launch.rs` is also touched by `2026-12-29-a-command-waits-for-the-lock-without-a-word.md` (`output`) and `2026-12-29-error-lines-that-do-not-name-the-cure.md` (`load`).

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29 (implementer): `src/launch.rs` looks for the user manager in `/run/user/UID` if `XDG_RUNTIME_DIR` is not set, the folder belongs to the user and
  the user has lingering enabled; `systemctl` and `loginctl` together get 10 s. Whoever starts a detached daemon in a system service that kills its
  processes prints one line with the service and the cure. Decision: `docs/decisions/2026-12-29-a-user-manager-nobody-named-counts-only-with-linger.md`.
  - By hand, Ubuntu 24.04, systemd 255, a user made for it, "old" is qrun from before this ticket:

    | Trial | Old | New |
    |---|---|---|
    | linger, `agent.service` makes the first call, job from a login, service stopped | exit 137 | exit 0, 2 of 2, daemon in `user@UID.service` |
    | linger, `Type=oneshot` with `qrun submit -- JOB; sleep 2` | exit 137 | exit 0, 2 of 2; no `XDG_RUNTIME_DIR` in the job |
    | linger, `sudo -u u` and cron | not tried | in `user@UID.service`, exit codes right, nothing said |
    | linger, user manager stopped with SIGSTOP | 91 s (bug hunt) | 10.8 s, detached; in a service the line says that the manager does not answer |
    | no linger, service, user logged in or not | not tried | detached in the service as before, with the line; a second command does not repeat it |
    | no linger, cron while the user is logged in, then a logout | not tried | in `cron.service`, nothing said, exit 5 of the job 20 s after the logout |
    | no linger, a login shell; an `ubuntu:24.04` container | not tried | user unit; detached; nothing said |

  - `loginctl enable-linger` without `sudo` was refused ("Access denied") in a service and in a login made with `su -`, so the line names it with `sudo`. After that a
    service started the daemon in the user manager.
  - By reading only: a detached daemon keeps the service's limits, because it stays in its control group.
  - `a_service_that_starts_the_daemon_ends_no_job` with the old code: exit 137 instead of 3; with the new: 6 of 6.
  - Linux: `cargo test` with a user manager, all passed (279 in `tests/integration.rs`); `cargo test --test integration` in a system service without a user manager, 279 passed.
    After that only the new test was changed (it waits until its job runs) and run again. `cargo clippy --all-targets -- -D warnings` clean.
  - The tests ran in a system service because the CI may be one. There `a_job_keeps_its_project_when_the_folder_is_gone` failed in 1 full run and 3 of 100 rounds: it can delete
    the folder before the job has started, and then the job does not start (by hand on the Mac: 8 of 8). It waits for the start now: 0 of 60.
  - Mac: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean. `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`, twice, under a load of 180 to 280:
    each time 272 of 273 in `tests/integration.rs` passed, and **`no_code_in_a_name_or_a_command_reaches_the_terminal` failed** (jobs 1390 and 1398). It does not touch
    this change: its job ends by itself if the Mac is slow (mended on the branch `2026-12-29-a-script-on-standard-input-never-runs`). Alone it passed 5 of 5.
    The test files that cargo skips after a failure passed in a run of their own (job 1402).
- 2026-12-29 (review, first rejection), the reasons to address:
  1. A service with a `/tmp` of its own works before the change and fails after it (exit 125), and the printed cure causes that. Use the unnamed manager only in
     the same mount namespace, do not offer `enable-linger` otherwise, name a way that works or none, test it and document it. Document what happens if the daemon runs already.
  2. Document that a daemon in the user manager has none of the service's groups, limits and protections, and what the `sudo` command changes; a wrong
     `XDG_RUNTIME_DIR` is not a manager that "does not answer".
  3. Drop the ticket about the test with codes: the same mend is on another branch.
  4. Put the repair of `a_job_keeps_its_project_when_the_folder_is_gone` into a commit of its own.
- 2026-12-29 (implementer, second round): all four done.
  - The review proposed to compare `/proc/PID/ns/mnt`. Tried with a user with UID 1000: `readlink` of the user manager's link gives nothing, because systemd gives
    that manager `CAP_WAKE_ALARM`. The daemon would have stayed in the service for every ordinary user. (The review had tried it with UID 501, whose manager has no
    capability.) `has_the_same_files` compares the number of the mount at `/` in `/proc/PID/mountinfo`, which can be read: 153 in a login, a
    service and the manager, 471 in a service with its own `/tmp`.
  - By hand, Ubuntu 24.04, systemd 255, a user made for it with UID 1000, `systemd-run -p User=`:

    | Trial | Result |
    |---|---|
    | linger, plain service | daemon in `user@1000.service`, nothing said, exit 0 |
    | linger, own `/tmp` (`TemporaryFileSystem=`, and a unit with `PrivateTmp=yes`), job in it | detached in the service, line with `set XDG_RUNTIME_DIR=/run/user/1000 in the service`, exit 0 |
    | the same, job in the home folder, service ends first | exit 137, as the line says |
    | the same with `Environment=XDG_RUNTIME_DIR=/run/user/1000` | nothing said, exit 3 of the job after the end of the service; a job in the own `/tmp`: `cannot start in`, exit 125 |
    | no linger, own `/tmp` | the line names both steps; exit 0; after both steps exit 3 of the job, after the end of the service |
    | no linger, plain service | the line names `enable-linger`; after it the daemon is in `user@1000.service` |
    | own `/tmp` and `KillMode=process` | the job outlives the service, but the job of a second service ran in the `/tmp` of the first; not recommended |
    | a login starts the daemon, then a service with its own `/tmp` | `cannot start in /tmp/ds2w: No such file or directory`, exit 125 |
    | `XDG_RUNTIME_DIR=/nonexistent` in a service | the line ends with `cannot be reached with this XDG_RUNTIME_DIR` |
    | cron with linger; without | in `user@1000.service`; in `cron.service`, nothing said; exit 3 of the job in both |
    | `sudo -u` with linger | in `user@1000.service` |

  - `a_job_whose_folder_only_its_caller_sees_runs_there` without the comparison: exit 1 instead of 0, as the job runs in the folder outside.
  - Full suites, once each, all passed: `scripts/q run -g qrun-linux -- orb -m qrun-linux bash -lc '... timeout 600 cargo test --no-fail-fast'` (job 1413: 147 in `src`,
    280 in `tests/integration.rs`, with a lingering user manager), `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast` (job 1415: 148 and 273).
    `cargo clippy --all-targets -- -D warnings` clean on both, `cargo fmt --check` clean.
  - Not tried: a machine whose `/proc` hides the processes of others (`hidepid`). By reading only: the manager cannot be looked at there, and the daemon stays in the service, with the line.
- 2026-12-29 (second review, approved with changes to the words). What the review tried, with a user with UID 1033 and systemd 255:
  - With 22 settings of a service, the number of the mount at `/` differed exactly when the link `ns/mnt` did.
  - `PrivateTmp=yes` with the job in the service's own `/tmp`: exit 0. User manager stopped: 10.8 s. User manager just restarted, `MainPID` 0, and no `systemctl`: all right.
  - The system's own systemd does not answer either: 20.7 to 20.9 s and no line, the job ran. `ProtectHome=` hides `/run/user`, so the variable does nothing there;
    `ProtectHome=tmpfs` with `BindPaths=/run/user/UID` works, `ProtectHome=yes` with it does not. Both are in the docs now, and the mend is filed as
    `2026-12-29-the-line-about-a-service-names-a-cure-that-does-nothing-there.md`.
- 2026-12-29, closed by the merger: from a system service the daemon starts in the user's systemd if the user lingers. Review: approved with changes to the words in the second round, made. On top of the stack of seven branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 465 passed, 0 failed (task 1424); `timeout 600 cargo test --no-fail-fast` on Linux 467 passed, 0 failed, clippy exit 0 (task 1423).
