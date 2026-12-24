# The docs hold; three sentences of the instructions block mislead an agent

Date 2026-12-24. Track: docs against code. The question: do the README and the feature docs still agree with
the program and with each other, for an agent that has never seen qrun, and above all the block that agents
copy into their projects ("For agents")?

## Answer

| | What the block says | What happens | Goes to |
|---|---|---|---|
| 1 | Compile with `cargo test --no-run`, then queue `cargo test --release --test sim` | The first builds the debug profile, so the queued job compiles everything again while it holds the queue | `2026-12-24-instructions-true-in-each-harness.md` |
| 2 | "Running a command that is already queued or running attaches to that task" | Only from the same directory and in the same group. And the environment is not compared, which the README says nowhere | the same ticket |
| 3 | "Its exit code is the job's"; 125 is an error of qrun itself | 2 is one too, when the daemon cannot be reached, as in a sandbox | the same ticket |

No promise of [goals](../goals.md) is broken: the program does what the feature docs say. So there is no new
ticket. The block has grown from 1,573 to 2,416 bytes since the loop began; part 4 says where it can shrink.

## How this was found

macOS (Darwin 27.2.0), the debug build of `main` at `83e086b`, a private `QRUN_HOME` and `QRUN_CONFIG`. About 60
calls, each compared with the README, the feature docs and the architecture. Paths of logs are left out.

Not checked: Linux, the sandbox settings, the statements about a crash, a full disk and an upgrade, and what the two
tickets in progress change (`2026-12-24-cancelled-job-goes-on.md`, `2026-12-24-say-when-a-sandbox-blocks-qrun.md`).

## 1. The example compiles the wrong profile

A crate with one test in `tests/sim.rs`:

```
$ cargo test --no-run
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.65s
$ qrun run -- cargo test --release --test sim
   Compiling tiny v0.1.0
    Finished `release` profile [optimized] target(s) in 0.53s
qrun: task 19 ok (exit 0), waited 0.1s, ran 0.9s, log ...
```

With `cargo test --release --test sim --no-run` first, the queued job compiled nothing. In a large project the
difference can be minutes in which every other agent waits, and `ran` counts them as time of the job. The example has
been in the block since the first version.

## 2. When a command attaches

The same command from another directory is another job:

```
$ timeout 1 qrun run -- sh -c 'sleep 4; echo x'          # in a/, killed by the time limit
$ qrun submit -- sh -c 'sleep 4; echo x'                 # in b/
qrun: queued task 25 in group heavy, 1 ahead
$ qrun submit -- sh -c 'sleep 4; echo x'                 # in a/
qrun: identical command already running for 0.9s, attached to task 24; it does not see later changes
```

An agent whose harness has killed its `run`, and that repeats it from another directory, gets a second job. The
README says "same command, directory and group" under "Behaviour notes", but the block does not.

The environment is another matter. Two callers, one second apart:

```
$ MODE=old qrun run -- sh -c 'sleep 3; echo "MODE=$MODE"'
$ MODE=new qrun run -- sh -c 'sleep 3; echo "MODE=$MODE"'
qrun: identical command already running for 0.9s, attached to task 21; it does not see later changes
qrun: 1 line
MODE=old
qrun: task 21 ok (exit 0), ...
```

The second caller gets the result, and the exit code, of the other setting. That is how it is meant to be: [run](../features/run.md),
"Dedupe", says that the environment is not compared, and the human chose a clearer note over comparing it
([decision](../decisions/2026-12-24-review-pack-recommendations.md), 2). But the note speaks of later changes, not
of the environment, and an agent reads the README, not the feature doc. Comparing two settings is a common use of a
benchmark. With the variable in the command, `qrun run -- MODE=new sh -c '...'`, the two were two jobs and each
printed its own value.

## 3. Exit code 2

With a `QRUN_HOME` that cannot be made: `qrun: the daemon is not available: cannot lock ...`, exit 2. A job that ends
with 2 also gives exit 2, with a result line. The README tells the two apart; the block names only 125 for qrun
itself. What always holds is shorter to say: without a result line, the exit code is qrun's own.

## 4. The length of the block

| Version | Bytes |
|---|---|
| First (`248bc60`) | 1,098 |
| Before the loop (`abb7938`) | 1,573 |
| Now | 2,416 |

By bullet: `run` and its codes 487, a job that calls qrun 395, `run` or `submit` 355, one wait per task 291, `status` and
`cancel` 261, attaching 189, compiling 145, one script 94.

The bullet on a job that calls qrun mostly repeats what the refusal itself prints, at the moment when it matters
([run](../features/run.md), "Inside a job"). Its first sentence and "qrun refuses that (exit 125) and says what to do
instead" would do. So would the first sentence of the last bullet, because the "do not poll" line speaks for itself.
That makes room for parts 1 to 3.

## Smaller

`qrun log ID` of a job that is not finished gives the path of a copy, made at that moment
([log](../features/log.md), "Behaviour"). The README calls it "path of the full log", so an agent may watch a file
that does not grow. It goes to the same ticket.

## What held

- The notes of `run` and `submit`: queued, `N ahead` (with limits 1 and 2), attached to a queued and to a running
  job, and the unread result.
- Headers for no output, one line, several, a cut tail, `--tail 0` and a cut long line; the text after `\r`.
- The exit codes 0, 3, 125, 127, 130 and 137, a job's own 2 and 130, and a usage error.
- `status`: the table, the JSON fields, the repeat line, the empty queue.
- `wait` and `log` on a saved result, a cancelled one and an unknown id; `cancel` on a queued, a running and an ended job.
- `-C` with a relative directory, a missing one and a file; an empty input; the three variables added to a job.
- The four errors of the config file, and `status` with a bad one; `-g ''`; `QRUN_GROUP`.
- Inside a job: `run` in its own group refused, in another group not; `submit` works.
- `kill` of the daemon as the README gives it: its `pueue.pid` was gone after that, the running job was `killed
  (exit 137)`, the queued one ran after the next command.
- `--help` against the README's list of commands.
