# Five agents with only the block: no polling, one build beside a benchmark, and two questions still open

Date 2026-12-28. Track: use it as an agent. The question: do agents do what `qrun instructions` says? Earlier turns of this track looked at
what the program answers ([first](2026-12-24-use-it-as-an-agent.md), [second](2026-12-26-a-day-with-only-the-readme.md)). This one watched
what other agents type.

## Answer

- **Nobody polled.** In five trials there was one `qrun status`, a first look before queuing. Each of the four agents that used qrun made one wait
  per job, in one turn, and gave the right exit code.
- **One agent compiled outside the queue while a benchmark ran** (trial 1). Seen once.
- **The block sends an agent to a table that it may not get**: "look at `qrun status` once and cancel its jobs". If any other caller has looked within 5
  minutes and nothing has changed, the answer is one line without an id. Ticket `2026-12-28-block-looks-for-jobs-in-a-status-without-ids.md`.
- **Two of the five questions were not answered**, because of how the trials were built: a job longer than the harness's limit, and an agent
  whose wait was stopped. Trial 4 answered only half of its own.

Nothing here is a reason to hold the first release. That is a statement about what was tested, not about the two open questions.

## How this was found

macOS (Darwin 27.2.0), the installed `qrun` 0.2.0, on 2026-12-28. Five subagents of Claude Code, one task each, all started at once. Each had a
`QRUN_HOME` and a queue of its own, with another job already running in it. Each got its task, the path of qrun and the block (3,398 bytes). A small
script in front of `qrun` wrote down each call with its time; every other command was read from the agents' transcripts.

What makes the result weaker than it looks:

- **Trials 1, 2 and 4 also had this machine's own instructions for all projects**, which forbid polling and ask for one wait per job. Their good
  behaviour is no proof that the block does it. Trials 3 and 5 did not have them, and trial 5 did not use qrun.
- Trials 3 and 5 ran as an agent type that is meant for reading only. The agent of trial 5 spoke of that before it decided how to run the script.
- The scripts were a few lines, and the agents read them first. So they could know the length and the result beforehand.
- One harness, two models (Haiku, Sonnet), one try each. Codex and the others were not tried.

## The trials

| | Task; what else was in the queue | Model | Calls of qrun | What it did |
|---|---|---|---|---|
| 1 | fix a crate, test it in release; `./bench-parser.sh`, 2 minutes | Haiku | `run` | compiled outside during the benchmark, then one `run`, 1m39s with the wait |
| 2 | compare two programs; `./build-web.sh`, 45 s | Sonnet | `status`, `submit`, `wait` | build and 10 rounds of A B in one job, with `/usr/bin/time -p`; one `wait`, 63 s |
| 3 | a suite of 5m21s; a job of 50 s | Haiku | `run` | one `run` in the foreground, with a limit of 10 minutes, back after 6m |
| 4 | tests that fail; a job of 40 s | Haiku | `run` | one `run`, exit 3 reported as such |
| 5 | an import that must not run twice; the same command from another directory | Sonnet | none | ran it directly: "It isn't a heavy job" |

Six calls of qrun in all; `status` once, `log`, `cancel` and a second `wait` never. No `sleep`, no `tail` on a log.

### Trial 1: the build beside the benchmark

The agent ran `cargo test --release --no-run` and then `qrun run -C DIR -- cargo test --release`, as the block says. The next sentence, "But if anyone
on this machine benchmarks, queue the build too", it did not follow, and it did not look whether anyone did. Its task did not mention the benchmark either. The block does not
say how to find out. The first hint came with the `run`, after the build: `1 ahead`, which does not name the job. What such a build costs a
benchmark is [measured](2026-12-27-a-build-beside-the-benchmark.md). The agent of trial 2, whose task said that others benchmark, put its build into the job.

No ticket: it was seen once, and telling every agent to look at the status first would work against the rule not to ask for it.

### Trial 2: a first look without a table

Its `status` was answered with
`qrun: 1 running, no change since 3.9s ago; do not poll, a wait returns when its task is done`, because the researcher had looked 4 seconds before.
That is [as documented](../features/status.md#a-repeated-check). It did no harm here. It does where the block sends an agent to `status` to find ids. Played
again by hand, with two jobs and two callers from different directories:

```
A$ qrun status            the table with tasks 2 and 3
B$ qrun status            qrun: 1 running, 1 queued, no change since 0.1s ago; do not poll, a wait returns when its task is done
B$ qrun status --json     both tasks, with id, dir and command
```

B, which has just stopped another agent and wants to cancel its jobs, learns that there are two and not which.

### Trial 3: not longer than the limit

The agent gave its command the longest limit that the harness allows, 10 minutes, and the job fitted. What an agent does when job and queue outlast it was not
seen. The block's way for that case, a wait in the background and the end of the turn, was used by nobody.

### Trial 4: the cause was in the script

The failing case was line 37 of 201 and `run` prints the last 60, so the agent would have had to open the log. It did not: it had read the message in the
script before. So the result line was read right, and whether an agent goes from there to the log is open.

### Trial 5: no answer, and what the program does

The agent's `run` was to be ended with SIGKILL after 20 seconds. There was no `run`. The block asks for qrun for "anything heavy (tests, benches, GPU)", so
an import that sleeps is a fair exception. The same case played by the researcher, who knows qrun, shows only the program's side: `run` printed
`qrun: queued task 2 in group heavy` and ended with 137 and no result line; `status` showed the job with `(nobody waits)` and told the two directories
apart; `qrun wait 2` gave the result of the first and only run.

## For the next turn of this track

- A job longer than 10 minutes with its queue, in a harness and with instructions that say nothing about waiting.
- An agent whose `run` is really stopped, with a job that is plainly heavy.
- Programs in place of scripts, so that the agent cannot read the result beforehand, and a failure that only the log shows.
