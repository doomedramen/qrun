# What the first release fixes for good, and what happens when a second version meets it

Date 2026-12-27. Track: the pueue boundary. The question: once 0.2.0 is on strangers' machines, what can we no longer change because an
installed program depends on it, and what happens at the upgrades people will do, also to a version with another pueue and back?
Builds on [what qrun assumes about pueue](2026-12-24-pueue-boundary.md) and [what breaks if pueue changes](2026-12-25-what-breaks-if-pueue-changes.md).

## Answer

No case was found in which a mix of versions loses a queued job, gives a wrong result or lets two jobs overlap. The release does not have to wait for anything
here. Two things can only be mended *in* 0.2.0, because the old program is the one that fails:

| Part | What we found | Goes to |
|---|---|---|
| 1 | pueue has nothing new since the last look | - |
| 2 | On Linux, a `run` or `wait` that goes on while qrun is upgraded cannot start the daemon again: exit 2, and the queue stands still until the next command | new ticket `2026-12-27-a-wait-that-outlives-an-upgrade-on-linux.md`, P2 |
| 3 | 0.2.0 refuses every daemon with another version number of `pueue-lib`, and no later release can change that, although the messages have not changed in five releases | PROPOSED in [knowledge](../knowledge.md) |
| 4 | The list of what versions share ("Two versions at once") misses eight things, some of them in part, that a command of 0.2.0 or its daemon reads | criterion in `2026-12-26-rehearse-the-release.md` |
| 5 | `status --watch` says `queue empty (no daemon)` while a daemon whose folder was moved runs a job | new ticket `2026-12-27-watch-calls-a-lost-daemon-an-empty-queue.md`, P3 |

## How this was found

`main` at `cf28ea9`, and the installed `qrun` 0.2.0 built from it. For a second version, a copy of the source was built as "0.3.0": its `pueue-lib` calls itself 0.32.1 and has one more
field in each task, and it speaks to 0.32.0 too (`SPOKEN` in `src/pueue.rs`). Nothing of it is in the repository. The two shared a `QRUN_HOME` on macOS (Darwin 27.2.0, arm64). Part 2 ran in the
Linux machine (Ubuntu 24.04, arm64) with a static build of 0.2.0. Upgrades were done as `mv` of a new file over the old one, as the install script is to do it.

## 1. News at pueue

4.0.5 of 2026-11-18 is still the newest release, `main` has no commit after it, and the changelog has an empty heading for 4.0.6. The only issue or change
that moved since is [#691](https://github.com/Nukesor/pueue/pull/691), which is about Windows. So 4.0.5 is the right version to release with.

## 2. The upgrades people will do

| Case | What happened |
|---|---|
| A newer command, the daemon of 0.2.0 still at work | everything works: `status`, `submit`, `wait`, `log`; the waits of 0.2.0 end as usual |
| The daemon stops with a job in the queue, then a command of the newer version | the job runs, right result |
| The same, but back: the queue file of the newer version, a command of 0.2.0 | the job runs, right result; the field that 0.2.0 does not know is ignored |
| Back, with a state in the queue file that 0.2.0 does not know (put in by hand) | the file is kept, the queue is empty, one line says so, as documented |
| A command of 0.2.0 while the daemon of the newer version runs | `run`, `status`, `cancel`: one line, exit 2. `wait` and `log` of a collected job work |
| A `run` of 0.2.0 goes on, qrun is upgraded, then the daemon is killed: macOS | the old `run` starts the *new* daemon, since that is what lies at its path now. With the same pueue that should be fine (not run); with another it cannot talk to it: exit 2 |
| The same on Linux, although the new file is the same version | exit 2, see below |

**Linux.** After the file was replaced, the system gives the path of the running program as `/home/.../qrun (deleted)`, and `definition` in `src/daemon.rs` (`current_exe`) has the daemon started from that:

```
qrun: the daemon is not available: systemd does not start it: Failed to find executable .../bin/qrun (deleted): No such file or directory, log ...
```

Without systemd: `cannot start it: No such file or directory (os error 2)`. Both waits ended so, one for the running job and one for a queued one. Without the replacement both went on: `killed (exit 137)` for the
first, `ok` for the second. [daemon](../features/daemon.md), "When the daemon goes away", promises that a wait starts the daemon again. No job is lost: the next command starts the
daemon, and the queued job ran. It takes an upgrade during a wait and a daemon that dies after it, so it is rare. But the program that fails is the old one: what 0.2.0 does here stays so.

**The queue stands still.** When an old wait has started a daemon that it cannot talk to, nobody resumes the group, which pueue pauses at such a start. The queued job waited until a command of the newer version came. Until then the
line `it ends by itself 10 minutes after its last job` is not true, because a daemon with a queued job does not end.

## 3. The number that 0.2.0 insists on

A daemon greets with the version number of its `pueue-lib`, and a command goes on only if the number is in `SPOKEN`. A newer qrun can list older numbers. 0.2.0 cannot list newer ones. pueue raises the number with every
release:

| pueue | 4.0.0 | 4.0.1 | 4.0.2 | 4.0.3 | 4.0.4 | 4.0.5 |
|---|---|---|---|---|---|---|
| `pueue-lib` | 0.29.0 | 0.30.0 | 0.30.1 | 0.31.0 | 0.31.1 | 0.32.0 |

In all of these the requests, the answers, the state and the task are the same (`message/`, `state.rs` and `task.rs`: only comments and paths of imports differ, in GitHub's comparison of the tags). So the next qrun with a
newer pueue will most likely be refused by 0.2.0 without need. Who notices: a wait that went on through the upgrade and lost its daemon, and a machine with two installations of different
age. It is safe, since nothing is sent and nothing runs, but an agent gets exit 2 for each command.

Only the newer side can know whether the two fit. A way that needs almost nothing in 0.2.0: a daemon writes the numbers it can serve into a file beside its socket, and a command that does not know the greeting looks there for its own.
Every later release could then decide. It has to be in the first release to be of use. Not tried. Refusing always is the
[decision](../decisions/2026-12-24-daemon-ends-itself-when-idle.md) of today, so it is proposed and not planned.

## 4. What later versions have to keep

"Two versions at once" in [architecture](../architecture.md) lists most of it. Read in the code, these are missing there or named only in part, and a later version that changes one of them breaks 0.2.0 or is broken by it:

| What | Who depends on it |
|---|---|
| Where the folders lie: `~/.cache/qrun`, `~/.local/state/qrun`, and `daemon/` and `logs/` in `QRUN_HOME` | everything. Another place is a second queue |
| `socket` and `shared_secret` in the daemon's folder | every command, to reach the daemon |
| `task_logs/ID.log` | a command reads the output from the file, not from the daemon (`output` in `src/pueue.rs`) |
| `state.json`, by that name | the next daemon, whichever version starts it |
| `pueue.pid` is there: the daemon before was killed | the next daemon (`run` in `src/daemon.rs`) decides by it between killed and unknown results |
| The beginnings `qrun: ` and `qrun note: ` of lines in `daemon.log` | the command that starts a daemon prints them; on macOS an older one can start a newer daemon (part 2) |
| Every value in `[groups]` of the config file is a whole number | 0.2.0 refuses the file otherwise (`group gpu needs an integer limit >= 1`, exit 125). An option for a group needs a table of its own: unknown tables and names are ignored (tried) |
| The name of the program is `qrun` or begins with `qrun-` | a lost daemon on Linux is found by it (`src/lost.rs`) |

What may change freely: `status-last` (a file that cannot be read counts as none), `pueue.yml` and `launchd.plist` (written anew), and the text of all output, which 0.2.0 does not promise.

- **The lock.** `2026-12-27-lock-file-deleted-while-in-use.md` thinks of another place for the lock. After the release that is still possible, if a newer command takes the old lock as well, always in the same order. A note
  is in the ticket.
- **Nothing tests two versions.** The suite has only one ([daemon](../features/daemon.md), "Not tested"). From 0.2.0 on there is a released binary to try against. The steps of part 2 are now asked for in `docs/releasing.md`.

## 5. What the new code takes for granted

- `src/watch.rs` takes "nothing listens" for "no daemon". With the daemon's folder moved while a job ran, `status --watch` showed `qrun: queue empty (no daemon)`, and `status`
  at the same moment named the process that still runs, exit 2. With a daemon of another version the watch ends with the line about it, as documented.
- `src/waited.rs` asks the daemon for nothing but the list of tasks. Its files made no difference between the two versions.
- `src/stopped.rs` says `task N goes on` without asking. Read, not tried: with a dead daemon the task goes on only once the next command has started one.

## Still uncertain

- A real other pueue: only the number and one field were changed here. A new state or request would show more.
- `cargo install` as the way to upgrade on Linux: it should do the same as `mv`. Not run.
- Intel Macs, and Linux with glibc.
