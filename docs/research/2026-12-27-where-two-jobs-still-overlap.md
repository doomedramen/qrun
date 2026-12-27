# The work of a cancelled `docker run` goes on beside the next job, and a lock file deleted at the wrong moment doubles a job

Date 2026-12-27. Track: races and identity. The question: after the rewrite in milestone 2, where can two jobs of one group still
overlap, or one job run twice or be reported with another job's result?

## Answer

| | What happens | "Must never happen" | How likely | Goes to |
|---|---|---|---|---|
| 1 | `cancel`, or a crash of the daemon, ends `docker run`, but not the container. It works on beside the next job, and nothing says so | overlap | every time, for everybody who runs jobs in containers | ticket `2026-12-27-say-that-a-container-outlives-a-cancel.md`, and an idea |
| 2 | The lock file is deleted while a command holds it or waits for it. The next command locks a new file, and both queue at once: the same request runs twice, or two jobs get one id | doubled job, wrong exit code | very rare: a cache is cleared within that fraction of a second | ticket `2026-12-27-lock-file-deleted-while-in-use.md`, P3 |

Nothing else was found (see "What held").

## How this was found

macOS (Darwin 27.2.0), a copy of the release build of `main` with `src/` as of `0f44ef5`, private folders in `QRUN_HOME`, group `heavy` with
limit 1. Docker is that of OrbStack, image `ubuntu:24.04`.

## 1. A container is not a process of the job

`work.sh` writes a line to a file every 0.5 s for 15 s (`setsid`: 8 s). `next` is a job queued behind it that writes 3 lines, one every 0.5 s. The first job
was ended a second after its first line. The last column counts the lines of `work.sh` after the first line of `next`, up to about a second after the end of
`next`. 0 means no overlap. One run each.

| The first job | Ended by | Lines beside or after `next` |
|---|---|---|
| `work.sh` | `cancel` | 0 |
| `docker run --rm ubuntu:24.04 work.sh` | `cancel` | **6** |
| `docker run --init --rm ...` | `cancel` | **6** |
| `sh -c "cd . && docker run --rm ...; true"` | `cancel` | **6** |
| `docker exec CONTAINER work.sh` | `cancel` | **5** |
| `docker run --rm ...` | SIGKILL to the daemon | **6** |
| `orb -m MACHINE work.sh` (a Linux machine of OrbStack) | `cancel` | 0 |
| `script -q /dev/null work.sh` (a terminal of its own) | `cancel` | 0 |
| Python's `subprocess.run(..., start_new_session=True)` | `cancel` | **5** (`setsid`, documented) |

`cancel` printed `cancelled task ID` each time, `wait` said `killed (exit 137)`, and `docker ps` still showed the container.

Why: the container is started by Docker's own daemon. The job is only the client, which passes signals on, but cannot pass on SIGKILL.
A hung container, the likeliest reason to cancel, stays for ever, and every later benchmark runs beside it.

[cancel](../features/cancel.md) says that all processes of the job are ended and none is alive when the next job starts.
That is true of processes, and a reader takes it for the work. Neither the feature docs nor the README mention containers. The README says that a cancel
is how to stop a job.

What helps:

- By hand: `docker kill NAME` after the cancel, which needs a `--name` in the command.
- **SIGTERM before SIGKILL would help only in part.** Sent to the client by hand, it ended the container with `--init`. Without `--init` the container ran on,
  because process 1 of a container ignores SIGTERM unless it handles it. So this is no reason to reopen
  [the decision against it](../decisions/2026-12-24-which-processes-belong-to-a-job.md).
- A job that ends by itself is no problem: `docker run` ends after its container. `qrun run -- timeout 3 docker run ...` with 8 s of work took
  8.4 s and said `failed (exit 124)`. The container was gone, but the limit did not hold, for the same reason. The README recommends `timeout` for a job that may hang.
- `cancel` could say it: before it ends the job it lists the job's processes, so it can see one called `docker` or `podman`. A proposal, in
  [knowledge](../knowledge.md).

The same must be expected of any work that a job has done by a server: `docker compose`, a command over `ssh` without a terminal, a build daemon. Not tried.

## 2. The lock file can be deleted while it is in use

The lock is a file in the cache, `~/.cache/qrun/lock`. Clearing a cache is something that
"people and clean-up tools do" ([decision](../decisions/2026-12-24-task-numbers-from-a-counter.md)), and
`a_deleted_memory_of_ids_loses_no_job_and_gives_no_id_twice` deletes the lock file too, but while no command runs. `lock` in `src/daemon.rs` opens the file and
waits for the lock. It does not look whether the file is still the one at that path. So whoever holds or waits for a deleted
file is alone with it, and the next command makes a new one.

To see it: SIGSTOP to the daemon, start command A, `rm lock` 0.3 s later, start command B, SIGCONT.

| | Lock file deleted | Not deleted |
|---|---|---|
| `submit` of the same command twice: rounds in which it ran twice | **5 of 5** | 0 of 5 |
| Two different `run`s: rounds in which both got the same id | **8 of 25** | 0 of 5 |

In those 8 rounds one of the two said `task 74 is gone (cancelled or already removed?)`, exit 125, although its job ran. `run` knows the creation time of its
task, so it did not print the other's result. A `wait 74` or `cancel 74` has only the number and can meet the other job (read in the code, not run).
[architecture](../architecture.md) promises that an id never comes to mean another task, also after the cache was cleared.

Without a stopped daemon the lock is held for a moment only: a command that had to start the daemon took 0.07 to 0.10 s in all.
Longer only when the daemon is slow to answer, or while a large log is copied or a job is hard to end. That is why this is P3. It
is a ticket all the same because the cure gets dearer: once strangers have a released qrun, an old and a new version have to agree on the lock file
([architecture](../architecture.md), "Two versions at once").

## What held

- **A daemon that is frozen while jobs are queued.** 40 times (4 queues, 10 rounds each) the daemon got SIGSTOP at a random moment while 12 `submit`s
  were under way, and SIGCONT after 6 s, which is longer than a command waits for an answer. All 480 jobs ran exactly once, and each `submit` ended with 0. This was
  the suspicion: a request whose answer is late is repeated, and the first one could still arrive. How many of the 40 hit the
  request itself was not counted.
- **The records after a crash, read only.** The next daemon takes a job as started but not saved if its record is not older than the queue file. If
  the clock is set back in the milliseconds between the two and the daemon dies there, it would pick wrongly. The same holds if a `cancel` died while it held a
  queued job, and the daemon dies just as that job starts after its 10 seconds: the queue file calls it stashed, so the
  job behind it would be marked as killed, and this one would run again. Each takes two accidents within milliseconds: no ticket.

## Not looked at

- Linux. Part 1 does not depend on the system, and part 2 uses the same code, but neither was run there.
- `docker build`, `docker compose`, Podman, Gradle, Bazel, `ssh`.
- A home folder that several machines share over a network.
