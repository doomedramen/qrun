# Our example of a comparison hides a failure, and three rounds are too few

Date 2026-12-30. Track: Benchmark isolation. The question: an agent has to compare two versions of a program and does what the README says. Can it
trust the number it gets? Builds on the finding on [builds beside the benchmark](2026-12-27-a-build-beside-the-benchmark.md), which gave the README its section
"Benchmarks you can trust".

## Answer

The advice is right: one job, and in turns. The line that shows it is not good enough:

`qrun run -- sh -c 'for i in 1 2 3; do ./old; ./new; done'`

1. **It hides a failure.** If `./old` fails each time, or is not there, the job still ends with `ok (exit 0)`.
2. **It prints no time**, unless the programs do so themselves. The agent then has only `ran`, one number for all six runs.
3. **Three rounds are too few on a busy machine.** The same program compared with itself in this way differed by more than 5 % in 24 of 40 comparisons, and by more than 10 % in 15.
4. **`ran` is no measure for a comparison of short jobs.** It moves in steps of 0.3 s: 1.15 s and 1.20 s became `1.2s` and `1.5s`. The README calls it "the time of the job", and no page for users says more.

1 to 4 are a ticket, words only: `2026-12-30-the-readmes-comparison-hides-a-failure.md`. The block for agents needs no change.

## How it was tried

Apple M2 Pro (6 fast and 4 slow cores), macOS, qrun 0.2.0 with a `QRUN_HOME` and so a daemon of its own. Other projects worked on the machine all the time; the load average (1 minute) stands
beside each trial. hyperfine and Criterion are not installed here and were read about only. Linux was not tried.

## 1 and 2. The line as it stands

Load 8. `bad` is a script that ends with exit 3, `good` one that sleeps 0.3 s:

| Command | Result line |
|---|---|
| `sh -c 'for i in 1 2 3; do ./bad; ./good; done'` | `no output`, `ok (exit 0)`, ran 1.2s |
| the same with `./missing`, which does not exist | three lines `No such file or directory`, `ok (exit 0)` |
| `sh -ec 'for i in 1 2 3; do ./bad; ./good; done'` | `failed (exit 3)` |

qrun is right in each case: the exit code of a loop is that of its last command. But a version that crashes at once looks like a very fast one. hyperfine has an option to
ignore a failure, `--ignore-failure`, and a warning for who uses it ([source](https://github.com/sharkdp/hyperfine/blob/master/src/output/warnings.rs)), so a loop in place of hyperfine loses that protection.

This line does all of it, tried with `sh` of macOS and with `dash`:

`qrun run -- sh -ec 'for i in 1 2 3 4 5 6 7 8 9 10; do /usr/bin/time -p ./old; /usr/bin/time -p ./new; done >/dev/null'`

It prints 60 lines, three for each run, which is exactly what `run` shows without `--tail`. `>/dev/null` takes away what the programs print to stdout; what they print to stderr would push the
first rounds out. With the name of the version before each run it is 80 lines, and the first rounds are cut. `/usr/bin/time` is missing on Ubuntu and Debian, as `docs/agents.md` says.

## 3. A program compared with itself

One job ran the same program 240 times in a row, on one thread, 63 s in all, load 8.6 to 14.7. One run took 0.19 to 0.65 s on the clock (median 0.25) and 0.19 to 0.24 s of CPU (median 0.21).
The series was then cut into pieces of 6 or 20 runs, and each piece read as if it were a comparison of A with B in turns. The right answer is 0 %.

| Rounds | Measure | Comparisons | Off by more than 5 % | by more than 10 % | Worst |
|---|---|---|---|---|---|
| 3 | mean of the clock | 40 | 24 | 15 | 45 % |
| 3 | median of the clock | 40 | 17 | 8 | 44 % |
| 3 | mean of the CPU time | 40 | 1 | 0 | 6 % |
| 10 | mean of the clock | 12 | 3 | 1 | 15 % |
| 10 | median of the clock | 12 | 1 | 0 | 10 % |
| 10 | mean of the CPU time | 12 | 0 | 0 | 2 % |

- With three rounds a difference of 10 % means nothing here.
- Ten rounds look much better, but 12 comparisons are few. How much better is not shown.
- For one thread the CPU time is the steadier measure. For several threads, and for slow cores, it is not enough ([part 3](2026-12-27-a-build-beside-the-benchmark.md)).
- The same runs read as A A A B B B were worse with three rounds (median error of the mean 11.6 %, in turns 5.5 %). It is one series, so no more than a hint that fits part 2 of the earlier finding.
- One machine, one minute, one program of 0.2 s. A longer program may vary less.

## 4. `ran`

`/usr/bin/time -p sleep N` through qrun, three times each, load 8. All three gave the same:

| Real time | 1.00 | 1.05 | 1.10 | 1.15 | 1.20 | 1.25 | 1.30 |
|---|---|---|---|---|---|---|---|
| `ran` | 1.2 | 1.2 | 1.2 | 1.2 | 1.5 | 1.5 | 1.5 |

The daemon looks for ended jobs every 300 ms. So a version that is 15 % slower can show the same `ran`, and one that is 4 % slower a `ran` that is 25 % higher.
[run](../features/run.md) says that `ran` is up to 0.3 s too long and that short things are to be timed inside the job. That page is for whoever builds qrun. The README,
`docs/using.md` and `docs/agents.md` do not say it.

## What the tools say today

| | In turns? | How many runs | On noise |
|---|---|---|---|
| [hyperfine 2.0.0](https://github.com/sharkdp/hyperfine/blob/master/src/benchmark/scheduler.rs) | no: all runs of one command, then the next | [at least 10](https://github.com/sharkdp/hyperfine/blob/master/doc/hyperfine.1) | warns of a slow first run |
| [Criterion](https://github.com/criterion-rs/criterion.rs/blob/master/book/src/user_guide/command_line_options.md) | no: compares with the run before, or a saved one | its own choice | its [FAQ](https://github.com/criterion-rs/criterion.rs/blob/master/book/src/faq.md) names other programs as a cause of changes that are none |
| [benchstat](https://pkg.go.dev/golang.org/x/perf/cmd/benchstat) (Go) | asks for it | at least 10, better 20 | asks for an idle machine, and not to repeat until the result pleases |
| [Google Benchmark](https://github.com/google/benchmark/blob/main/docs/random_interleaving.md) | with an option, in random order | its example has 9 | says that this lowers the variance by about 40 % |
| [Tango](https://docs.rs/crate/tango-bench/latest) (Rust) | always, both versions in one program | its own choice | made for this comparison |

- benchstat's page is the nearest to our advice, and asks for more than three times our rounds.
- **Criterion has the weakness we name only for hyperfine.** Its FAQ advises: measure the main branch, switch, build, measure again. Through a queue these are two jobs, and a build and any number of
  other jobs can lie between them. It then reports a change. In the ticket as half a sentence.

The pages were read through a tool that summarises, not line by line.

## Where else the first page says more than the program does

| | |
|---|---|
| Jobs of another group | "qrun keeps queued jobs apart" holds within one group. Tried: two jobs in `-g a` and `-g b` ran at the same time. The block and `docs/using.md` say so, the README's section on benchmarks does not. In the ticket |
| Builds beside the queue | said, with a number |
| Background priority on macOS | nothing promised, nothing wrong: the daemon had the usual priority again (31, nice 0) |
| Heat, slow cores | heat is not mentioned; not studied. Slow cores: as in the finding of 2026-12-27 |
| First start after a build | 0.12 s on macOS (measured on 2026-12-27) hits `./new` and not an older `./old`. The README does not say it. With ten rounds and the median it does no harm |

What the result line could say and does not: that others used the machine, and which job of qrun ran beside. Both are
[chosen for after the release](../knowledge.md#a-result-says-when-something-else-ran-beside-the-job). Nothing new was found for it.

## What it means for qrun

- A ticket for the README and `docs/using.md`, best done before the release, because the README is also the page on crates.io.
- The block stays. In the [trial with five agents](2026-12-28-five-agents-with-only-the-block.md) the one that compared two programs made ten rounds with `/usr/bin/time -p` from the block alone.
- No idea for `docs/knowledge.md` and no question for the human.
