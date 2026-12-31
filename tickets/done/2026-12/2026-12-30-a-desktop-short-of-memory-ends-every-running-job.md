---
title: Say that a Linux desktop short of memory can end the daemon and every running job
status: done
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

- [x] `docs/features/daemon.md` limits its sentence to the kernel and says what happens if something ends the whole control group.
- [x] `docs/installing.md`, "Linux and containers", says in a sentence or two what a user of such a desktop sees, and how to find out: `journalctl -u systemd-oomd`.
- [x] The log says whether the unit should have `ManagedOOMPreference=avoid`, with the reason. Against it: the user's editor or browser is ended in its place, and an older systemd may refuse the property.

## Notes

- `systemd_args` in `src/launch.rs`; [decision](../../docs/decisions/2026-12-24-systemd-unit-leaves-processes-alone.md) on `OOMPolicy`.
- A control group for each job would keep them apart. pueue does not do that.
- Do not provoke a lack of memory on the shared machine.

## Log

- 2026-12-30: filed by the research turn on the pueue boundary.
- 2026-12-30: done, text only. `docs/features/daemon.md` limits its sentence to the kernel and has the other case beside it, also under what no test shows; `docs/installing.md` has a paragraph under
  "Linux and containers".
  - **`ManagedOOMPreference=avoid`: no, the unit should not have it.** It frees no memory, so `systemd-oomd` ends the next group in its place, which is the user's editor or browser with unsaved work,
    while a job can be run again. The job that needs too much memory would be the one that is spared. By its manual it counts against memory pressure and not against a full swap, so it would not even
    be a promise. And an older systemd (qrun takes 243 and newer) may refuse the property; then the unit does not start at all. What would help is a control group for each job, which pueue does not do.
  - Evidence: that of the finding (`cgroup.kill` by hand, 1 of 1, Ubuntu 24.04, systemd 255). Nothing was tried again, no lack of memory was provoked, and the real `systemd-oomd` is still not tried; the manual
    was not read again either, because the page could not be fetched.
  - Check for all three tickets of this branch: `cargo test --test docs`, 5 passed. No code changed here.
- 2026-12-31: closed by the merger. The docs for users and the block for agents say what stands behind `&&`, where a job's environment is written, and what a Linux desktop short of memory can end. Stack checked at 1e0c3b9: macOS 539 and Linux 547 passed, 0 failed. Review: approved.
