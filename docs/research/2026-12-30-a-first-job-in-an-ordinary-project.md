# The first job in an ordinary project: `&&` leaves the queue without a word, and Python's output comes late or never

Date 2026-12-30. Track: use it as an agent. The question: an agent puts `qrun run --` in front of the test or benchmark command of an ordinary
project, written the way agents write it. Does the job get queued, and do the 60 lines it gets back say why a suite failed?

## Answer

| | What happens | Goes to |
|---|---|---|
| 1 | `qrun run -- cd web && ./bench.sh` queues only the `cd`. The benchmark runs outside the queue, beside others, and qrun says `ok (exit 0)` | ticket `2026-12-30-what-stands-behind-the-command-is-not-queued.md` |
| 2 | A Python job that is ended by `timeout` or `cancel` reports `no output`, although it had printed | same ticket |
| 3 | A Python suite that prints can fail without its failure in the last 60 lines | same ticket |

Results, exit codes and the order of the queue were right in every trial.

## How this was found

macOS (Darwin 27.2.0), `target/release/qrun` of `main`, a `QRUN_HOME` of its own, 32 short jobs. Small made-up projects: Node's own
test runner through `npm test`, Python's `unittest`, `cargo test`, `cargo build`, `make -j4`, `deno test`. One agent played the part and knew the docs; no
fresh agent was watched. Not tried: Linux, pytest, Jest and other runners that have to be installed.

## 1. What stands behind `&&`

Agents often write `cd web && npm test` or `source .venv/bin/activate && python bench.py`. With `qrun run --` in front, the shell splits the line at the `&&`
before qrun sees it. Two callers at the same moment, `bench.sh` prints the time, sleeps 2 seconds and prints the time again:

```
$ qrun run -- cd b1 && cd b1 && ./bench.sh        $ qrun run -- cd b2 && cd b2 && ./bench.sh
qrun: queued task 15 in group heavy               qrun: queued task 16 in group heavy, 1 ahead
qrun: no output                                   qrun: no output
qrun: task 15 ok (exit 0), waited 0.1s, ...       qrun: task 16 ok (exit 0), waited 0.4s, ...
b1 start 23:26:13.0                               b2 start 23:26:13.1
b1 end   23:26:15.0                               b2 end   23:26:15.1
```

They overlap: the very thing that qrun is there to prevent. (The second `cd` is there because the first one changes nothing for the caller. In a harness that is in the
right folder already it is not needed.) `qrun run -- source .venv/bin/activate && ./bench.sh` does the same, and the benchmark runs without the
environment. The same calls as `qrun run -- sh -c 'cd b1 && ./bench.sh'` and `qrun run -C b2 -- ./bench.sh` ran one after the other.

- The only signs are `no output` and that the result line stands above the output of the benchmark.
- `cd`, `pushd`, `export A=1`, `set -e`, `ulimit -n 100` and `. .venv/bin/activate` alone all end with `ok (exit 0)`, and the first five of them can have no effect
  as a job.
- `/bin/dash`, the `sh` of Debian and Ubuntu, has no `source` (`source: not found`, exit 127), so there the `&&` stops. `cd` succeeds there too. This was tried with
  the `dash` of the Mac, not on Linux.
- No page says it. The block has "One script for steps that belong together", without the reason, and `docs/using.md` shows `sh -c` only for quoting.

**PROPOSED**, for the human, because no doc calls for it: refuse a command that is nothing but `cd`, `pushd`, `export`, `set`, `ulimit` or `umask` with its arguments, with
exit 125 and a line such as `qrun: "cd" alone does nothing as a job; what stands behind && is not queued: use -C DIR, or sh -c '...'`. A refusal also stops the `&&`, so
the benchmark does not run. For it: the [refusal of a script on standard input](../decisions/2026-12-29-a-script-on-standard-input-is-refused.md) has the same reason, and a call that
works in 0.2.0 is harder to turn into an error later. Against it: `cargo build && ./bench` cannot be seen by qrun at all, so the text is needed in any case.

## 2. and 3. Python

Python keeps what it prints in memory when its output is a file, and writes it when about 8 KB have come together or at its end. A program that is killed never writes it.
`long.py` prints a line every 0.1 s:

```
$ qrun run -- timeout 2 python3 long.py           $ qrun run -- timeout 2 python3 -u long.py
qrun: no output                                   qrun: last 3 of 19 lines        (with --tail 3)
qrun: task 7 failed (exit 124), ...               step 16 ...
```

`qrun log ID --print` of the running job printed 0 lines after 3 seconds, and `cancel` left `no output` as well. So for the job that "may hang", the case for which the block
recommends `timeout 600 CMD`, an agent does not learn how far it came. `PYTHONUNBUFFERED=1` in front of the command does the same as `-u`.

In a suite of 150 tests, each with a `print`, test 5 failed. `unittest` writes its report to stderr at once, and the prints come at the end, behind it. The last 60 lines were
`hello 90` to `hello 149` and the result line `failed (exit 1)`. The report was in the log. With `python3 -u -m unittest` it was at the end, where it belongs.

This is Python's doing and the same behind any pipe or file, so there is nothing to mend in the program. One line in `docs/using.md` is enough.

## What held

- **Why it failed was in the 60 lines** for `npm test` (164 lines in all), `cargo test` (173) and `deno test` (118): these print the failures last. `cargo build`
  with 13 errors showed the last 7 whole and the number of all. `make -j4 -k` had its one error on line 6 of the 60; with more output it would be only in the log.
- Exit codes 1, 2, 101, 124 and 127 came through.
- A `make` target that calls qrun with `+` and `$(MAKE)`: it works, with make's own warning `jobserver unavailable: using -j1`.
- A whole command in quotes, `qrun run -- "echo a && echo b"`: `/bin/sh: echo a && echo b: command not found`, exit 127. Clear enough.
- `npm run watch` never ends by itself. `run` ended by a time limit said that the job goes on and how to end it; `cancel` ended it.

## For the next turn of this track

The three open points of the [turn before](2026-12-28-five-agents-with-only-the-block.md) still stand: they need fresh agents. A fourth: how often does a fresh agent write
`qrun run -- cd DIR && CMD`?
