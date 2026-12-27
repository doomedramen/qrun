# A build beside the queue spoils a benchmark most, and our own text sends it there

Date 2026-12-27. Track: Benchmark isolation. The question: a stranger follows the README and `qrun instructions`, so
no two jobs overlap. What is most likely to make the benchmark wrong all the same, and do we say so in the right place?
It measures what the [first finding](2026-12-24-benchmark-isolation.md), part 2, only inferred, and builds on the
[second](2026-12-25-telling-that-the-machine-was-busy.md).

## Answer

1. **A build of another agent.** One `cargo build --release` beside a queued benchmark made its median time 1.3 to 2.2 times
   as long. The block says "Compile outside the queue" to every agent, and "where results matter, queue builds too" only under
   "Benchmarks". The agent that compiles is another one than the agent that measures, has no benchmark, and cannot know
   that the second line is meant for it. The person who sets up the project can know, and the README does not tell them.
2. **A single comparison, one version after the other.** The machine changes within minutes. The same program, measured three
   times within one job, had medians of 410, 325 and 274 ms. "Compare versions in one job" is right but not enough: the
   versions have to take turns, several times.

Smaller: the advice to look at the CPU time has two blind spots (part 3), and a program that was just built takes about 0.12 s
longer the first time on macOS (part 4). Battery and heat were only read about (part 5).

## How it was measured

Apple M2 Pro (6 fast and 4 slow cores), macOS, on mains power, Low Power Mode off, no heat warning in `pmset -g therm`. Other
projects worked on it all the time: load average 13 to 20. One job through the shared queue, 2m53s, exit 0. In it a small C
program (not kept) repeated three pieces of fixed work: a loop on one thread; 3 million dependent reads in 64 MiB of memory;
the loop on ten threads. It took the time on the clock, its own CPU time, and what the rest of the machine used.

## 1. The build

The build was qrun itself, `cargo build --release --locked --offline` into an empty target folder, twice, between three
stretches without it. Medians in ms, lowest to highest in brackets:

| | Others used | One thread | Memory | Ten threads |
|---|---|---|---|---|
| without, 14 rounds | 6.6 cores | 312 (288-400) | 355 (325-447) | 410 (307-591) |
| **with build, 33 rounds** | 8.5 | **483** (300-941) | **736** (335-1394) | **609** (380-1289) |
| without, 16 rounds | 4.7 | 302 (274-352) | 323 (296-453) | 325 (249-510) |
| **with build, 34 rounds** | 7.9 | **382** (276-826) | **515** (287-910) | **503** (297-817) |
| without, 18 rounds | 2.2 | 287 (273-291) | 313 (274-324) | 274 (260-356) |

- Against the mean of the stretches before and after: 1.6 and 1.3 times as long on one thread, 2.2 and 1.6 for memory, 1.7
  and 1.7 on ten threads. Two benchmarks that overlap take about twice as long, which is what qrun is there to prevent.
- One thread suffers too, though the machine has ten cores.
- The build took 63 and 49 seconds. In the queue it would have held up the others for that long: this is the price.
- The rest of the machine was not under control, and calmed down during the job. The build stretches lie between the others,
  so that does not explain the difference, but the factors are of this machine and this hour.

## 2. One after the other

From the first stretch without a build to the last, about two and a half minutes, the ten threads became 1.5 times as fast with nothing
changed. An agent that measured version A first and version B then would have reported B as a third faster.

hyperfine does not protect from this: it finishes all runs of one command before it starts the next
([source](https://github.com/sharkdp/hyperfine/blob/master/src/benchmark/scheduler.rs), `run_benchmarks`). Its warning looks
only for a slow first run and for outliers. So `hyperfine A B` in one job is open to drift; a script that runs A, B, A, B is much less so.
The lowest times moved least here: 288, 274 and 273 ms on one thread, 307, 249 and 260 on ten.

## 3. What the CPU time does not show

The block says: `Check CPU time: qrun run -- /usr/bin/time -p CMD`. It does not say what to look for.

- **For one thread it works.** Beside the build the clock went up by 30 to 57 %, the CPU time by 5 to 6 %. `real` well above
  `user` + `sys` means that the run waited (or slept, or read from a disk).
- **For a program with several threads that rule fails.** Ten loops at once gave `real 0.83, user 4.86, sys 0.65`, on a busy
  machine: `user` is always above `real`. In the table the CPU time of the ten threads was the same, within 1 %, whether a build
  ran or not. Only repeated runs show it.
- **A slow core looks like honest work.** Held on the slow cores (`taskpolicy -b`), the one thread took 518 ms on the clock and 507 ms
  of CPU, against 287 and 284: 1.8 times as long, and `real` equals the CPU time. This is a forced case. macOS sends ordinary
  threads there when the fast cores are taken, and then at a higher clock
  ([Eclectic Light](https://eclecticlight.co/2025/05/09/what-is-quality-of-service-and-how-does-it-matter/)).

A job of qrun had the usual priority (31, nice 0), as a shell has: the [fix](2026-12-24-queued-job-priority.md) holds.

## 4. The first run after a build

A small C program, compiled and at once run four times; five programs in each place:

| Started from | First run | The next three |
|---|---|---|
| the agent's shell | 124 to 131 ms | 4 to 6 ms |
| a job of a trial daemon | 122 to 134 ms | 2 to 6 ms |
| a job in the shared queue | 121 to 124 ms | 2 to 3 ms |

About 0.12 s for each new program, the same with and without qrun. The likely reason is the check for malware: cargo-nextest
names it, and says that adding the terminal to "Developer Tools" in the settings avoids it, for what that terminal
starts ([docs](https://nexte.st/docs/installation/macos/)). Jobs of qrun are started by its daemon, not by the terminal, so that
setting should not reach them. Inferred, not tried.

It matters for a command of a second or less that is timed once. hyperfine warns of a slow first run and names `--warmup`
([source](https://github.com/sharkdp/hyperfine/blob/master/src/output/warnings.rs)). Criterion measures inside the
program, after its start.

## 5. Battery, heat and what the tools say today

- **Low Power Mode**: Apple's page has a setting each for battery and mains, `Automatic` by default, and names no loss of
  speed ([Apple](https://support.apple.com/101613)). A test of 2021 measured the fast cores at about 88 % in that mode, and no loss on battery without it
  ([Eclectic Light](https://eclecticlight.co/2021/12/08/do-m1-pro-and-max-cpus-run-slower-on-battery/)). Not tried here: it takes `sudo`.
  Criterion's [FAQ](https://github.com/criterion-rs/criterion.rs/blob/master/book/src/faq.md) names power saving as a cause of false changes.
- **Heat**: none seen in a job of three minutes. Not studied further.
- **hyperfine 2.0.0** starts commands without a shell unless `-S` is given, always takes the first command as the reference, and has a new
  JSON format ([changelog](https://github.com/sharkdp/hyperfine/blob/master/CHANGELOG.md)). So an example of ours with a pipe inside
  `hyperfine '...'` would need `-S`. We have none.
- **Criterion**: nothing on noise in its versions up to 0.8.2, except a random memory layout in 0.8.0
  ([changelog](https://github.com/criterion-rs/criterion.rs/blob/master/CHANGELOG.md)).
- **CI**: CodSpeed gives each job a machine of its own "for its whole duration"
  ([docs](https://codspeed.io/docs/integrations/ci/github-actions/macro-runners.md)). There the build is a step of the same job,
  so nobody else's build can run beside the measurement. That is what "queue builds too" does on one machine.
- **Sleep**: `qrun run -- caffeinate -i CMD` works from the daemon: `pmset -g assertions` listed it during the job. This was untried until now.

The pages were read through a tool that summarises, not line by line.

## What it means for qrun

- No defect in the program. The two lines of the block are true; the first is addressed to the wrong agent.
- The README is where a person decides how a project works. Three facts for them are now a criterion of
  `2026-12-26-readme-for-a-newcomer.md`.
- The human chose these lines for the block, so the change was put to them as an idea. They said yes the same day
  ([decision](../decisions/2026-12-27-agents-hear-that-their-build-disturbs-others.md)); the ticket is
  `2026-12-27-block-says-a-build-disturbs-a-benchmark.md`.
- The phrase chosen for after the release ("others used 9.1 of 10 cores") covers what the CPU time cannot show, except slow cores.

## Uncertain

- One machine, one build, one job of three minutes. Linux: nothing was tried.
- Whether agents would follow a changed line was not tried.
