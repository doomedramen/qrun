# A cancelled job goes on beside the next one if it uses `timeout` or cargo-nextest

Date 2026-12-24. Track: races and identity. The question: when `cancel` says that a job is cancelled, or
a job is reported as killed after the daemon died, has its work really stopped before the next job starts?

## Answer

Not always. qrun ends the process group of the job. Some ordinary tools give what they start a group of its
own, and that part of the job goes on while the next job of the group runs. That is "Overlap past the
limit" in [goals](../goals.md), and both reports look normal.

The docs know that a job can leave its process group, but only as something done on purpose, with `setsid` or
`set -m` ([daemon](../features/daemon.md), "What a job leaves running"). Here nobody asked for it.

## How this was found

macOS (Darwin 27.2.0), a debug build of `main` at `15d6248`, a private `QRUN_HOME`, group `heavy` with limit 1.
`work.sh` writes a line to a file every 0.5 s for 12 s. `next` is a job queued behind it that writes 3 lines,
one every 0.5 s. `timeout` is that of Homebrew (GNU). The first job was ended after 1 to 3 s. The last column counts the lines of `work.sh` that came
after the first line of `next`. 0 means no overlap.

| The first job | Ended by | Lines beside `next` |
|---|---|---|
| `sh -c "work.sh; true"` | `cancel` | 0 |
| `sh -c "timeout 20 work.sh; true"` | `cancel` | **3** |
| `sh -c "timeout 20 work.sh \| cat"` | `cancel` | **3** |
| `sh -c "cd . && timeout 20 work.sh"` | `cancel` | **4** |
| `timeout 20 work.sh` | `cancel` | 0 |
| `sh -c "timeout --foreground 20 work.sh; true"` | `cancel` | 0 |
| `cargo test`, with a test that runs `work.sh` | `cancel` | 0 |
| `cargo nextest run`, the same test | `cancel` | **3** |
| `sh -c "timeout 20 work.sh; true"` | SIGKILL to the daemon | **4** |
| `sh -c "timeout 20 work.sh; true"` | SIGTERM to the daemon | **4** |

One run each. The first `timeout` case was also run as a script, with GNU `timeout` and with the one of
macOS (`/usr/bin/timeout`): the same. `cancel` printed `cancelled task ID` each time, and after the daemon had died the job was
reported as `killed (exit 137)`.

## Why

`timeout` moves itself to a new process group, so that it can signal all of what it started. As the whole
command of a job it is the leader of the job's group already, and nothing changes. Below a shell it leaves:

```
  PID  PPID  PGID
26133 84178 26133 sh -c timeout 20 work.sh; true
26172 26133 26172 timeout 20 work.sh
26206 26172 26172 /bin/sh work.sh
```

cargo-nextest makes [a process group for each test](https://nexte.st/docs/design/architecture/signal-handling/)
and passes signals on to them. SIGKILL cannot be passed on, and that is what qrun sends.

What goes on is bounded with `timeout` (by its own limit), but not with nextest. A hung test, the likeliest
reason to cancel, stays for ever.

## What would fix it

The processes can still be found through their parents at the time of the cancel. Tried by hand, with
`timeout` and with nextest: SIGSTOP to the job's group, collect all descendants of its first process with
`pgrep -P`, SIGKILL to them, then `qrun cancel`. Both times 0 lines beside `next`.

- After SIGKILL to the daemon the descendants of the first process were still all there (3 of 3), so the next
  daemon could do the same. After SIGTERM pueue has killed the first process itself, and the others have lost
  their parent. On macOS they still have the daemon's coalition (`family` in `src/jobs.rs`); read, not tried.
- What a job has detached on purpose is a descendant too, as long as the process that started it lives. Whether
  `cancel` may end it has to be decided.
- On Linux without systemd, a qrun inside a job starts the daemon of another `QRUN_HOME` as its child. That
  daemon must not be ended. Read in the code, not tried.

## Not looked at

- Linux. GNU `timeout` was run on macOS only.
- A job that ends by itself: `timeout` and nextest wait for what they started. If the first process is ended by
  something else, such as a crash, the same gap is there.
