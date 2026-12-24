# Milestone 1, Agreed behaviour: review pack

**All nine things this milestone had to show were shown**, on one Mac. Nothing has been run on Linux yet, and qrun was not tried inside the real sandbox of an AI agent. Your sign-off opens milestone 2, which hardens what is here.

The same pack as a page, with drawn timelines: `index.html`.

## What qrun does now

- **One program is enough.** The first `qrun run` starts qrun's own background program (the "daemon", which holds the queue and runs the jobs). Nothing else to install, no setup.
- **Jobs of one group run one after the other**, or as many at once as your config file allows. That also holds after a crash of the daemon.
- **A job number belongs to one job for good.** An agent that uses an old number cannot hit somebody else's job.
- **A cancelled job says so**, with exit code 130, to everyone who waited for it.
- **An agent that keeps asking for the status** gets one line that tells it to stop asking.
- The tool was called agentq. It is now `qrun` everywhere: commands, settings, folders, messages.

## Was everything shown?

| To be shown | Shown | What was seen |
|---|---|---|
| [1. The config file sets the limit](#1-the-config-file-sets-a-groups-limit) | yes | limit raised from 1 to 2: two jobs run, before only one |
| [2. A cancelled job is reported](#2-a-cancelled-job-is-reported-as-cancelled) | yes | exit 130 and a result line, before "is gone" and exit 125 |
| [3. Which job a saved result is from](#3-an-old-result-says-which-job-it-is-from) | yes | one extra line names the job |
| [4. `submit` says what it did](#4-submit-says-what-it-did) | yes | one extra line, kept apart from the job number |
| [5. Asking again and again](#5-asking-for-the-status-again-and-again) | yes | one line in place of the table |
| [6. First run without pueue](#6-the-first-run-with-nothing-else-installed) | yes | works, and the job has the priority of the shell (31) |
| [7. A crash with a job running](#7-the-daemon-is-killed-while-a-job-runs) | yes | no overlap, no lost job; before, two jobs ran at once for 5.9 s |
| [8. An old number, another agent's job](#8-an-old-job-number-while-another-agents-job-runs) | yes | the other job is left alone; before, it was killed |
| [9. Two benchmarks at once](#9-two-benchmarks-started-at-the-same-moment) | yes | 5.9 s each directly, 3.1 s and 3.0 s through qrun, 3.0 s alone |

The full test suite was also run on this version, through qrun's own queue: `scripts/q run -g heavy -- cargo test`, 130 tests passed (44, 80 and 6), none failed, exit 0. For each of the five changes, the ticket log says that its tests failed before the change; that was not run again for this pack.

## The evidence

Every line below was printed by a real run on 24 December 2026, on a 10-core Mac (M2 Pro, macOS 27.2.1). `[exit N]` is the exit code of the command above it. "After" is qrun at commit `321e92f`. "Before" is commit `e220c07`, which has the built-in daemon but none of these changes; for number 6 it is `787fe8f`, from before the built-in daemon.

Changed for reading: the test folder and the home folder are written as `~`, and `[...]` marks lines that were left out. Where agents work side by side, `A$` and `B$` say whose command it is. The output of a command that waits is shown in one piece, so it can stand below a command that was typed later. The recordings are in `media/`.

### 1. The config file sets a group's limit

The group `gpu` exists with a limit of 1. The file is edited to 2, then two jobs are queued. Before, the edit had no effect on a group that already existed: job 1 waits.

**Before**

```text
$ sed -i '' 's/gpu = 1/gpu = 2/' ~/.config/qrun/config.toml; cat ~/.config/qrun/config.toml
[groups]
gpu = 2
[exit 0]
$ qrun submit -g gpu -- sleep 5
0
[exit 0]
$ qrun submit -g gpu -- sleep 6
1
[exit 0]
$ qrun status
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
   0 gpu      running     0.1s    1.0s ~/demo                       sleep 5
   1 gpu      queued      1.0s       - ~/demo                       sleep 6
[exit 0]
```

**After**

```text
$ sed -i '' 's/gpu = 1/gpu = 2/' ~/.config/qrun/config.toml; cat ~/.config/qrun/config.toml
[groups]
gpu = 2
[exit 0]
$ qrun submit -g gpu -- sleep 5
qrun: queued task 1 in group gpu
1
[exit 0]
$ qrun submit -g gpu -- sleep 6
qrun: queued task 2 in group gpu
2
[exit 0]
$ qrun status
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
   1 gpu      running     0.1s    1.0s ~/demo                       sleep 5
   2 gpu      running     0.1s    1.0s ~/demo                       sleep 6
[exit 0]
```

Left out at the top: the file with `gpu = 1`, and a first job that created the group. Numbers differ by one because numbers were still reused before.

### 2. A cancelled job is reported as cancelled

Agent A waits for a queued job. Agent B cancels it. Before, A was told that the job "is gone", with 125, the code for a fault of qrun itself. Now A gets a normal result line and 130.

**Before**

```text
B$ qrun cancel 1
qrun: cancelled task 1
[exit 0]
A$ qrun run -- echo hello
qrun: queued task 1 in group heavy
qrun: task 1 is gone (cancelled or already removed?)
[exit 125]
A$ qrun wait 1
qrun: task 1 is gone (cancelled or already removed?)
[exit 125]
```

**After**

```text
B$ qrun cancel 1
qrun: cancelled task 1
[exit 0]
A$ qrun run -- echo hello
qrun: queued task 1 in group heavy
qrun: no output
qrun: task 1 cancelled (exit 130), waited 2.0s, ran 0s, no log
[exit 130]
A$ qrun wait 1
qrun: saved result of task 1, created 2026-12-24 15:24:44: echo hello
qrun: no output
qrun: task 1 cancelled (exit 130), waited 2.0s, ran 0s, no log
[exit 130]
```

Left out at the top: `qrun submit -- sleep 6`, the job that kept the queue busy.

### 3. An old result says which job it is from

`wait` and `log` can answer from a saved result, after the job is over. They now first say which job that was.

**Before**

```text
$ qrun wait 0
qrun: 1 line
41 tests passed
qrun: task 0 ok (exit 0), waited 0.3s, ran 0.3s, log ~/bsaved/logs/20261224-152433-0.log
[exit 0]
$ qrun log 0
~/bsaved/logs/20261224-152433-0.log
[exit 0]
```

**After**

```text
$ qrun wait 0
qrun: saved result of task 0, created 2026-12-24 15:24:47: echo 41 tests passed
qrun: 1 line
41 tests passed
qrun: task 0 ok (exit 0), waited 0.3s, ran 0.3s, log ~/asaved/logs/20261224-152447.310093Z-0.log
[exit 0]
$ qrun log 0
qrun: saved result of task 0, created 2026-12-24 15:24:47: echo 41 tests passed
~/asaved/logs/20261224-152447.310093Z-0.log
[exit 0]
```

Left out at the top: `qrun run -- echo 41 tests passed`, the job itself.

### 4. `submit` says what it did

`submit` queues a job and returns at once. It now says so in a note. The note goes to the error channel, so a script that reads the output still gets only the number: the last command hides the note, and `2` is left.

**Before**

```text
$ qrun submit -- echo hi
0
[exit 0]
$ qrun submit -- sleep 3
1
[exit 0]
$ qrun submit -- sleep 3
qrun: identical command already queued or running, attached to task 1
1
[exit 0]
$ qrun submit -- sleep 4 2>/dev/null
2
[exit 0]
```

**After**

```text
$ qrun submit -- echo hi
qrun: queued task 0 in group heavy
0
[exit 0]
$ qrun submit -- sleep 3
qrun: queued task 1 in group heavy
1
[exit 0]
$ qrun submit -- sleep 3
qrun: identical command already queued or running, attached to task 1
1
[exit 0]
$ qrun submit -- sleep 4 2>/dev/null
2
[exit 0]
```

### 5. Asking for the status again and again

Three `status` calls, two seconds apart, with one job running and one waiting. You named this as one of the biggest problems in real use: agents that keep asking in place of waiting. (A person at a terminal always gets the table.)

**Before**

```text
$ qrun status
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
   0 heavy    running     0.3s    0.8s ~/demo                       sleep 7
   1 heavy    queued      1.0s       - ~/demo                       cargo bench
[exit 0]
$ qrun status
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
   0 heavy    running     0.3s    2.8s ~/demo                       sleep 7
   1 heavy    queued      3.1s       - ~/demo                       cargo bench
[exit 0]
$ qrun status
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
   0 heavy    running     0.3s    4.8s ~/demo                       sleep 7
   1 heavy    queued      5.1s       - ~/demo                       cargo bench
[exit 0]
```

**After**

```text
$ qrun status
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
   0 heavy    running     0.3s    0.8s ~/demo                       sleep 7
   1 heavy    queued      1.0s       - ~/demo                       cargo bench
[exit 0]
$ qrun status
qrun: no change since 2.0s ago; do not poll, a wait returns when its task is done
[exit 0]
$ qrun status
qrun: no change since 4.1s ago; do not poll, a wait returns when its task is done
[exit 0]
```

### 6. The first run with nothing else installed

No `pueue` can be found (first command, no output, exit 1), and the folder for qrun's files does not exist yet. Before, qrun asked you to install and start pueue. Now it starts its own daemon. The job prints its own priority: 31, the same as the shell it was typed in.

**Before**

```text
$ command -v pueue pueued
[exit 1]
$ ls "$QRUN_HOME"
ls: ~/pfirst: No such file or directory
[exit 1]
$ ps -o pri= -p $$
 31
[exit 0]
$ qrun run -- sh -c 'ps -o pri= -p $$'
qrun: pueue daemon is not running; fix: brew services start pueue
[exit 2]
```

**After**

```text
$ command -v pueue pueued
[exit 1]
$ ls "$QRUN_HOME"
ls: ~/afirst: No such file or directory
[exit 1]
$ ps -o pri= -p $$
 31
[exit 0]
$ qrun run -- sh -c 'ps -o pri= -p $$'
qrun: queued task 0 in group heavy
qrun: 1 line
 31
qrun: task 0 ok (exit 0), waited 0.3s, ran 0.3s, log ~/afirst/logs/20261224-152702.401873Z-0.log
[exit 0]
```

Why priority matters: a pueue started the usual way on a Mac is slowed down by the system. An [earlier measurement](../../docs/research/2026-12-24-queued-job-priority.md) found priority 20 and 7 to 13 times less processor time on a busy machine. That measurement was not repeated here.

### 7. The daemon is killed while a job runs

Job one runs, jobs two and three wait. Then the daemon is killed the hard way (`kill -9`), as a crash would. Each job notes the time every 0.1 seconds while it is alive, and the bars are drawn from those notes.

|  | Before | After |
|---|---|---|
| Job one, first and last sign of life | 15:25:37.603, 15:25:47.570 | 15:25:53.354, 15:25:55.971 |
| Daemon killed | 15:25:40.143 | 15:25:56.029 |
| Job two | 15:25:40.615 to 43.573 | 15:25:56.462 to 59.344 |
| Job three | 15:25:43.942 to 46.913 | 15:25:59.794 to 15:26:02.782 |
| Two jobs at once | 5.9 s | never |
| Queued jobs lost | none | none |

Before, the first job was reported as "killed, ran 2.9s", although it ran on for 7 more seconds. Now that report is true: the job is ended, and its last sign of life is 0.5 seconds before job two starts. The price: a job that is running when the daemon crashes is always lost, and has to be started again.

**Before**

```text
$ qrun status
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
   0 heavy    running     0.3s    2.7s ~/demo                       ./job.sh one 10
   1 heavy    queued      2.0s       - ~/demo                       ./job.sh two 3
   2 heavy    queued      1.0s       - ~/demo                       ./job.sh three 3
[exit 0]
$ pid=$(cat "$QRUN_HOME/daemon/pueue.pid"); kill -9 $pid
[exit 0]
1$ qrun run -- ./job.sh one 10
qrun: queued task 0 in group heavy
qrun: no output
qrun: task 0 killed (exit 137), waited 0.3s, ran 2.9s, log ~/bcrash/logs/20261224-152537-0.log
[exit 137]
2$ qrun run -- ./job.sh two 3
qrun: queued task 1 in group heavy
qrun: 1 line
two finished
qrun: task 1 ok (exit 0), waited 2.5s, ran 3.3s, log ~/bcrash/logs/20261224-152538-1.log
[exit 0]
3$ qrun run -- ./job.sh three 3
qrun: queued task 2 in group heavy
qrun: 1 line
three finished
qrun: task 2 ok (exit 0), waited 4.8s, ran 3.3s, log ~/bcrash/logs/20261224-152539-2.log
[exit 0]
$ qrun status
qrun: queue empty
[exit 0]
```

**After**

```text
$ qrun status
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
   0 heavy    running     0.3s    2.7s ~/demo                       ./job.sh one 10
   1 heavy    queued      2.0s       - ~/demo                       ./job.sh two 3
   2 heavy    queued      1.0s       - ~/demo                       ./job.sh three 3
[exit 0]
$ pid=$(cat "$QRUN_HOME/daemon/pueue.pid"); kill -9 $pid
[exit 0]
1$ qrun run -- ./job.sh one 10
qrun: queued task 0 in group heavy
qrun: no output
qrun: task 0 killed (exit 137), waited 0.3s, ran 2.8s, log ~/acrash/logs/20261224-152553.031778Z-0.log
[exit 137]
2$ qrun run -- ./job.sh two 3
qrun: queued task 1 in group heavy
qrun: 1 line
two finished
qrun: task 1 ok (exit 0), waited 2.4s, ran 3.3s, log ~/acrash/logs/20261224-152553.976652Z-1.log
[exit 0]
3$ qrun run -- ./job.sh three 3
qrun: queued task 2 in group heavy
qrun: 1 line
three finished
qrun: task 2 ok (exit 0), waited 4.8s, ran 3.3s, log ~/acrash/logs/20261224-152554.985809Z-2.log
[exit 0]
$ qrun status
qrun: queue empty
[exit 0]
```

`1$`, `2$` and `3$` are the three agents that queued the jobs. The script of the jobs is `media/crash-job.sh`. The kill was sent by process number, to the test's own daemon only.

### 8. An old job number while another agent's job runs

Agent A's job is over. Agent B starts one. Then A uses its old number once more, first to read the result, then to cancel. Before, B's job had been given the same number 0: A got **B's result**, and A's cancel **killed B's job**. Now A gets its own result, and the cancel finds nothing to cancel.

**Before**

```text
A$ qrun run -- echo result of agent A
qrun: queued task 0 in group heavy
qrun: 1 line
result of agent A
qrun: task 0 ok (exit 0), waited 0.3s, ran 0.3s, log ~/bids/logs/20261224-152513-0.log
[exit 0]
A$ qrun wait 0
qrun: 1 line
result of agent B
qrun: task 0 ok (exit 0), waited 0.1s, ran 6.3s, log ~/bids/logs/20261224-152514-0.log
[exit 0]
B$ qrun run -- sh -c 'sleep 6; echo result of agent B'
qrun: queued task 0 in group heavy
qrun: 1 line
result of agent B
qrun: task 0 ok (exit 0), waited 0.1s, ran 6.3s, log ~/bids/logs/20261224-152514-0.log
[exit 0]
A$ qrun cancel 0
qrun: cancelled task 0
[exit 0]
B$ qrun run -- sh -c 'sleep 5; echo second result of agent B'
qrun: queued task 0 in group heavy
qrun: no output
qrun: task 0 killed (exit 137), waited 0.1s, ran 1.5s, log ~/bids/logs/20261224-152521-0.log
[exit 137]
```

**After**

```text
A$ qrun run -- echo result of agent A
qrun: queued task 0 in group heavy
qrun: 1 line
result of agent A
qrun: task 0 ok (exit 0), waited 0.3s, ran 0.3s, log ~/aids/logs/20261224-152523.570291Z-0.log
[exit 0]
A$ qrun wait 0
qrun: saved result of task 0, created 2026-12-24 15:25:23: echo result of agent A
qrun: 1 line
result of agent A
qrun: task 0 ok (exit 0), waited 0.3s, ran 0.3s, log ~/aids/logs/20261224-152523.570291Z-0.log
[exit 0]
B$ qrun run -- sh -c 'sleep 6; echo result of agent B'
qrun: queued task 1 in group heavy
qrun: 1 line
result of agent B
qrun: task 1 ok (exit 0), waited 0.1s, ran 6.3s, log ~/aids/logs/20261224-152524.378520Z-1.log
[exit 0]
A$ qrun cancel 0
qrun: no task 0
[exit 125]
B$ qrun run -- sh -c 'sleep 5; echo second result of agent B'
qrun: queued task 2 in group heavy
qrun: 1 line
second result of agent B
qrun: task 2 ok (exit 0), waited 0.0s, ran 5.1s, log ~/aids/logs/20261224-152531.082302Z-2.log
[exit 0]
```

### 9. Two benchmarks started at the same moment

What qrun is for. One run keeps all 10 cores busy and takes 3.0 seconds alone. Started twice at once directly, both take almost twice as long, so both results are wrong. Through qrun they run one after the other, and each takes its true time.

|  | Start | End | Duration |
|---|---|---|---|
| Alone |  |  | 3.0 s |
| Directly, run 1 | 15:26:46.906 | 15:26:52.804 | 5.8 s |
| Directly, run 2 | 15:26:46.906 | 15:26:52.809 | 5.9 s |
| Through qrun, run 1 | 15:26:53.203 | 15:26:56.316 | 3.1 s |
| Through qrun, run 2 | 15:26:56.593 | 15:26:59.646 | 3.0 s |

```text
$ scripts/q run -g heavy -- scripts/overlap-demo.sh
[... 4 lines from the queue ...]
One run keeps all 10 cores busy. Alone it takes 3.0s.
run       start         end           duration
direct 1  15:26:46.906  15:26:52.804  5.8s
direct 2  15:26:46.906  15:26:52.809  5.9s
qrun 1    15:26:53.203  15:26:56.316  3.1s
qrun 2    15:26:56.593  15:26:59.646  3.0s
direct: the two runs overlapped
qrun: the two runs did not overlap
[... 2 lines from the queue ...]
[exit 0]
```

Through qrun, run 2 started 0.3 seconds after run 1 had ended. Both were done 6.4 seconds after the first one started, against 5.9 seconds directly: about as long, but with results that can be used. This is one run of the demo.

## Try it

In a terminal, in the project folder. `target/release/qrun` is already built there. All four were run for this pack; the numbers of the jobs will differ.

1. `target/release/qrun run -- sh -c 'echo hello; exit 3'; echo "exit $?"`  Expect: `hello`, a line `qrun: task 41 failed (exit 3), ...`, then `exit 3`. The job's exit code comes through.
2. `target/release/qrun submit -- sleep 20`, then twice `target/release/qrun status | cat`. Expect: a number, then the table, then `qrun: no change since ...; do not poll, ...`. If you leave out `| cat` you count as a person and always get the table.
3. `target/release/qrun wait 42`, with the number you got, and once more when it is done. Expect: it returns when the 20 seconds are over, with `ok (exit 0)`. The second time it answers at once and starts with `qrun: saved result of task 42, ...`.
4. `scripts/q run -g heavy -- scripts/overlap-demo.sh`  Expect: the table of number 9 after about 20 seconds, plus the wait if other jobs are queued. All cores are busy meanwhile. `scripts/q` is the wrapper this project uses to queue its own heavy work through qrun.

## Needs your decision

**The sign-off.** Answer "milestone 1 is signed off", or say what is wrong. Milestone 2 does not start before that.

**Eight questions.** None of them blocks the sign-off. "Yes to all" is a full answer. The recommendations for 1, 2 and 3 are in the project's notes; the others are the view of the agent that made this pack.

1. **Should the "do not poll" line also say how busy the queue is?** Another agent may have asked a second earlier, so an agent that asks for the first time can get only "no change". Recommended: yes, `qrun: 1 running, 2 queued, no change since 20s ago; ...`. ([Waiting ticket](../../tickets/needs-input/2026-12-24-first-status-shows-no-queue.md))
2. **Should an agent that repeats a command be warned that the running job is older than its last edit?** The same command attaches to the job that already runs, so an agent that fixed its code and tests again gets the result from before the fix. Recommended: yes, the note says how long that job has been running and that it does not see later changes.
3. **Should what a job leaves running be ended with it?** A server that a job started runs on beside the next job and disturbs a benchmark. Recommended: yes, end it. A job can then no longer leave something running on purpose, unless it detaches it.
4. **Should qrun point to a result that nobody has read?** If an agent's `run` is cut off, the job finishes unseen, and the same command runs it all again. Recommended: yes, one line that names the finished job.
5. **Should the note at queueing say how many jobs are ahead?** An agent has to choose between waiting and coming back later. Recommended: yes, `..., 3 ahead`.
6. **Should the path of the log be printed once, not twice, when output is cut?** Recommended: yes, it saves words in every long report.
7. **Should the text that people paste for their agents explain how to let qrun out of the agent's sandbox?** Today only the README does. Recommended: yes, with the release milestone.
8. **Should the daemon refuse callers that are inside a sandbox?** A sandboxed agent that can reach it can run anything outside its sandbox; in Codex with network access on, nobody has to allow that. Recommended: have it studied first, since nobody has checked whether it can be built.

Questions 2 to 8 are the ideas marked `PROPOSED` in [knowledge](../../docs/knowledge.md).

## Not checked, and known limits

- **Linux: nothing has been run.** The code for Linux is written, but it was never run there. It is part of milestone 2.
- **The real sandboxes of AI agents were not tried.** What the README says about Claude Code, Codex and Cursor comes from their documentation and source, and from sandbox rules like theirs on this Mac.
- **One machine, one version of macOS.** Each recording here is from one run.

Seven faults are known and first in line for milestone 2. What you could run into:

- A job that reads from the keyboard or from a pipe never ends, and holds up everything behind it. `qrun run -- cat` does it. ([ticket](../../tickets/open/2026-12-24-job-reading-input-hangs.md))
- A job that itself calls qrun for the same group waits for itself for ever, and the queue stands still until somebody cancels it. ([ticket](../../tickets/open/2026-12-24-job-that-calls-qrun-hangs.md))
- `qrun run ... | head -1` prints an internal error and exits 101, also when the job passed. ([ticket](../../tickets/open/2026-12-24-closed-pipe-exit-code.md))
- A job that prints one huge line, or a progress bar, floods the agent: only the number of lines is limited, not their length. ([ticket](../../tickets/open/2026-12-24-long-lines-unbounded-output.md))
- With a full disk, a job that passed can be reported as killed, and a job that was "not queued" can run all the same. ([ticket](../../tickets/open/2026-12-24-queue-file-cannot-be-saved.md))
- After an update of qrun, the old daemon goes on until the machine restarts, and what happens then is not settled. A damaged queue file makes the queue look empty without a word. ([ticket](../../tickets/open/2026-12-24-daemon-upgrade.md))
- Linux: a daemon started inside an agent's sandbox probably dies with that sandbox, and takes the jobs of other agents along. Read in the source, not run. ([ticket](../../tickets/open/2026-12-24-linux-no-daemon-inside-a-sandbox.md))

## Decisions made by agents

Fourteen, all marked "to review". Those a user would notice come first. Say which one you want changed; the others count as accepted when you say so.

- After a crash of the daemon, the job that was running is ended and reported as killed. It is never run a second time. ([record](../../docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md))
- Job numbers count up and are never given out again, also after a restart or an emptied cache. ([record](../../docs/decisions/2026-12-24-task-numbers-from-a-counter.md))
- If the daemon is frozen, a command gives up after about 20 seconds with exit code 2. ([record](../../docs/decisions/2026-12-24-client-time-limit-and-lock.md))
- Small gaps in the five changes. For example, lowering a limit never stops a job that is running. ([record](../../docs/decisions/2026-12-24-milestone-1-details.md))
- A config file that exists but cannot be read stops `run` and `submit`. It is not passed over in silence. ([record](../../docs/decisions/2026-12-24-config-read-error-lines.md))
- A mistake in the config file is reported in one line, with the line number and the reason. ([record](../../docs/decisions/2026-12-24-config-syntax-error-line.md))
- If the config file is broken when the daemon starts again, waiting jobs go on one at a time. ([record](../../docs/decisions/2026-12-24-limit-before-resume.md))
- The names of saved logs carry the time in UTC, not local time. What you read on screen stays local. ([record](../../docs/decisions/2026-12-24-saved-result-names-in-utc.md))
- If you delete the folder of a running daemon, qrun does not touch that daemon. It names the process, and you end it by hand. ([record](../../docs/decisions/2026-12-24-launch-details.md))
- Two daemons can never work on one queue. A paused group is started again by the next command. ([record](../../docs/decisions/2026-12-24-daemon-lifetime-lock.md))
- Jobs that somebody puts into qrun's queue with pueue's own program get numbers above 1000000000. ([record](../../docs/decisions/2026-12-24-ids-of-tasks-qrun-did-not-queue.md))
- If the daemon disappears in the middle of a cancel, the result "cancelled" is kept. ([record](../../docs/decisions/2026-12-24-cancelled-result-of-lost-daemon.md))
- An absurdly large limit is reported as a mistake in the file, without the name of the group. ([record](../../docs/decisions/2026-12-24-limit-beyond-64-bits.md))
- qrun stays on pueue and gets no scheduler of its own. (Its second half was replaced by your choice of a built-in daemon.) ([record](../../docs/decisions/2026-12-24-stay-on-pueue.md))

## Waiting on your review

No tickets. Nothing in `tickets/review/`.

## Docs written or changed

There is no earlier milestone to compare with: all of `docs/` was written in this one. To read how qrun behaves, start with these.

- What qrun is for: [goals](../../docs/goals.md), [knowledge](../../docs/knowledge.md), [architecture](../../docs/architecture.md)
- Each command and part: [run](../../docs/features/run.md), [submit and wait](../../docs/features/submit-wait.md), [status](../../docs/features/status.md), [log](../../docs/features/log.md), [cancel](../../docs/features/cancel.md), [groups](../../docs/features/groups.md), [daemon](../../docs/features/daemon.md)
- For users: [README](../../README.md)
- What was looked into: [research](../../docs/research/README.md), 8 findings

## Tickets done

20, all of this milestone.

- [Run jobs through a built-in, private daemon that starts by itself](../../tickets/done/2026-12/2026-12-24-built-in-daemon.md)
- [Give a reason when the TOML parser's error message is empty](../../tickets/done/2026-12/2026-12-24-config-error-empty-reason.md)
- [Print config errors as one line with the qrun prefix](../../tickets/done/2026-12/2026-12-24-config-errors-one-line.md)
- [Make the config file set a group's limit on every queueing command](../../tickets/done/2026-12/2026-12-24-config-sets-group-limit.md)
- [Never ignore a bad config file, and always name the reason](../../tickets/done/2026-12/2026-12-24-config-silently-ignored.md)
- [Never let two jobs overlap after a daemon crash](../../tickets/done/2026-12/2026-12-24-daemon-crash-overlap.md)
- [Launch the daemon through the operating system, at full priority](../../tickets/done/2026-12/2026-12-24-daemon-reduced-priority.md)
- [Find why the daemon-stop test found no process id after a successful status](../../tickets/done/2026-12/2026-12-24-daemon-stop-test-fails-without-pid.md)
- [Add scripts/q so the loop queues heavy commands through its own qrun](../../tickets/done/2026-12/2026-12-24-dogfood-queue-wrapper.md)
- [Never let wait, log or cancel act on another job that was given the same id](../../tickets/done/2026-12/2026-12-24-id-names-another-job.md)
- [Make the integration tests fail, not skip, when the pueue daemon is down](../../tickets/done/2026-12/2026-12-24-integration-tests-need-the-daemon.md)
- [Add a script that shows two jobs overlapping without qrun and not with it](../../tickets/done/2026-12/2026-12-24-overlap-demo-script.md)
- [Prove that pueue's daemon can run inside our own binary](../../tickets/done/2026-12/2026-12-24-prove-built-in-daemon.md)
- [Push to origin main was refused](../../tickets/done/2026-12/2026-12-24-push-refused.md)
- [Rename the tool from agentq to qrun](../../tickets/done/2026-12/2026-12-24-rename-to-qrun.md)
- [Report a cancelled queued task as cancelled with exit 130](../../tickets/done/2026-12/2026-12-24-report-cancelled-queued-task.md)
- [Print which task a saved result belongs to in wait and log](../../tickets/done/2026-12/2026-12-24-saved-result-line.md)
- [Answer a repeated status check with one "do not poll" line](../../tickets/done/2026-12/2026-12-24-status-repeat-check.md)
- [Make submit print the queued note on stderr](../../tickets/done/2026-12/2026-12-24-submit-prints-queued-note.md)
- [Talk to the daemon directly and drop the pueue program](../../tickets/done/2026-12/2026-12-24-typed-pueue-client.md)

## Raised, and left for later

Besides the seven faults above and the waiting ticket of question 1: 7 tickets, less urgent. The one on licences is for milestone 3, the others are for milestone 2.

- [Do not report a job that never started as a job that failed with exit 1](../../tickets/open/2026-12-24-job-that-never-started.md)
- [Say what happens to the daemon on Linux when the user logs out](../../tickets/open/2026-12-24-linux-logout-ends-the-daemon.md)
- [Check that queued jobs can use Documents, Desktop and Downloads on macOS](../../tickets/open/2026-12-24-macos-protected-folders.md)
- [Say that a sandbox blocks qrun instead of that the daemon is not running](../../tickets/open/2026-12-24-say-when-a-sandbox-blocks-qrun.md)
- [Ship the licence notices of the crates compiled into qrun](../../tickets/open/2026-12-24-ship-dependency-licences.md)
- [Fix small faults an agent meets on the command line](../../tickets/open/2026-12-24-small-cli-faults.md)
- [Clean up finished jobs that nobody waited for](../../tickets/open/2026-12-24-uncollected-tasks-stay-for-ever.md)
