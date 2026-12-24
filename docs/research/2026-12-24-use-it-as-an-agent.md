# A job that calls qrun blocks the queue, and one long line defeats the small output

Date 2026-12-24. Track: use it as an agent. The question: when an agent uses every command
with ordinary jobs, what does it get back that is wrong, confusing or too long?

## Answer

Most of it holds (see the end). These do not:

| | What happens | Goes to |
|---|---|---|
| 1 | A job that itself calls `qrun run` in its own group waits for itself, and the group stands still | `2026-12-24-job-that-calls-qrun-hangs.md` |
| 2 | `--tail` counts lines only: one line of 2 MB is printed whole, a progress bar costs 179 KB | `2026-12-24-long-lines-unbounded-output.md` |
| 3 | When the reader of the output goes away, `run` panics and exits 101 for a job that passed | `2026-12-24-closed-pipe-exit-code.md` |
| 4 | An agent's first `status` can answer "no change" without ever having shown the queue | `needs-input/2026-12-24-first-status-shows-no-queue.md` |
| 5 | Small faults: usage errors exit 2, an empty `QRUN_GROUP` is a group of its own, a command with newlines breaks the status table, two facts missing from the docs | `2026-12-24-small-cli-faults.md` |
| 6 | An agent cannot tell from the "queued" note whether the wait is short or long | idea |

Parts 2 and 3 and the signal in part 5 are edge cases 8, 7 and 6 of the
[spec research](2026-12-24-spec-research.md), which had no tickets.

## How this was found

macOS (Darwin 27.2.0), the debug build of `main` at `ac76ecd`, and at `1abbd35` from part 4 on
where it says so; a private `QRUN_HOME`, no config file, group `heavy` with limit 1. Every
output is from a run. Paths of logs are left out.

## 1. A job that calls qrun

`qrun submit -- sh -c "qrun run -- echo inner"`. After 6 seconds:

```
   0 heavy    running     0.2s    5.8s  sh -c 'qrun run -- echo inner'
   1 heavy    queued      5.8s       -  echo inner
```

Task 0 holds the only place in the group and waits for task 1, which waits for that place. A
third job (`echo third`) was still queued when it was given up after two tries of 3 seconds.
Only `qrun cancel 0` ended it. `submit` followed by `wait` inside a job does the same (run
at `1abbd35`: one task running, one queued, until the cancel).

This is easy to reach. The README tells agents to put heavy steps in `qrun run`. Once a project
does that inside a script or a make target, an agent that queues the script, as the same README
says, stops the queue for everyone on the machine. Nothing is printed that says why.

A job can be recognised: qrun chooses the environment it gives to a job. `PUEUE_WORKER_ID` is
there already, but a job in somebody's own pueue has it too, so it does not prove anything.

## 2. Output is bounded in lines, not in size

| Job | Lines | Printed by `qrun run` |
|---|---|---|
| `perl -e 'print "x" x 2000000'` | 1 | 2,000,150 bytes |
| 5000 updates of a progress bar, each starting with `\r`, then `done` | 2 | 179,049 bytes |

What a terminal would still show of the second job is 41 bytes. Minified files, JSON and
download progress look like this. [Goals](../goals.md) lists unbounded output under "Must never
happen", and [run](../features/run.md) promises only a number of lines.

## 3. The reader goes away

```
$ qrun run --tail 20000 -- sh -c 'seq 20000; exit 0' | head -1
qrun: 20000 lines
thread 'main' panicked at .../library/std/src/io/stdio.rs:1168:9:
failed printing to stdout: Broken pipe (os error 32)
```

The exit code of `qrun` is 101, for a job that passed and, with `exit 4`, for one that failed.
With little output it depends on timing: `run -- seq 5 | head -1` gave 0 and the job
`sh -c 'seq 20000; exit 0'` with the default tail, read by `true`, gave 101. `log --print | head -1`
no longer panics (`1abbd35`) but prints `qrun: cannot print the log: Broken pipe` and exits 125.
A shell shows the exit code only with `pipefail`, but the panic text is always there, and it reads
like a crash of the job.

## 4. A first status that shows nothing

Run at `1abbd35`. Two agents, one task running since before both calls:

```
agent A:  ID GROUP    STATE     WAITED     RAN ...
           3 heavy    running     0.3s    0.8s ... sleep 6
agent B:  qrun: no change since 1.0s ago; do not poll, a wait returns when its task is done
```

B had never called `status`. It wanted to know whether the queue was long, was told that it is
polling, and did not learn that anything is running. `status` compares with the last call "by any
caller", which is what the [decision](../decisions/2026-12-24-status-repeat-check.md) of the human
says. The way out, `status --json`, is not named in the line.

## 5. Small faults

- `qrun run cargo test` (no `--`), an unknown option and `qrun wait abc` exit 2. The README says
  that errors of qrun itself exit 125 and that 2 means the daemon cannot be started or reached.
- With `QRUN_GROUP` set but empty, the job goes to a group with no name (`queued task 1 in group `)
  and ran beside a job in `heavy`. `-g ''` does the same.
- A command with newlines (`sh -c 'echo one<newline>echo two'`) takes several lines in the
  `status` table. The new "saved result" line already puts it on one.
- `ran` is 0.1 to 0.3 seconds too long, because pueue looks for finished jobs every 300 ms: 0.3s
  for `true`, 0.6s five times out of five for a job that measured itself at 0.505s. The docs call it
  the job's run time. It matters only to someone who takes a short benchmark's time from it.
- A job that ends by SEGV or TERM is `killed (exit 137)`, like a cancelled one. pueue does not pass
  on the signal, and no doc says so.

## 6. How long is the queue?

The README says to use `run` only when the wait fits inside the harness's limit for one command,
and `submit` otherwise. `qrun: queued task 5 in group heavy` does not help to choose: it does not say
that four jobs are ahead. Finding out takes a `status` call, the call that qrun tries to discourage.

## What held

- Exit codes 0, 2, 3, 127 and 137 of jobs came through, and 130 for a cancel in the queue.
- A `run` killed with TERM after 1 second left its job running. The same command attached to it and got
  its output; the job ran once.
- Quoting: `~`, `*`, an empty argument and both kinds of quote arrived as written; `FOO=1 CMD` sets the
  variable; `-C sub -- ./x.sh` runs in `sub`.
- A `run` returns when its job ends, also when the job left a child behind.
- `status --json` and a `wait` on a finished task take 0.01 s, `run -- true` 0.6 s.
- What qrun adds to a job's output is three lines, one of them on stderr. When output is cut, the path
  of the log is printed twice, in the header and in the result line.
