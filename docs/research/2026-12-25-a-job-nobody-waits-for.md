# A stopped `run` should say that its job goes on; no safe rule can end the job by itself

Date 2026-12-25. A topic on the agenda, raised by the human. The question: when the `run` or `wait` of a job was
stopped and nobody waits for the job any more, what should qrun do, so that the agent knows that the job goes on, and
so that a forgotten job does not hold its group for long? Which signals each harness sends is in
[an earlier finding](2026-12-25-when-a-harness-stops-a-wait.md).

## Answer

| | Option | Who sees it | Cost | Work it can lose | Advice |
|---|---|---|---|---|---|
| 1 | The instructions say: stopping a `run` or `wait` does not stop the job, `qrun cancel ID` does | every agent that has the block, before it stops anything | one sentence | none | **yes**, added to `2026-12-24-instructions-true-in-each-harness.md` |
| 2 | On TERM, INT and HUP, `run` and `wait` print one line: the job goes on, how to get it, how to end it | Gemini CLI's agent; a person who presses Ctrl-C; in Claude Code only who reads the output file | nothing until a stop, then one line; a small signal handler | none | **yes**, the smallest change to the program |
| 3 | `status` marks a job whose wait was stopped | a person, or a coordinator that looks once | one word in the table, some bookkeeping | none by itself | yes, after 2 |
| 4 | "`qrun cancel ID` ends it" in every "queued" note | who sees that note; not a background `run` in Claude Code | some words in every call | none | no |
| 5 | Who queues behind such a job is told so | other agents | words for agents that can do nothing about it | invites them to cancel the job of another | no |
| 6 | The job ends when its wait ends, or some time after | nobody, until the result says `killed` | a watcher in the daemon | **every job whose harness hit a time limit and did not come back in time** | no |

1 to 3 tell somebody. None of them ends a forgotten job. What does, without a guess, is a limit that the caller
chose: `qrun run -- timeout 600 CMD`, already proposed in [knowledge](../knowledge.md).

## The case that raised it

From the human's report and the saved result of the job. An agent stopped its call and took the job for ended. The
result says `killed` (exit 137) after 2008 s. The log holds one line, which looks like the last one of its script. Three
jobs behind it were cancelled by their owners while they waited. Not known: who killed the job, and whether its caller
had been stopped before. So it shows what a forgotten job costs, and does not prove how this one was forgotten.

## How this was tried

macOS (Darwin 27.2.0), the installed `qrun`, a private `QRUN_HOME`, jobs of 12 to 25 seconds, and Claude Code, in which
this turn ran. Option 2 was imitated by a shell script around `qrun run` that prints the line on a signal and
then dies of that signal. No option was built into qrun.

## What an agent gets to see

**Claude Code, the agent stops a background `run`.** The whole answer of its stop tool:

```
Successfully stopped task: b9jocwqd2 (.../run-with-note.sh sh -c 'sleep 25; echo done-a; exit 4')
```

It names the command and says "stopped", which reads as if the job had ended. The line of option 2 was printed, but
only into the output file, which the agent has no reason to open:

```
qrun: queued task 0 in group heavy

[killed]
qrun: stopped waiting (TERM); task 0 goes on: qrun wait 0 prints its result, qrun cancel 0 ends it
```

The job went on, and `qrun wait 0` gave `done-a` and exit 4. So in the harness of the reported case only words that the
agent has read *before* can help: option 1. They must also say where the id is, because an agent that started `run` in
the background has not seen it: it is in the first line of the output.

**Claude Code, a foreground `run` passes its time limit.** It is moved to the background and goes on. The agent is shown
the output so far, `qrun: queued task 1 in group heavy`, and told not to start a second copy. Nothing is missing here.

**Gemini CLI, cancelled or silent for too long.** The model gets "Below is the output before it was cancelled:" and that
output ([source](https://github.com/google-gemini/gemini-cli/blob/v0.74.1/packages/core/src/tools/shell.ts), read
through a tool that summarises). KILL comes 200 ms after TERM, so a line printed at once should be in it. Not run.

**Codex.** An interrupt leaves the `run` alone, so there is nothing to say. In a clean-up KILL comes after 50 ms or at
once, and no agent is left to read. Not run.

**An agent that was itself stopped.** Its calls end with it, and it reads nothing any more. The coordinator that stopped it
hears nothing about jobs. The sentence of option 1 has to speak of this case too: who stops an agent looks at
`qrun status` once and cancels what that agent left. That is one look at a known moment, not polling.

## Option 2 in detail

- No signal is swallowed: after the line, the process ends by the same signal, so the exit code stays 143, 130 or 129.
- KILL cannot be caught. Then all is as it is today.
- The text must be ready before the signal comes, and writing it must not block: with a full pipe, `run` would not end.
- The job may have ended in the same moment. `qrun wait ID` is right then too.
- No agent has to look at anything, and a run that is not stopped prints nothing more than today.

## Option 3 in detail

qrun knows today only of waits *inside* a job, by a locked file `waits/JOB-TASK-PID`
([architecture](../architecture.md), "Inside a job"). A wait that ends in the usual way deletes its file. Tried: after
KILL of an inner `run` the file `2-3-14901` was still there. So the same files, written for every `run` and `wait`, would
tell three things apart:

| Files of the task | Meaning |
|---|---|
| one that is locked | somebody waits |
| none | `submit`, and nobody has waited yet: usual, no mark |
| only files without a lock | the wait was stopped: the mark |

Today whoever finds a file without a lock deletes it; that would have to wait until the job is collected. The mark must
not count as a change for the "do not poll" line, or a poll would get the whole table more often.

A mark is of use only to somebody who can tell whose job it is. Today the table cuts the directory at its end. A
job in `.../a-long-project-name/.loop/worktrees/ticket-that-names-the-owner` was shown as
`/private/tmp/claude-501/s/4…`. Agents that work in worktrees differ in the last part, which is what is cut off.

## Why not end the job (option 6)

- **qrun cannot tell why its wait ended.** An agent that stops its call, a time limit and the end of a session all end
  the command in the same way ([earlier finding](2026-12-25-when-a-harness-stops-a-wait.md)). The first means
  perhaps "I do not want it", the others never do.
- **No length of time is right.** After a time limit an agent is told and comes back within a turn. After a stop for
  short memory, or the end of an idle desktop session, it comes back when a person does, perhaps hours later. A time long
  enough for that does not help the group; the reported job would have needed one well under 33 minutes.
- **It hits the wrong jobs.** A short job ends before the time is up. Only long ones are ended, which cost most to repeat.
- It is against the first point of the [priority order](../goals.md), "no lost job", and against the promise of
  [run](../features/run.md) that the task stays when `run` is killed. It also needs a watcher in the daemon, against
  "stay a thin layer".
- Ending it only while others wait behind it loses the same work, only less often. An option such as `--bound`,
  chosen when queueing, is safe, but an agent that thinks of it can as well cancel the job.

## The smallest version

Option 1, words only, in a ticket that is open anyway. With one change to the program: option 2. A group can then still be
held by a job that everybody forgot, for as long as that job runs. Whoever cannot accept that puts `timeout` into the
command.

A hook of Claude Code could add the sentence to the answer of its stop tool: its
[docs](https://code.claude.com/docs/en/hooks) let a `PostToolUse` hook match a tool by name and return text for the model.
That reaches the agent at the right moment, but each user has to install it, and it is for one harness. Not tried.

## Not checked

- Option 2 as a real signal handler, and in any harness but Claude Code.
- Whether agents follow the sentence of option 1. Nobody has measured it.
- Claude Code with background tasks turned off, where a time limit ends the command.
- Linux.
