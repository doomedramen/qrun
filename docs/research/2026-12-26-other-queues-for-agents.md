# Others now queue heavy work for agents; qrun's way of waiting holds, the way agents get into the queue is its weak side

Date 2026-12-26. Track: job queues. The question: in the last year many tools have appeared that keep the heavy commands of
several agents apart. How do they solve what qrun solves: one wait without polling, no overlap, a wait that is stopped, and an agent that
has to learn to use the queue?

## Answer

| | What we found | Goes to |
|---|---|---|
| 1 | By default most of them let jobs run side by side when cores or memory suffice. That suits builds and not benchmarks. One job at a time as the default is what sets qrun apart, and the README can say so | facts for `2026-12-26-readme-for-a-newcomer.md` |
| 2 | One blocking wait is right: `qex` advises the same. The tools that answer after 30 or 90 seconds make the agent poll | nothing to change |
| 3 | An agent whose wait was cut off runs the command without the queue. Block saw it, and moved from a command to an MCP server because of it. Our block does not forbid it | report, for `2026-12-24-instructions-true-in-each-harness.md` |
| 4 | Agents also go past the queue without any wait. Others stop that with a hook of the harness, which needs no change to qrun | idea |
| 5 | In four tools a call inside a job of the same queue simply runs. qrun refuses it, so a project cannot put qrun into its own `Makefile` without breaking for whoever queues `make` | idea |
| 6 | Two tools put one line into `AGENTS.md`, which sends the agent to a command that prints the rest | idea |
| 7 | Stopping many jobs from the oldest on starts the ones behind them, in `qex` and here | noted, no ticket |

No fault of qrun was found, so there is no new ticket.

## How this was found

READMEs, docs, issues and some source on GitHub, npm and crates.io, read on 2026-12-26. **None of the tools was installed or run**, so what they
do is what they say they do. qrun was run on macOS (Darwin 27.2.0), the release build of `main` (`src/` as of `b5340f3`), with a `QRUN_HOME` of its
own. The two pages on hooks were read through a tool that summarises them. No code was copied.

## The tools

| Tool | Since | Licence | What may run at the same time |
|---|---|---|---|
| [agent-task-queue][atq] (Block) | Dec 2025 | Apache-2.0 | one job in each queue; an MCP server, and a command `tq` |
| [busybee][bb] | Apr 2026 | Apache-2.0 | builds that share one pool of cores; a command it does not know runs alone. Uses an installed pueue |
| [qex][qex] | Aug 2026 | Apache-2.0 | what fits into 75% of cores and memory, by the claim of each job |
| [incoda][inc] | Sep 2026 | MIT | one job for each key, or as many as set |
| [cargo-hauler][ch] | Sep 2026 | MIT | only cargo; joins equal builds |
| [lockout][lo] | Sep 2026 | MIT | one job, or as many as set |
| [nlock][nl] | Sep 2026 | GPL-3.0 | one job for each name; a lock, not a queue with results |
| [AgentTaskScheduler][ats] | Oct 2026 | GPL-3.0 | what fits into memory |
| [loadmaster][lm] | Oct 2026 | MIT or Apache-2.0 | what fits, by a weight for each task |
| [pollock][po] | Nov 2026 | MIT | one holder for each resource, for as long as its session wants |
| [ramroom][rr] | Nov 2026 | MIT | what fits into memory |
| [xq][xq] | Dec 2026 | MIT | Xcode builds, as many as a policy allows; lends simulators |
| [chill][chl] | Dec 2026 | MIT | about one build for each 12 GB of memory |

ramroom keeps [a list](https://github.com/mcpware/ramroom/blob/main/docs/similar-tools.md) with a dozen more, mostly about memory. On this
day xq had 86 stars on GitHub, agent-task-queue 83 and none of the others more than 10. qex had 1,202 downloads on crates.io, 71 of them recent.

[atq]: https://github.com/block/agent-task-queue
[bb]: https://github.com/githappens/busybee
[qex]: https://github.com/stephenc/qex
[inc]: https://github.com/deblasis/incoda
[ch]: https://www.npmjs.com/package/cargo-hauler
[lo]: https://github.com/ajmwagar/lockout
[nl]: https://github.com/erietz/nlock
[ats]: https://github.com/Natsuki-Kaede/AgentTaskScheduler
[lm]: https://github.com/ktanaka101/loadmaster
[po]: https://github.com/fishballapp/pollock
[rr]: https://github.com/mcpware/ramroom
[xq]: https://github.com/freddi-kit/xq
[chl]: https://github.com/yerass11/chill

## 1. No overlap: qex and qrun answer different questions

`qex` asks "does it fit?". Each job claims cores and memory, and jobs start while the claims fit the budget. The claim its README
shows first, `guess`, is half of the budget, "so two such jobs operate together". Two benchmarks started that way run at the same time. To run alone, a
job has to claim `full`, or both have to name the same `--lock`. A claim limits nothing: a job may use more than it claimed.

qrun asks nothing and runs one job at a time in a group. That wastes cores with builds, and is right for whatever is measured, without the agent having to
know. Fair words for the README: *if your agents mostly build, and the machine has room for several builds, a tool that shares out cores and
memory gets more done (`qex`, `busybee`); if results must not be disturbed, use qrun.*

## 2. One wait

| Tool | A job that takes long | Turns of the agent in a wait of 10 minutes |
|---|---|---|
| qrun, `qex submit --wait` | the command blocks until the end; the harness runs it in the background | 1 where the harness wakes the agent |
| agent-task-queue | answers after 30 s at most, then `task_status`, each 30 s at most | 20 or more |
| AgentTaskScheduler | exits with 75 after 90 s; then `ats wait ID` | 2 |
| cargo-hauler | goes to the background if its estimate is longer than the harness allows, exit 75 | 1 to 2 |
| chill | waits in a hook before the command, so the time limit of the command starts only when it runs | 1 |

The turns are counted from the documented limits, not measured. `qex` arrives at our rule, and gives a reason we do not name: a loop that
watches a log or a process list waits for a sign that may never come. Its author counted four such loops that slept 95 hours in all.

chill's way is clever, but after 30 minutes its hook lets the command run anyway, so jobs overlap by design. A hook of Claude Code that reaches its own time
limit does the same ([docs](https://code.claude.com/docs/en/hooks)). For us that would break "no overlap".

## 3. A wait that is stopped

| Tool | The job |
|---|---|
| qrun, agent-task-queue, `qex submit --wait`, AgentTaskScheduler | goes on |
| `qex run`, xq, busybee, cargo-hauler | is ended by Ctrl-C (`qex run`, xq and cargo-hauler also by TERM) |
| pollock (a place, not a job) | keeps its place in line for 2 minutes |

So there is no common answer, and an agent that knows one tool may guess wrong about the next. That speaks for the line in
`2026-12-26-stopped-wait-says-the-job-goes-on.md`. `qex` prints there how to attach again, too.

cargo-hauler ends a job that nobody waits for on narrower grounds than the ones we [turned down](2026-12-25-a-job-nobody-waits-for.md): its caller is gone,
it has run three times as long as usual, and for ten minutes it used no CPU and printed nothing. It needs a history of run times. Noted, not proposed.

**What we lack.** Block's first version was a command in front of the build, like qrun. They gave it up because the harness's time limit hit commands that were
still in the queue, and the agents then ran the build directly ([post](https://engineering.block.xyz/blog/the-missing-piece-for-local-ai-development),
[README][atq]). With qrun the job goes on after that, so such an agent also runs it twice, side by side. Our block says that a quiet wait still runs and "do not
start another". It does not say *never run the command without qrun because the wait is long or was stopped*. incoda's
[rule for agents](https://github.com/deblasis/incoda/blob/main/AGENT-RULE.md) has this as its first rule, and adds that an agent tells its
user when the wait gets long. An implementer is at work on the block, so this is in the report and not in a ticket.

## 4. Getting agents into the queue

A queue binds only what goes through it. In rising order of force:

1. **A text**: all of them. Block says that Claude Code went on running Gradle directly until the text was there, and that a permission rule such as
   `Bash(./gradlew:*)` leads the agent past the queue.
2. **A line from a hook**: ramroom, when memory is short.
3. **A hook that acts before the command**: chill makes it wait, cargo-hauler rewrites it.

For qrun a hook that refuses would do, with no change to the program. Claude Code and Codex
([docs](https://learn.chatgpt.com/docs/hooks.md)) both run a hook before a shell command, and both block the command if the hook exits
with 2, with stderr as the reason. In Claude Code an `if` field picks commands by the pattern of a permission rule, and hooks from settings also run for subagents. In a project's settings:

```json
{"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "if": "Bash(cargo bench *)",
  "command": "echo 'Queue this: qrun run -- cargo bench ...' >&2; exit 2"}]}]}}
```

It costs nothing until an agent makes the mistake, and then one line. Only the project knows which commands are heavy, so it is a recipe and not something qrun can
bring along. `qrun run -- cargo bench` begins with another word, so the pattern should let it pass. **Not tried in a harness.** Claude Code does not promise that the filter catches everything, Codex runs a
project's hook only after the user has trusted it, and an agent can still hide the command in a script.

## 5. A project that queues its own heavy target

The other way to make the queue hard to miss is to put it into the project: `make test` calls `qrun run`. Then nobody has to know. Tried, with the
target `test: ; qrun run -- sh ./suite.sh`:

```
$ make test                  → ok, exit 0
$ qrun run -- make test      → failed (exit 2), and in its output:
qrun: task 1, the job this command runs in, already holds a place in group heavy; run this command without qrun
make: *** [test] Error 125
```

The agent that follows our block, "run anything heavy through qrun", breaks the project that did the same. The block warns of it, and the advice, to run the inner
command without qrun, means editing the `Makefile`, which then no longer protects who calls `make test` directly.

xq, incoda, busybee and lockout run the inner command at once, in the place that the outer job holds. incoda and xq give this very case as the reason. qrun could do so
where the line says "run this command without qrun" about the job's own group: it would do itself what it asks for.

- It would stay a refusal for a group held by a job further up, for a circle, for `wait`, and for a command that is already a task. There the advice is another one.
- Two such calls side by side in one job (`make -j2`) would overlap, inside one place of the group. Today both are refused. It is the same if the agent takes the advice.
- What the inner command prints goes straight to the log of the outer job, so nothing is saved twice. That was the reason against
  [printing all of the inner output](../knowledge.md#a-run-inside-a-job-prints-all-of-its-output-2026-12-26).
- The refusal could not catch a job that queues itself by mistake any more. It would just run, which is harmless.

## 6. How long the text is that every agent carries

Our block has about 2,400 characters (some 600 tokens, estimated) and is read in every session, also where nothing heavy is run. It is out of date after an upgrade until somebody
pastes it again. xq and loadmaster keep the text in the program and advise one line for `AGENTS.md`, in our words: before running
any check, run `loadmaster guide` and follow it. `qrun instructions` will exist in milestone 3, so for us this is a sentence in the README:

> Before you run a test suite, a benchmark or anything else heavy, run `qrun instructions` and follow it.

It costs one call in the sessions that need it. The price: an agent that skips the call knows nothing, where the block is always in view. Which of the two works better was
not measured, by them or by us.

## 7. Cancelling many jobs

Users of `qex` stopped some 50 jobs one by one, and each stop let the next job start ([#107](https://github.com/stephenc/qex/issues/107),
[#131](https://github.com/stephenc/qex/issues/131)); it now has a command for it. The same here, with three queued jobs:

- `cancel` 4, 5, 6 (oldest first, half a second apart): all three had started.
- `cancel` 9, 8, 7 (newest first): only the one that ran already.

`qrun cancel 5 6` is a usage error, exit 125. With one job at a time and few agents this is rare, and "newest first" solves it, so it is not proposed.

## What held

- **The daemon.** qex, busybee and cargo-hauler all have one that starts by itself, and all name the trouble of an old daemon with a new command after an
  upgrade. In cargo-hauler all jobs end with the daemon.
- **Sandboxes.** `qex` needs the same as qrun (a socket, a folder, a process that outlives the command) and gives the same first advice: let its commands run outside.
- **Exit codes.** `qex` keeps 97 to 127 for itself and reports a job's own code from 97 up as 97. qrun passes every code on and says in the result line
  what happened, so nothing is hidden. Both need the agent to read a line in the doubtful cases.
- **The same command twice.** `qex` starts it twice unless the caller gives a key; qrun compares by itself.

## Not checked

- Any of the tools in practice, and whether agents follow their texts better than ours.
- The dozen tools on ramroom's list, beyond that list.
- Whether the hook works as described in Claude Code or Codex.
