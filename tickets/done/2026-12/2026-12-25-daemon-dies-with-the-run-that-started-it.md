---
title: On Linux without systemd, keep the daemon out of the process tree of the run that starts it
status: done
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-daemon-dies-with-the-run-that-started-it
rejections: 0
blocked-by: 2026-12-24-linux-daemon-outlives-its-caller.md
---

## Problem

Where no systemd user manager answers, as in most containers, `detached` in `src/launch.rs` starts the daemon with
`setsid`, but as a direct child of the calling `qrun`. While that `run` or `wait` blocks, the daemon and all
running jobs are its descendants.

Claude Code (since 2.1.257) and Gemini CLI end a command together with all its descendants, also those in another
session. So when a harness stops that one `run`, at a time limit or because the user interrupts, the daemon
ends and every running job is killed, those of other agents too. `docs/features/run.md` ("Errors") promises
that the task goes on when `run` is killed, and `docs/goals.md` names a lost job under "Must never happen".

Shown on macOS with the Linux process tree built by hand, once with the steps of Gemini CLI 0.74.1 and once
with Claude Code 2.1.355 itself: `docs/research/2026-12-25-when-a-harness-stops-a-wait.md`, part 1. Not tried on
Linux. With a process between that ends at once ("two forks"), daemon and jobs survived both.

To see it on macOS (`Q` is the built `qrun`, `QRUN_HOME` a folder of your own; the same tree as on Linux):

```python
import os, time
if os.fork() == 0:
    os.setsid()
    os.execv(Q, [Q, "daemon"])
time.sleep(1.5)
os.execv(Q, [Q, "run", "--", "sh", "-c", "sleep 20; exit 4"])
```

Queue a second job in another group with `qrun submit`, collect all descendants of this process with
`pgrep -P`, send them TERM and, 200 ms later, KILL. `qrun wait` then says `killed (exit 137)` for both jobs.

## Acceptance criteria

- [x] First, shown on Linux without a user manager (`.loop/local.md` says how): the parent of the daemon while the
      first `run` waits, and what the steps above do to both jobs. The log has the commands and their output.
- [x] A detached daemon is no descendant of the command that started it, from the moment that command goes on.
      The same holds for a daemon that a blocked `run` or `wait` starts again.
- [x] A daemon that ends at once is still noticed as fast, and reported in the same words, as today:
      `src/daemon.rs` learns it from the `Child` that `detached` returns.
- [x] No zombie process is left behind while the `run` waits.
- [x] The check for a sandbox that would kill the daemon, from the ticket in `blocked-by`, still works.
- [x] A test on Linux ends the first `run` and all its descendants. The daemon and a second job go on. It fails on
      the commit before the change.
- [x] `docs/features/daemon.md`, "How it is launched", says it and names the test.

## Notes

- launchd and systemd start the daemon as a child of their own, so they are not affected. With launchd, Claude Code
  stopped the `run` that had started the daemon, and daemon and job went on.
- In a container whose process 1 does not collect ended processes, a daemon that ends stays as a zombie. Its
  process id then still exists: check that nothing takes it for alive.

## Log

- 2026-12-25: filed from the research turn on agent harness conventions.
- 2026-12-25, implementer. **Shown first**, on Linux (`qrun-linux`, Ubuntu 24.04) without a user manager, debug build of
  ff0a3a3. A script ran `env -u XDG_RUNTIME_DIR -u DBUS_SESSION_BUS_ADDRESS qrun run -g a -- sh -c 'sleep 8; exit 4'`, then
  `qrun submit -g b -- sh -c 'sleep 8; exit 5'`, collected all descendants of the `run`, sent them and it TERM and,
  200 ms later, KILL, and waited for both jobs:

  ```
  run is 824189 | daemon 824191 has parent 824189 = qrun run -g a -- sh -c sleep 8...
  descendants of run: qrun daemon, and the processes of both jobs
  daemon after it: gone
  wait 0 -> 137 qrun: task 0 killed (exit 137), waited 0.3s, ran 2.6s
  wait 1 -> 137 qrun: task 1 killed (exit 137), waited 0.1s, ran 0.8s
  ```

  The same script with the change:

  ```
  run is 829681 | daemon 829684 has parent 1 = /sbin/init
  descendants of run: []
  zombies below run: []
  daemon after it: lives
  wait 0 -> 4 qrun: task 0 failed (exit 4), waited 0.3s, ran 8.2s
  wait 1 -> 5 qrun: task 1 failed (exit 5), waited 0.1s, ran 8.3s
  ```
- **What changed.** The command starts `qrun detach-daemon` (hidden), which starts the daemon, waits for it and prints
  how it ended. `Starting` in `src/launch.rs` takes the place of the `Child`. It ends and collects that process before
  the command goes on, and the daemon falls to process 1. Why not two forks: [decision](../../docs/decisions/2026-12-25-a-parent-for-a-daemon-that-starts.md).
  If the daemon has logged a reason by the time its end is seen, that reason is printed: the log is now read again then.
- **Tests**, both only on Linux: `a_harness_that_ends_a_command_with_all_its_descendants_ends_no_job` (a first `run`, then a
  blocked `wait` that starts the daemon again; also no zombie below them) fails on the sources of ff0a3a3 with the daemon
  in the list of descendants. `a_detached_daemon_that_ends_without_a_word_is_noticed_at_once` passes before and after.
- **As fast**, three starts each, old and new in turn: an end at once was reported after 32, 39, 44 ms (old) and 31,
  42, 25 ms (new), each time `it ended at once (exit status: 125)`. A normal start took 23, 29, 28 ms and 30, 37, 36 ms.
- **Killed while the daemon starts** (KILL, 12 rounds each). Only the command: no `detach-daemon` was left, and the next
  command had a daemon in at most 35 ms. Only `detach-daemon`: the command went on, or, if the daemon had not been reported yet,
  said `it ended at once (signal: 9 (SIGKILL))`; the next command always worked.
- **A process 1 that collects nothing** (`unshare -Urpf --mount-proc`, process 1 is `sleep`): after `kill -9` the daemon stayed
  as `Zs`. The blocked `run` started a new one and reported 137, the second job ended with its own exit 5, and a new `run` worked.
  Nothing takes the zombie for alive: `alive` in `src/daemon.rs` asks the lock, `pueue.pid` is removed before pueue looks at it,
  and `src/jobs.rs` leaves out processes in state `Z`. With `qrun wait`
  itself as process 1, the daemon that it had started was collected after `kill -9`. One from an earlier `submit` stayed a zombie, as before.
- 2026-12-25: **Checks.** `scripts/q run -g heavy -- cargo test` on macOS: 157 and 4 passed, 0 failed (task 430). On Linux, each through
  the queue: `cargo test` with a user manager, 153 and 4 passed (task 435), and under
  `env -u XDG_RUNTIME_DIR -u DBUS_SESSION_BUS_ADDRESS`, 153 and 4 passed (task 439). The tests of the sandbox check
  (`no_daemon_is_started_in_a_sandbox_that_would_kill_it`, `a_session_in_a_sandbox_starts_a_daemon_and_says_that_it_ends_with_it`) are
  among them, unchanged. `cargo build` and `cargo clippy --all-targets -- -D warnings && cargo fmt --check` pass on macOS, and
  clippy on Linux too.
- 2026-12-25: the runs above were before the rebase onto a `main` with other code changes (9cd738d). On the rebased code, through the queue: `cargo test`
  on macOS, 162 and 4 passed (task 443), and on Linux without a user manager, 158 and 4 passed (task 446).
- 2026-12-25, merger. Reviewed and approved, no follow-ups. A detached daemon is now started through `qrun detach-daemon`, so it is
  out of the process tree of the command that started it. Rebased onto `main` (43982f3): `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0, 167 and 4 passed (task 454), on macOS. Linux was not run again here. Closed.
