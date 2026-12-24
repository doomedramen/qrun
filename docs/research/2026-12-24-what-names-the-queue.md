# Another `HOME` is another queue, and nothing says so

Date 2026-12-24. Track: job queues. The question: where do task-spooler, nq, GNU `sem` and `flock`
let two jobs overlap or misreport one, and does qrun do the same? Second: what do they
offer against a long or a hung job that holds up the others?

## Answer

| | What | Goes to |
|---|---|---|
| 1 | The usual way these tools let jobs overlap is that two callers are in two queues without knowing it. In qrun a different `HOME` does that | new ticket, P1 |
| 2 | A command that the system would run directly can be too long for qrun, and it learns that only when its turn comes | small faults ticket, 13 |
| 3 | pueue's priority does what `--low` needs. The order in `status`, "N ahead" and dedupe would have to follow | idea, sharpened |
| 4 | A job that hangs holds its group for ever. `timeout` in the command solves it, but nobody tells the agent | idea |

## How this was found

- Issue lists of [nq](https://github.com/leahneukirchen/nq/issues?q=is%3Aissue),
  [task-spooler](https://github.com/justanhduc/task-spooler/issues?q=is%3Aissue) (the fork by justanhduc)
  and util-linux ("flock" in the title): all titles, and 17 issues read. The source of the parts named
  below. None of these tools is on this machine, so what is said of them was read, not run.
- Runs of qrun on macOS (Darwin 27.2.0): the release build in the main checkout at `c5e7080`, with a private
  `QRUN_HOME`, or a private `HOME` in part 1. Nothing was run on Linux.

## 1. What names the queue

| Tool | The queue is named by | So two callers miss each other when |
|---|---|---|
| nq | `NQDIR`, else the current directory ([nq.c](https://github.com/leahneukirchen/nq/blob/master/nq.c)) | they are in two directories |
| `sem` | `--id`, else the terminal ([source](https://github.com/gitGNU/gnu_parallel/blob/master/src/parallel), `$Semaphore::name`); the files lie in the home folder | they are in two terminals |
| task-spooler | `TS_SOCKET`, else a file in `TMPDIR`, else in `/tmp` ([server_start.c](https://github.com/justanhduc/task-spooler/blob/master/server_start.c)) | their `TMPDIR` differs |
| `flock` | the path that the caller gives | they give two paths |
| qrun | `QRUN_HOME`, else `HOME` (`home` in `src/config.rs`), and the group | their `HOME` differs |

Users did meet this, and near relatives of it. Two nq jobs of two users with one `NQDIR` ran at once on one GPU, and both
crashed: the files belong to the user who made them, so the lock of one did not hold up the other
([nq #43](https://github.com/leahneukirchen/nq/issues/43)). A task-spooler queue started from PHP was invisible
from a shell, because systemd had given PHP a `/tmp` of its own
([#65](https://github.com/justanhduc/task-spooler/issues/65)). In
[#68](https://github.com/justanhduc/task-spooler/issues/68) jobs vanish from the list and run on; the reporter
suspects a second server, and the issue is open.

**qrun does it too.** Two `qrun run` at the same moment, the default group, `QRUN_HOME` not set, `HOME` set to
folder `a` for one and `b` for the other:

```
start 18:22:41.698 / end 18:22:44.713    task 0 ok (exit 0), waited 0.3s, ran 3.3s   (HOME=a)
start 18:22:41.698 / end 18:22:44.721    task 0 ok (exit 0), waited 0.3s, ran 3.3s   (HOME=b)
```

Two daemons, each with a "heavy, limit 1", and both reports look normal. A job that sets another `HOME`
and calls `qrun run` in its own group is not refused either: its inner job ran beside it.

- Who has another `HOME`: test suites and scripts that set it to a temporary folder, and agents that are given a
  home of their own to keep their settings apart. How common that is was not measured.
- The docs say "one daemon for each `QRUN_HOME`" ([daemon](../features/daemon.md)) and do not mention `HOME`.
- `TMPDIR`, `XDG_STATE_HOME` and `XDG_CACHE_HOME` make no difference: tried, the second job waited.
- An empty or missing `HOME` makes no difference: Rust's `home_dir` (1.99.1) then takes the folder from the
  user database. A `HOME` that cannot be written to is one clear line, exit 2.

**What it would take:** take the folder of the queue from the user database (`getpwuid`), and `HOME` only where
the user has no entry there, as in some containers. `QRUN_HOME` stays the way to ask for a queue of one's own.
The price: somebody who sets `HOME` to keep a trial apart then lands in the real queue. Printing a note where the two
differ is the weaker choice, since the jobs overlap all the same.

## 2. A command that is too long

task-spooler crashed on long commands ([#24](https://github.com/justanhduc/task-spooler/issues/24)). qrun does
not: one argument of 900,000 characters and 60,000 arguments both arrived whole. But qrun
hands the shell the whole command as one string, with its quoting, and that string can pass the system's limit where the
command itself does not. An argument of 300,000 single quotes ran under `/bin/sh` directly, and with qrun:

```
qrun: task 16 cannot start in /private/tmp/...: Argument list too long
qrun: task 16 not started (exit 125), waited 0.3s, ran 0s, no log
```

The report is right, but it comes after the wait in the queue. On macOS this takes a megabyte. On Linux one
string may have 32 pages ([execve](https://man7.org/linux/man-pages/man2/execve.2.html)), which is 128 KiB with
pages of 4 KiB, so a linter that is given some thousand file names would fail there. That is concluded from the manual
and `shell_command` in `src/jobs.rs`, not run.

## 3. A job that should let others go first

| Tool | Offers |
|---|---|
| nq | nothing; declined as out of scope ([#39](https://github.com/leahneukirchen/nq/issues/39)) |
| task-spooler | `-u` moves one queued job forward, `-U` swaps two ([manual](https://manpages.debian.org/unstable/task-spooler/tsp.1.en.html)); priorities asked for in [#50](https://github.com/justanhduc/task-spooler/issues/50), because moving by hand does not scale |
| `sem`, `flock` | nothing about order is documented |
| pueue | a number for each job, and `switch` |

Tried with the pueue 4.0.5 client on the private queue (`pueue -c QUEUE_FOLDER/pueue.yml`):

- `add --priority=-1`, then an ordinary `qrun submit`: the ordinary job, queued later, started first (18:24:05.464
  against 18:24:06.673). So pueue already does what `--low` needs, and its request has the field.
- `switch` on two queued jobs, with a `qrun wait` blocked on each: they changed places, and each `wait` reported its
  own job. So the way back by hand is not gone, as `docs/knowledge.md` said: the client needs `-c`.
- `status` went on listing by id. The job that would start last stood above those that came before it.

So `--low` is a small change to queueing and a larger one to what is said about the order:

- `status` and "N ahead" have to count by priority, then id. An ordinary job has no low one ahead of
  it, and the number of a low one can grow while it waits.
- Dedupe: an ordinary `run` that attaches to a queued low job would wait behind everybody. It has to raise that job.
- A low job may never start while ordinary ones keep coming.
- It does not help once the long job runs. Nothing here interrupts a running job.
- `mark_killed` in `src/jobs.rs`, for a crash, already goes by priority.

## 4. A job that hangs

A job that stopped itself (`kill -STOP $$`) stayed `running`, with the next one behind it, until `qrun cancel`. Any
job that hangs does the same. A task-spooler user lost a night that way
([#46](https://github.com/justanhduc/task-spooler/issues/46)). `sem --semaphoretimeout` is a warning: with a positive
number it runs the command although the place is taken, so it overlaps by design. `flock -w` limits the wait, not the job.

pueue's author declined a time limit ([#551](https://github.com/Nukesor/pueue/issues/551)): the command can bring its
own. That works here: `qrun run -- timeout 2 sleep 30` ended with `failed (exit 124)`, ran 2.1 s, and the queue went on.
This macOS has `/usr/bin/timeout`; whether older ones do was not checked. Our instructions for agents do not mention it,
and an agent may take the limit of its harness for one on the job, though that ends only the `run`.

## What held

- A caller or daemon that dies: `sem` tells a dead holder by its process id alone, so a new process with the same id
  keeps the place taken. qrun has its own check for this ([daemon](../features/daemon.md), "After a crash").
- `sem` deletes its lock file on release. qrun leaves its own in place. What follows if somebody else deletes it is
  in the [decision on task numbers](../decisions/2026-12-24-task-numbers-from-a-counter.md).
- `exit 300` is reported as 44, as every shell does. That one signal looks like another is in the ticket on small faults.
