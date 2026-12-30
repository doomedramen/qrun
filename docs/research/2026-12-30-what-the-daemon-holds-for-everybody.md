# The daemon keeps every job's environment on disk, and all jobs in one group of systemd

Date 2026-12-30. Track: the pueue boundary. The question: all jobs of a user go through one daemon and one queue file. What does that mean for a stranger in the first days
that no page says? Builds on [what 0.2.0 fixes for good](2026-12-27-what-0-2-0-fixes-for-good.md) and [the bug hunt](2026-12-29-bug-hunt-before-the-first-release.md).

## Answer

No wrong result, no lost and no doubled job was found. Two things are missing in the docs:

| Part | What was found | Goes to |
|---|---|---|
| 1 | pueue has nothing new, and `cargo deny` reports no advisory beyond the exceptions we know | - |
| 2 | The whole environment of a job, tokens included, is written to `state.json` and stays there until the result is read, or for 7 days (the 7 days are from the docs, not tried). A copy that is set aside as unreadable is never deleted. No page for users says so | new ticket `2026-12-30-a-jobs-environment-is-written-to-disk.md`, P2 |
| 3 | On Linux with systemd the daemon and all jobs are one control group. What ends such a group, as `systemd-oomd` of the Ubuntu and Fedora desktops does when memory is short, ends the daemon and the running jobs of every group | new ticket `2026-12-30-a-desktop-short-of-memory-ends-every-running-job.md`, P3 |

## How

macOS 27.2 (arm64) with a copy of the release build in the main checkout. Ubuntu 24.04, systemd 255, in the machine `qrun-linux`, with a debug build of `38d8d39`. Each with a `QRUN_HOME`
of its own. No load test, no suite.

## 1. News at pueue

4.0.5 of 2026-11-18 is still the newest release and `main` has no commit after it. Of the issues and changes only [#691](https://github.com/Nukesor/pueue/pull/691) (Windows) has moved since
November. The repository is not archived. `cargo deny check advisories`: ok, with the exceptions in `deny.toml`.

## 2. The environment of a job on disk

pueue saves each task with its environment. qrun hands over all variables of the caller, because the job needs them.

```
MYSECRET=hunter2 qrun submit -- true
grep -rl hunter2 $QRUN_HOME        # daemon/state.json
```

| When | Is it there? |
|---|---|
| The job has ended, nobody has read the result (macOS, Linux) | yes |
| The daemon was ended after that (Linux) | yes |
| `qrun wait ID` has printed the result (macOS) | no, in no file below `QRUN_HOME` |
| The queue file could not be read and was set aside (Linux; one word in it changed by hand) | yes, in `state.json.unreadable-...`, which [is never deleted](../features/daemon.md) |

The file has mode 0644 or 0664, in a folder with 0700, so other users cannot read it. Root, a backup and a tool that copies the home folder can. That is no fault: pueue needs the variables to
start the job later, also after a restart. But who exports a token in the shell does not expect it in a file. [log](../features/log.md) says of the logs that they can hold secrets, and in half a
sentence that pruning removes the environment too. `docs/using.md` and `docs/installing.md` say nothing.

## 3. One control group for all jobs

`systemd-run --user` gives the daemon a unit, and all jobs run in it: `cgroup.procs` listed the daemon and the processes of two jobs in the groups `a` and `b`. The unit has `OOMPolicy=continue`, so when the
*kernel* ends one process, the others go on ([decision](../decisions/2026-12-24-systemd-unit-leaves-processes-alone.md)). `systemd-oomd` works in another way: it
[picks a control group and sends SIGKILL to all processes in it](https://github.com/systemd/systemd/blob/main/man/systemd-oomd.service.xml). It comes with the Ubuntu desktop (`ubuntu-desktop-minimal` depends on it in
24.04), and [Fedora turns it on for slices](https://src.fedoraproject.org/rpms/systemd/blob/rawhide/f/10-oomd-per-slice-defaults.conf).

What that does to qrun was tried by hand, with the same signal to the same processes: `echo 1 > cgroup.kill` in the daemon's own unit, 1 of 1.

- Job 0 in group `a` and job 1 in group `b`: both `killed (exit 137)`.
- Job 2, queued in `a`: its `run` started the daemon again, and the job ran, `ok`.

So the queue holds and every result is right, but a job that needs little memory dies with the one that needs much, and the line gives no reason. A stranger will look for the fault in qrun.

**Not tried: the real `systemd-oomd`.** It is not in the machine, and to provoke it takes a machine that runs out of memory. Which group it picks there is read in its manual, not seen.

`ManagedOOMPreference=avoid` in the unit is accepted by systemd 255 for a user's unit (the mark `user.oomd_avoid` was on the group). It is no clear gain: the next one to be ended is then the user's editor or browser. The
manual says that it counts against pressure and not against a full swap. An older systemd (qrun takes 243 and newer) may not know the property. The cure that fits is a control group for each job, which pueue does not do.

## What held

- Ten `run`s that wait, each with 64 KB of environment: the daemon used 0.16 s of CPU in 3 s. With 4 KB: 0.06 s. `status --json` took 0.01 s.
- Group names with a space, a slash or an umlaut; variables with a dot, a dash, a line break or a shell function in them; `{{ }}` and `{% %}` in a command; a command of two lines; a zero byte in the output; no `HOME`.
- A job whose folder is deleted while it waits: `not started`, with the folder in the line.
- The daemon killed with SIGKILL while one job ran and one waited (macOS): the first `killed`, the second `ok`.

## Open tickets looked at

Tried again and still so: `2026-12-29-foreign-folders-in-the-daemons-jobs-are-deleted.md`, `2026-12-29-log-of-a-queued-job-shows-an-older-jobs-output.md`, `2026-12-29-help-leaves-arguments-without-a-word.md`. Still
so by reading: `2026-12-29-errors-send-an-agent-to-a-status-without-ids.md`, `2026-12-29-the-last-look-leaves-out-the-jobs-own-group.md`, `2026-12-29-what-the-docs-say-about-harnesses.md`. Two tickets on the lines for a
full disk became one. Three tickets named exit 2 for a daemon that cannot be reached, which is 125 since `fdc71b3`; they are put right.
