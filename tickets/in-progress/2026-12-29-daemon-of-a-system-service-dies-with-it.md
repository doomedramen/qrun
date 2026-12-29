---
title: On Linux, start the daemon in the user's systemd also when XDG_RUNTIME_DIR is not set
status: in-progress
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-daemon-of-a-system-service-dies-with-it
rejections: 0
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

- [ ] If `XDG_RUNTIME_DIR` is **not set** and `/run/user/UID` exists and belongs to the caller, `systemctl` and `systemd-run` get it. A variable that is set stays as it is. Both cases above then end with exit 0.
- [ ] The log says what was tried by hand on Linux with systemd: the steps above, `sudo -u u`, and cron.
- [ ] It is decided, with a record, what happens **without linger**: a daemon that cron started today outlives a logout, and in the user manager it would end with the user's last session. No job that is safe today may be lost by the change.
- [ ] Tests and trials that want a detached daemon still get one. They unset both variables today (`env_remove("XDG_RUNTIME_DIR")` in `tests/integration.rs`, and the last lines of `.loop/local.md`), which no longer does it on a machine with systemd.
- [ ] Where no user manager runs it stays as it is. `docs/features/daemon.md` ("How it is launched", "Not recognised") and `docs/installing.md` say so in a sentence, with `loginctl enable-linger` as the way out, and that such a daemon also
      keeps the service's limits (by reading only).

## Notes

- A test can check the choice of the folder in a function of its own, given the variable, the uid and the owner.
- `src/launch.rs` is also touched by `2026-12-29-a-command-waits-for-the-lock-without-a-word.md` (`output`) and `2026-12-29-error-lines-that-do-not-name-the-cure.md` (`load`).

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
