---
title: Say that a Linux desktop short of memory can end the daemon and every running job
status: in-progress
milestone: 3. Released
priority: P3
area: docs
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-what-stands-behind-the-command-is-not-queued
rejections: 0
---

## Problem

On Linux with systemd the daemon and all of its jobs are in one control group. `docs/features/daemon.md` says: "When the kernel ends a job because memory is short, the daemon and the other jobs go on." That is so for the kernel. The desktops of
Ubuntu and Fedora also have `systemd-oomd`, which acts earlier and ends a whole control group
([manual](https://github.com/systemd/systemd/blob/main/man/systemd-oomd.service.xml)). Then one hungry job costs the running jobs of all groups. Each says `killed (exit 137)` without a reason. Queued jobs go on.

Seen with the same signal given by hand, 1 of 1, on Ubuntu 24.04 with systemd 255; **not with the real `systemd-oomd`**. With a `QRUN_HOME` of your own, a job in group `a` and one in group `b`, and a second one waiting in `a`:

```
D=$(cat $QRUN_HOME/daemon/pueue.pid)
cg=/sys/fs/cgroup$(cut -d: -f3 /proc/$D/cgroup)      # has to end in run-....service
echo 1 > $cg/cgroup.kill
```

Both running jobs were `killed (exit 137)`; the waiting one started the daemon again and ended `ok`
([finding](../../docs/research/2026-12-30-what-the-daemon-holds-for-everybody.md), part 3).

## Acceptance criteria

- [ ] `docs/features/daemon.md` limits its sentence to the kernel and says what happens if something ends the whole control group.
- [ ] `docs/installing.md`, "Linux and containers", says in a sentence or two what a user of such a desktop sees, and how to find out: `journalctl -u systemd-oomd`.
- [ ] The log says whether the unit should have `ManagedOOMPreference=avoid`, with the reason. Against it: the user's editor or browser is ended in its place, and an older systemd may refuse the property.

## Notes

- `systemd_args` in `src/launch.rs`; [decision](../../docs/decisions/2026-12-24-systemd-unit-leaves-processes-alone.md) on `OOMPolicy`.
- A control group for each job would keep them apart. pueue does not do that.
- Do not provoke a lack of memory on the shared machine.

## Log

- 2026-12-30: filed by the research turn on the pueue boundary.
