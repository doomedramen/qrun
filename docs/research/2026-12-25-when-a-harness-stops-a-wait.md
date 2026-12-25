# When a harness stops a `run` or `wait`, the job goes on, except on Linux without systemd

Date 2026-12-25. Track: agent harness conventions. The question: when a harness ends, interrupts or puts into the
background a `qrun run` or `qrun wait`, what does it send to what, and does qrun then do what
[run](../features/run.md) and [submit and wait](../features/submit-wait.md) promise? Time limits, and which
harness wakes its agent, are in [an earlier finding](2026-12-24-waiting-in-each-harness.md).

## Answer

| | What we found | Goes to |
|---|---|---|
| 1 | On Linux without systemd the daemon is a child of the `run` that started it. Claude Code and Gemini CLI end a command together with all its descendants, also those in a session of their own. So stopping that one `run` ends the daemon and **every running job, those of other agents too** | ticket `2026-12-25-daemon-dies-with-the-run-that-started-it.md` |
| 2 | Everywhere else the promise holds: after TERM, INT, HUP, KILL, a stop and a closed terminal the job went on, and `wait ID` gave its output and its exit code | nothing to do |
| 3 | A `run` that a harness ended has an exit code that looks like one of qrun's: 137 is also `killed`, 130 is also `cancelled`. Only the missing result line tells them apart | `2026-12-24-instructions-true-in-each-harness.md` |
| 4 | Claude Code stops a waiting command in two more cases, both in a session that does nothing but wait | the same ticket |
| 5 | Agents poll although they are told that they will be woken. What they often read is the output file of the wait, which holds nothing until the job ends | the same ticket |
| 6 | If the harness dies and `run` lives on, `run` collects a result that nobody sees, and the note about an unread result never comes | idea |

## How this was found

Read on 2026-12-25: the source of Codex 0.180.0 (2026-12-23), Gemini CLI 0.74.1 (2026-12-17) and OpenCode 2.6.7
(2026-12-22), and the docs, changelog and issues of Claude Code. Its source is not public.

Tried on macOS (Darwin 27.2.0) with the release build of `main` (3951f59), each time with a private `QRUN_HOME`
and jobs of 2 to 28 seconds. Claude Code 2.1.355, in which this turn ran, was tried with its own tool for
stopping a background command. No other harness was run, and nothing was run on Linux.

## What each harness sends

| | Who gets it | Signals | When |
|---|---|---|---|
| Claude Code 2.1.355 | the command and what it started, also what detached itself with `setsid` (since 2.1.257, [changelog][cc-log]; [docs][cc-int]) | TERM (seen), then a hard end; at exit after 1.5 s (2.1.300) | the agent or the user stops the task, the session ends, a time limit |
| Gemini CLI 0.74.1 | the process group, and every descendant found with `pgrep -P` ([source][gm]) | TERM, KILL after 200 ms | 5 minutes of silence, a cancelled turn, the end of the program ([source][gm-exit]) |
| Codex 0.180.0 | the process group ([source][cx-pg]) | TERM and KILL after 50 ms, or KILL at once | background terminals are cleaned up; the session ends |
| OpenCode 2.6.7 | the process group ([source][oc-kill]) | TERM, KILL after 3 s ([source][oc]) | a time limit, a stop |

- **Into the background** is no signal at all in Claude Code: the docs and the changelog speak of a command that
  is still running. It is the same process, so a second `wait` is not needed.
- **An interrupt in Codex** leaves a long command running. A test of its own says so
  (`unified_exec_interrupt_preserves_long_running_session`, [source][cx-test]). Codex keeps at most 64 such commands
  and then ends the one that was unused longest, sparing the last 8.
- **If the harness itself dies**: on Linux, Codex asks the kernel to send its commands TERM ([source][cx-spawn]).
  macOS has nothing like it, so there a `run` lives on without a reader.
- OpenCode runs commands in a process of its own where it can, so that they outlive a planned restart of its server.

[cc-log]: https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md
[cc-int]: https://code.claude.com/docs/en/interactive-mode#background-bash-commands
[gm]: https://github.com/google-gemini/gemini-cli/blob/v0.74.1/packages/core/src/utils/process-utils.ts
[gm-exit]: https://github.com/google-gemini/gemini-cli/blob/v0.74.1/packages/cli/src/utils/cleanup.ts
[cx-pg]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/utils/pty/src/process_group.rs
[cx-test]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/tests/suite/unified_exec.rs
[cx-spawn]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/spawn.rs
[oc]: https://github.com/anomalyco/opencode/blob/v2.6.7/packages/core/src/shell.ts
[oc-kill]: https://github.com/anomalyco/opencode/blob/v2.6.7/packages/util/src/cross-spawn-spawner.ts

## 1. The daemon dies with the `run` that started it

launchd and systemd start the daemon as a child of their own. Without them, as in most containers, `detached` in
`src/launch.rs` starts it: with `setsid`, but with no process between. So it stays a child of that `run` for as
long as the `run` waits, and a harness that walks the tree finds it, and its jobs below it. TERM ends the daemon,
and KILL the rest.

macOS always uses launchd, so the Linux tree was built by hand: one process starts `qrun daemon` with `setsid`
and then becomes `qrun run`. A second job was queued from elsewhere, as another agent would do. "Two forks" is the
same with a process between that ends at once, so that the parent of the daemon is process 1.

| | Daemon | Job of that `run` | Job of the other agent |
|---|---|---|---|
| Gemini CLI's steps, done by a script | gone | killed (137) | killed (137) |
| the same, two forks | lives | exit 4, as it should | exit 5, as it should |
| Claude Code 2.1.355 itself | gone | killed (137) | killed (137) |
| the same, two forks | lives | exit 4, as it should | exit 5, as it should |

With the real launch by launchd, Claude Code stopped the `run` that had started the daemon, and daemon and job
went on.

It lasts only while that first `run` waits: afterwards the daemon belongs to process 1. But a `run` or `wait`
that finds the daemon gone starts it again and becomes its parent in the same way.

## 2. What qrun does with each signal

Sent to the process group of a `run` 1.2 seconds after its start. The first of them had started the daemon.

| | `run` ends with | `wait ID` afterwards |
|---|---|---|
| TERM, INT, HUP, KILL | that signal, without a further word | the job's output, exit 4 as it should be |
| its terminal closes | HUP | the same |
| STOP, then CONT after the job's end | exit 4, the whole report | not needed |

## 3. Whose exit code it is

A shell shows a `run` that was ended as 143, 130, 129 or 137. In qrun's own words 137 is `killed` and 130 is
`cancelled`, and an agent that reads only the number takes the job for dead. The rule is short: **no result line, no
result**; the job goes on, and `qrun wait ID` has it. The open ticket already had half of it, for exit code 2.

## 4. Two more ways for Claude Code to stop a wait

Both hit a session that has started its wait and ended its turn, which is what our instructions ask for:

- On macOS and Linux it stops background commands when memory is critically short and the session has been idle
  for 30 minutes ([docs][cc-int]). A heavy job is a likely cause of short memory. Since 2.1.349 the agent can start
  the command again.
- The desktop app ends sessions under Remote Control that had no turn for about an hour, also with a background
  command running. That is a user's report with logs, still open
  ([110247](https://github.com/anthropics/claude-code/issues/110247)), not something the docs say.

Neither harms the job.

## 5. Why agents ask instead of waiting

What users report about Claude Code, each with a log or numbers:

- One agent wrote "I'll stop polling" and asked again in its next call, six times
  ([81888](https://github.com/anthropics/claude-code/issues/81888)).
- About a hundred looks while waiting, and the explicit rule against it did not hold
  ([92062](https://github.com/anthropics/claude-code/issues/92062),
  [97191](https://github.com/anthropics/claude-code/issues/97191)).
- An agent that may not `sleep` builds a loop in the background instead
  ([94178](https://github.com/anthropics/claude-code/issues/94178)).

Claude Code 2.1.300 lists a fix for "polling a background command's output file or sleeping while it runs". In 2.1.355
the answer to a background start says that the agent will be notified and is not to poll that file. So the harness
now says at the right moment what our block says in advance. These reports are single cases, and nobody has
measured which wording helps.

What qrun can add is a fact that no harness knows: that file is empty for a `wait`, and holds only the "queued"
line for a `run`, until the job has ended. There is nothing in it to look at. The other answers to polling are in
[knowledge](../knowledge.md), "Other answers to polling"; the human did not choose them, and this finding is no
reason to reopen them.

## 6. A `run` that outlives its harness

The reader of a `run` was closed and the `run` left alone. It waited on, collected the result and ended with the
job's code. The same command again was queued as a new job, and nothing pointed to the first result:

| | The same command again |
|---|---|
| `run` was killed | `qrun: task 8, the same command, finished 0.6s ago; qrun wait 8 prints its result` |
| `run` lived on without a reader | no such line; the job ran a second time |

The docs promise the line only for a result that nobody has *collected*, so this is no defect. `wait ID` still has
the result, if the agent knows the id. qrun could notice a closed pipe, but not a file that nobody reads, and Claude
Code gives its background commands a file.

## Not checked

- Anything on Linux. The tree there follows from the source (`setsid`, then `spawn`) and was imitated on macOS.
- How Claude Code finds processes that detached themselves. Two forks were enough in 2.1.355 on macOS.
- Cursor and Copilot CLI: their source is not public, and their docs say nothing about signals that we found.
