# qrun could say in one phrase that the machine was busy; judging the numbers stays with the benchmark

Date 2026-12-25. Track: Benchmark isolation. The question: how does an agent learn that the machine was not quiet
while its queued benchmark ran, what do others do about that (warn, refuse, record or repeat), and which part is
qrun's? It carries on part 4 of the [first finding](2026-12-24-benchmark-isolation.md), which left the measuring untried.

## Answer

- **Today the agent does not learn it.** The result line gives `ran`, which is longer on a busy machine, and no reason.
- **One phrase in the result line is enough**, when it applies: `ran 4m05s, others used 9.1 of 10 cores`.
  qrun can measure this, and a benchmark tool does not: of those looked at, none measures what other programs used
  during the run. The number also goes into the `.json`.
- **qrun should not refuse, wait for quiet, or repeat.** On the machine of this trial it was never quiet, so a job that
  waits for quiet would hold up its group for ever. Only the caller knows whether a job may run twice.
- **The daemon can know the job's own share**, which the first finding called the hard part: tried, it works for an
  ordinary job, and is wrong for one whose work is done by a process that is not its child.

## What others do

| | Looks at | Does |
|---|---|---|
| [hyperfine](https://github.com/sharkdp/hyperfine/blob/master/src/benchmark/mod.rs) | its own times: is the first run an outlier? | warns after the runs |
| [Criterion](https://bheisler.github.io/criterion.rs/book/analysis.html) | its own times: outliers | warns, and keeps them in the data |
| [pyperf](https://github.com/psf/pyperf/blob/main/doc/run_benchmark.rst) | its own times: spread | warns; the person runs it again |
| the same, [metadata](https://github.com/psf/pyperf/blob/main/pyperf/_collect_metadata.py) | load average over 1 minute, runnable threads, CPU settings | records them in the result file |
| [Phoronix](https://github.com/phoronix-test-suite/phoronix-test-suite/blob/master/documentation/phoronix-test-suite.md) | its own times: deviation above 3.5 % | repeats, up to twice the usual number of runs |
| [Android Microbenchmark](https://developer.android.com/topic/performance/benchmarking/microbenchmark-write) | debug build, emulator, low battery, unlocked clocks | refuses. Who overrides that gets the reason in front of the test's name in the results (`DEBUGGABLE_`) |
| the same, [heat](https://github.com/androidx/androidx/blob/androidx-main/benchmark/benchmark-common/src/main/java/androidx/benchmark/MicrobenchmarkPhase.kt) | is the device slowed by heat? | sleeps and measures again, at most twice |
| [perflock](https://github.com/aclements/perflock/blob/master/cmd/perflock/main.go), a lock for benchmarks | only commands started through it | makes them wait; other work can take the lock as `-shared` |
| [perfbook](https://github.com/paulmckrcu/perfbook/blob/master/debugging/debugging.tex), a book | `getrusage`: was the test switched off a core? | rejects the run, and says that on usual machines this is hard to avoid |
| [CodSpeed](https://codspeed.io/blog/benchmarks-in-ci-without-noise), for CI | variation on hosted runners: 2.66 % | moves to machines of its own: 0.56 % |

The pattern: a tool that owns the measurement warns or repeats, by its own times. A refusal is for a wrong setup that
somebody can put right, not for a busy moment. perflock, the closest to qrun, has the same blind spot: work that does
not go through it. Android's mark on the result is the best model here, because it stays with the number
when that is copied. The pages were read through a tool that summarises, not line by line.

## What was tried

macOS, 10 cores, other agents at work all the time. Two small scripts, not kept in the repo. The meter reads the
machine's CPU time (`host_statistics`) before and after, and takes off the CPU time of the job; the rest, divided by the
elapsed time, is "other cores". Compared with `iostat` over 4 s, twice: 8.42 and 8.5 cores busy, 10.00 and 10.0.

**One loop on one core, 14 times, without qrun** (5 of them with a second loop beside it):

| | lowest | highest |
|---|---|---|
| time on the clock | 0.93 s | 1.88 s |
| CPU time of the loop | 0.73 s | 0.87 s |
| other cores | 7.8 | 9.6 |
| load average (1 minute) | 12.2 | 16.8 |

- The same work took twice as long from one run to another, and nothing in a normal result says why.
- The load average does not tell the runs apart: 1.08 s and 1.72 s were both measured at 12.2.
- The CPU time moved far less than the clock, by a fifth. It is no substitute for a quiet machine, but it shows an agent
  at once that a slow run was a run that waited. hyperfine's JSON holds it, and `/usr/bin/time -p CMD` prints it.
- The second loop could not be seen in "other cores", because the machine was already full. How the meter answers to a
  known load on a quiet machine is not shown.
- Being switched off a core (`ru_nivcsw`) happened 326 to 816 times a second in every run, so perfbook's rule would have
  rejected all of them.

**Five jobs through qrun**, with a daemon of their own in a `QRUN_HOME` of their own. The daemon is the parent of each
job, so the system adds the CPU time of a job, and of all its children that were waited for, to the daemon's "children"
when the job ends. Read from outside (`proc_pid_rusage`); the daemon itself could ask `getrusage(RUSAGE_CHILDREN)`.

| Job | Own CPU time by the daemon's children | Other cores |
|---|---|---|
| 1.5 s of CPU, three times | 1.55, 1.55, 1.54 s | 4.6, 6.9, 7.6 |
| `sleep 1.5` | 0.03 s | 8.1 |
| 1.5 s of CPU in a process whose parent has ended | **0.02 s** | 7.8, of which 0.4 was the job itself |

The windows include the start of `qrun` and of the script, about half a second.

## What it would take in qrun

- Two readings in the daemon, at the start and the end of a job: the machine's CPU time (`host_statistics` on macOS,
  `/proc/stat` on Linux) and `getrusage(RUSAGE_CHILDREN)`. The daemon already notices the end of each job in pueue's log
  (`src/results.rs`); whether it can notice the start as cheaply was not tried.
- A place to keep the number until `run` or `wait` reads it.
- A threshold. Proposed: one core or more, on average. Below that nothing is printed.

Where it would be wrong or silent:

- **Work done by a server** (Docker, a build daemon, a database) counts as "others", though the job asked for it. So the
  phrase must say what was measured, "others used", and not "disturbed".
- **Two jobs of qrun at once**, in two groups or in a group with a limit above 1: the children's CPU time comes in one
  sum, and only when a job ends. Then the number cannot be split, and naming the other job is the honest answer.
- **Very short jobs**: the daemon sees an end up to 0.3 s late.
- **Memory, disk and heat** are not in it. No phrase does not mean a quiet machine.

The price: about ten tokens in each result where it applies. On this machine that would be nearly all of them, test
suites included, for which nobody needs it: others used 4.6 to 9.6 cores in all 19 measurements. That is also the
strongest reason for it. The queue kept the jobs apart, and the machine was still not quiet.

## Whose job is what

| | |
|---|---|
| Say how much others used while the job ran | qrun: only it sees the whole run from outside, whatever the tool |
| Name another job of qrun that ran beside it | qrun |
| Warm-up, repeats, outliers, "is A faster than B" | the benchmark tool |
| Run again, or not trust the number | the agent, told once by the result, with nothing to poll |
| Keep builds away from benchmarks | the instructions (an idea already in [knowledge](../knowledge.md)) |

## What it means for qrun

No defect: no page promises a quiet machine beyond the limit of a group, and what the docs do not say about groups is
already the ticket `2026-12-24-say-that-groups-overlap.md`. Two of the four ideas in [knowledge](../knowledge.md) are
sharper now: "say when something else ran beside a job" has a wording, a method and a price, and "advice for
benchmarks" has a third line.

## Uncertain

- Linux: nothing was tried. Its `/proc/pressure/cpu` counts the time in which tasks waited for a core
  ([docs](https://docs.kernel.org/accounting/psi.html)), which is nearer to the question than CPU time; macOS has
  no such file.
- Cores are counted alike, though Macs have fast and slow ones.
- 19 short runs on one afternoon and one machine.
