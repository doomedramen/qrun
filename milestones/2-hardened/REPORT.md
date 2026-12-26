# Milestone 2, Hardened: review pack

The same pack as a page, easier on a phone: `index.html`.

**May milestone 3 be built on this? Yes, after one repair.** All twelve faults shown below are fixed. But one test is red on GitHub's Mac, and nobody knows yet whether the test or qrun is at fault. My advice: sign off, and have the loop clear that up before it starts anything else.

**Solid now**

- A cancelled job is really over, and a finished one leaves nothing running that could disturb the next.
- A job is not reported wrong or lost without a word after a crash, on a full disk, or when an agent's `run` is cut off.
- A job can no longer hold up the queue for ever by reading input, or by waiting for itself or for a job that waits for it.
- What an agent gets to read is bounded, error messages included.
- Linux works, with and without systemd. In milestone 1 nothing had been run there.

**Still open**

- The red test on GitHub's Mac ([ticket](../../tickets/open/2026-12-26-mac-test-of-the-ending-daemon-red-on-github.md), filed today).
- In a few unusual container and sandbox setups on Linux, `qrun submit` can still lose a job ([known gaps](#known-gaps)).
- What runs under `sudo` cannot be ended, and goes on beside the next job.

**Yours to decide:** [four short questions](#your-answers) at the end. The sign-off also accepts the [decisions agents made](#decisions-made-by-agents).

## What was fixed

Twelve cases that matter when several agents share a machine. "Before" is qrun at the end of milestone 1. Cases 3 and 4 are taken from their tickets, the other ten were run for this pack on 26 December 2026.

The names link to what was typed and printed.

| | Case | Before | Now |
|---|---|---|---|
| 1 | [A cancelled job went on](media/01-cancelled-job.txt) | The part under `timeout` ran on for 5 seconds beside the next job | It is gone before the next job starts |
| 2 | [A finished job left a server running](media/02-leftover-server.txt) | The next job found the server still on its port | The port is free |
| 3 | [A process freed its port late (macOS)](media/03-port-freed-late.txt) | The next job could start up to 36 ms too early. From the ticket | It waits until the port is free. From the ticket |
| 4 | [A job left something under `sudo` (macOS)](media/04-sudo-leftover.txt) | Nothing the job left was ended. From the ticket | All but the `sudo` process is ended. From the ticket; a real `sudo` was not tried |
| 5 | [A cleanup deleted the daemon's folder (Linux)](media/05-second-daemon.txt) | A second daemon started, and two jobs overlapped | The command stops with exit 2 and says what to do |
| 6 | [`submit` as the only command of a container](media/06-submit-in-a-container.txt) | It printed a number and exit 0, and the job was lost | It says to use `run`, exit 2; `run` works |
| 7 | [One agent's `run` was stopped by its harness (Linux without systemd)](media/07-harness-stops-a-run.txt) | The daemon died with it, and agent B's job was killed | B's job passes |
| 8 | [The disk was full for a moment](media/08-full-disk.txt) | A job that passed was reported as killed; one that "failed to queue" ran all the same | The passed job says `ok`; the other never runs |
| 9 | [The daemon crashed and its queue file was damaged](media/09-damaged-queue.txt) | `queue empty`, exit 0. Waiting jobs were gone without a word | The jobs still have to be queued again, but it says so and keeps the old file |
| 10 | [A job read its input](media/10-job-that-reads-input.txt) | It hung for ever, and so did every job behind it | It ends at once |
| 11 | [A job printed one huge line; a long command was mistyped](media/11-output-without-limit.txt) | 2,000,168 and 20,111 characters for the agent to read | 711 and 174 |
| 12 | [Two agents' jobs waited for each other](media/12-jobs-that-wait-for-each-other.txt) | Both groups stood still until somebody cancelled | The second is refused with a reason, exit 125, and the first passes |

**The overlap demo.** Two benchmark runs start at the same moment, first directly, then through qrun.

| | Alone | Both directly | Both through qrun | Overlap through qrun |
|---|---|---|---|---|
| [Linux](media/overlap-linux.txt) | 3.2 s | 7.7 s and 7.7 s | 3.6 s and 3.7 s | none |
| [macOS](media/overlap-macos.txt) | 2.6 s | 2.6 s and 2.5 s | 2.3 s and 2.2 s | none |

So as not to disturb other work, the demo had one processor core on Linux, and used only one of ten on the Mac. That is why the direct runs on the Mac did not slow each other down here: that row shows only the order. With all cores the Mac took 5.9 s each directly and about 3 s through qrun, in the [pack of milestone 1](../1-agreed-behaviour/REPORT.md).

## Is the milestone done?

| The roadmap asks | Met | Evidence |
|---|---|---|
| Every statement in the feature docs has a named test | yes, with a list of exceptions | "Works when" at the end of each [feature doc](../../docs/features/daemon.md#works-when); a test checks that the named tests exist. Tried by hand only: logout, `sudo`, containers, the question macOS asks about Documents, a really full disk, an older qrun. The sandboxes of Claude Code and Codex were imitated on Linux, not used |
| The audit's cases cannot cause a wrong exit code, a lost or doubled job, an overlap or endless output | yes | Table of all 14 cases in [this ticket](../../tickets/done/2026-12/2026-12-24-tests-for-the-commands.md). One stays by your choice: a repeated command attaches also if its environment differs |
| The daemon works on Linux, with and without systemd, also after a crash | yes | Both Linux jobs pass in the newest CI run, crash tests included |
| CI is green on macOS and Linux | **no** | Newest run in which all jobs ran: [51952484408](https://github.com/doomedramen/qrun/actions/runs/51952484408), of today's `main` (`fe3c68e`). Linux and the oldest Rust pass; macOS fails 2 of 223 integration tests |

About the red run: in one test, short jobs were still being waited for after two minutes. The same test also failed in the run before, in another way. The last green run was [51938456319](https://github.com/doomedramen/qrun/actions/runs/51938456319), two hours earlier. On the project's own Mac the whole suite passed (342 tests, [ticket](../../tickets/done/2026-12/2026-12-24-tests-for-the-daemon.md)). The second failure looks like a fault of the test itself. Two older red runs (51811827123 and 51882396313) say "The job was not acquired by Runner": they ran no test on macOS.

## What you will notice

- **Background processes end with their job.** To keep one on purpose, detach it. macOS: `qrun run -- sh -c 'set -m; CMD &'`. Linux: `qrun run -- setsid -w sh -c 'CMD &'`. `&` or `nohup` alone is not enough.
- **A mistyped qrun command exits with 125**, like every error of qrun itself. It was 2, which now means only that the daemon cannot be reached.
- **A job gets empty input.** What is piped into `qrun run` does not reach it.
- **Shell errors begin with `/bin/sh:`** where they began with `sh:` ([example](media/13-shell-errors.txt)). It matters only to a script that compares the text.
- **`result unknown (exit 125)`** is a new result, for the rare case that the daemon could not even note how a job ended. The job may have done all its work.
- **A pause of up to 3 seconds** if something a job left cannot be ended, such as a `sudo` process. Meanwhile no job starts in any group and no command is answered.

## Known gaps

- **`submit` can still lose a job on Linux**, although it prints a number:
  - as the only command of a container with `docker run --init`, or through `sh -c` on Debian and Ubuntu ([seen again today](media/gap-submit-with-init.txt) with `--init`). `qrun run` works there;
  - when the daemon it reaches runs in another sandbox or container, and that one ends;
  - in Codex's sandbox, when qrun is not the whole command (`cd DIR; qrun submit`), and in some other sandboxes. Letting qrun run outside the sandbox, as the README says, prevents it.
- **In Claude Code's sandbox on Linux you get only a warning** that the daemon ends with the sandbox. qrun cannot tell there whether the sandbox is for one command or for the whole session.
- **A `sudo` process cannot be ended.** After a finished job it goes on beside the next one, and only the daemon's log names it. `cancel` does not mention it. After a crash qrun is strict: it starts nothing and names the process until somebody ends it.
- **A real process of another user inside a job was never tried on a Mac**, because agents may not use `sudo` there. A stand-in was tested.
- **Two rare faults were moved to milestone 3**: on Linux, a command can wait without end for a frozen daemon that very many commands have already asked ([ticket](../../tickets/open/2026-12-26-linux-full-queue-of-a-frozen-daemon.md)); and the advice `kill N` can name the wrong process if containers share one qrun folder ([ticket](../../tickets/open/2026-12-26-kill-advice-of-a-job-without-a-record.md)).

## Decisions made by agents

32 wait for your review. These eight change what you or an agent meets. Name one to change it; the sign-off accepts the others.

1. **Everything a job started ends with it**, also what `timeout` or a test runner put into a group of its own. Only what has detached itself stays. The alternative, ending only the job's own process group, let such parts run on. ([record](../../docs/decisions/2026-12-24-which-processes-belong-to-a-job.md), which replaces part of [this one](../../docs/decisions/2026-12-24-how-a-finished-job-is-cleaned-up.md))
2. **`cancel` does not end other jobs that the cancelled one was waiting for.** It names them, with the command to end each. Ending them too could take a job from somebody else who waits for it. ([record](../../docs/decisions/2026-12-24-cancel-names-the-jobs-left.md))
3. **If jobs would wait for each other for ever, the last to wait is refused** with exit 125. Now and then that hits a job that would have got through. The alternative was only a warning in the README. ([record](../../docs/decisions/2026-12-24-refuse-the-wait-that-closes-a-circle.md))
4. **One user has one queue, whatever `HOME` says.** `QRUN_HOME` is the way to a separate one. The alternative, going by `HOME` with a note, would still let jobs overlap. ([record](../../docs/decisions/2026-12-24-the-user-names-the-queue.md))
5. **The daemon ends itself after 10 idle minutes**, so an upgrade takes effect by itself. No command ever stops a daemon. The alternative, a newer qrun stopping an idle older daemon, is quicker but ends a process others use. ([record](../../docs/decisions/2026-12-24-daemon-ends-itself-when-idle.md))
6. **A report has at most 25,000 characters**, oldest lines left out first, unless the caller asks for a number of lines with `--tail`. A limit there too would leave only `log --print` to see more. ([record](../../docs/decisions/2026-12-24-limit-on-the-whole-report.md))
7. **A result nobody could note is called unknown**, not failed or killed. The alternative, keeping a shell around each job to write down its exit code, would change how every job runs. ([record](../../docs/decisions/2026-12-24-results-the-queue-file-lacks.md))
8. **On Linux qrun starts no daemon where it is certain to be killed with the command**, and warns where it may be. Refusing in every such sandbox would break sessions that work. ([record](../../docs/decisions/2026-12-25-no-daemon-where-the-sandbox-kills-it.md))

<details><summary>The other 23, one line each</summary>

Where a later record has changed a point, the line gives what holds now.

- A job on Linux that writes to `/dev/stderr` with `>` still empties its own log; `>&2` is safe. ([record](../../docs/decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md))
- A line overwritten by a progress bar leaves no colour on. ([record](../../docs/decisions/2026-12-24-an-overwritten-line-takes-back-colours.md))
- Details of the short notes you chose, such as what counts as "ahead". ([record](../../docs/decisions/2026-12-24-details-of-the-notes.md))
- A line that is too long shows its first and last 250 characters. ([record](../../docs/decisions/2026-12-24-how-a-cut-line-looks.md), partly changed)
- A cut line can end with codes that take colours back, and runs of NUL bytes are left out. ([record](../../docs/decisions/2026-12-24-what-a-report-leaves-out.md))
- qrun blames a sandbox only where the file's owner and mode do not explain the error. `wait` and `log` still answer from saved results. ([record](../../docs/decisions/2026-12-24-how-qrun-tells-a-sandbox.md), partly changed)
- Small gaps of this milestone, for example: a result nobody collected is removed after 7 days. ([record](../../docs/decisions/2026-12-24-milestone-2-details.md), partly changed)
- A job that never started gives a reason and has no log, exit 125. ([record](../../docs/decisions/2026-12-24-report-of-a-job-that-never-started.md), partly changed)
- A queue file that cannot be read is kept under a name with the time. ([record](../../docs/decisions/2026-12-24-setuid-programs-and-the-kept-queue-file.md), partly changed)
- On Linux, systemd ends only the daemon; qrun ends the jobs itself, as on macOS. ([record](../../docs/decisions/2026-12-24-systemd-unit-leaves-processes-alone.md))
- Only the daemon empties its own log, never a command. ([record](../../docs/decisions/2026-12-24-the-daemon-empties-its-own-log.md))
- A refused command is told only what qrun knows, and never to run a queued command again. ([record](../../docs/decisions/2026-12-24-what-a-refused-command-is-told.md))
- What a finished job leaves is ended at the moment its end is noted. ([record](../../docs/decisions/2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md), partly changed)
- A job is stopped first and then ended from the outside in, so that nothing of it goes on meanwhile. ([record](../../docs/decisions/2026-12-25-a-job-is-ended-from-the-outside-in.md))
- On Linux, a daemon whose folder is gone is found in the system's process list. ([record](../../docs/decisions/2026-12-25-a-lost-daemon-is-found-in-proc.md))
- On Linux without systemd, the daemon is no child of the command that started it. ([record](../../docs/decisions/2026-12-25-a-parent-for-a-daemon-that-starts.md))
- `cancel` first makes sure that the queue can be saved. ([record](../../docs/decisions/2026-12-25-cancel-has-the-queue-saved-first.md), partly changed)
- `cancel` holds a queued job before it removes it, so that `cancelled` is always true. ([record](../../docs/decisions/2026-12-25-cancel-holds-a-queued-job-first.md))
- If the daemon is lost with a job in hand, `run` and `submit` say that the job may have run. ([record](../../docs/decisions/2026-12-25-doubt-about-a-job-is-kept.md))
- They say `not queued` only when that is certain. ([record](../../docs/decisions/2026-12-25-not-queued-only-when-certain.md), partly changed)
- On macOS, a process of another user is recognised as part of the job, so the rest of the job can be ended. ([record](../../docs/decisions/2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md), partly changed)
- On macOS, the next job waits until an ending process has let go of its ports. ([record](../../docs/decisions/2026-12-26-a-process-that-is-ending-is-waited-for.md))
- Jobs that are slow to end share the 3 seconds, and get what the others did not need. ([record](../../docs/decisions/2026-12-26-late-jobs-get-the-time-that-is-left.md))

</details>

## Ideas waiting for a yes or no

15 ideas from agents, with my advice. Details are under `PROPOSED` in [knowledge](../../docs/knowledge.md). "Yes to your advice" settles all of them.

| Idea | Advice |
|---|---|
| A stopped `run` or `wait` says that its job goes on, and how to end it. One agent did not know, and its job held the queue for 33 minutes | **yes** |
| `log` says when it shows a copy of a job that still runs. An agent can take such a job for hung | **yes** |
| Tell agents to put a time limit into a command that may hang (words only) | **yes** |
| Three lines of advice for benchmarks (words only) | **yes** |
| `status` shows the end of a long folder name, which is what tells worktrees apart, and marks a job whose wait was stopped | **yes** |
| A finished job says how busy the machine was with other things: `others used 9.1 of 10 cores` | **yes, after the release** |
| Low priority for long jobs: one starts only when no ordinary job waits. Asked for by agents of another project | **yes, after the release** |
| Keep the computer awake while a job runs | later; it also drains a laptop's battery |
| A result that could not be printed counts as unread | later; does not help with background commands in Claude Code |
| A group that runs only while no other does | no; put everything heavy into one group |
| Refuse a job's own group only when it would really wait for ever | no; the simple rule is safe |
| A `run` inside a job prints all its output | no; saves the output twice |
| Sign the release with an Apple Developer ID, so that macOS does not ask again after an upgrade | no for now; needs a paid account |
| An unknown name in the config file is an error | no; an older qrun would refuse a newer file |
| End a job some time after its wait was stopped | no; it would kill jobs that somebody still wants |

## Try it

These use a queue of their own, so your real one is left alone. Steps 2 to 4 were run for this pack, with another folder.

1. `export QRUN_HOME=/tmp/qrun-try`
2. `qrun run -- cat` returns at once with `ok (exit 0)`. Before, it never returned.
3. `qrun run -- sh -c 'sleep 300 & echo done'`, then `pgrep -fl 'sleep 300'` finds nothing.
4. `qrun submit -- sh -c 'timeout 60 sleep 61; true'`, then `qrun cancel ID` with the number you got; `pgrep -fl 'sleep 61'` finds nothing.
5. In the project folder: `scripts/overlap-demo.sh "$(command -v qrun)"` shows the demo with all cores. They are busy for about 20 seconds, so do it while nothing else matters. Not run at full load for this pack.

The daemon of this trial ends by itself after 10 minutes. Then you can delete the folder.

## Next: milestone 3, Released

Ten tickets are written, among them the binaries, the licences and the crate, and `qrun status --watch`, the live table [you asked for](../../tickets/open/2026-12-26-status-watch-for-people.md).

<details><summary>All ten</summary>

- [Put only what the build needs into the published crate](../../tickets/open/2026-12-24-crate-holds-only-the-crate.md)
- [Show Gemini CLI a sign of life while waiting, and the "do not poll" line](../../tickets/open/2026-12-24-gemini-cli-wait-and-status.md)
- [Make the agent instructions true in every harness they name, and in its sandbox](../../tickets/open/2026-12-24-instructions-true-in-each-harness.md)
- [Build release binaries, with an install that is safe while the daemon runs](../../tickets/open/2026-12-24-release-binaries.md)
- [Say in the docs that jobs of different groups run at the same time](../../tickets/open/2026-12-24-say-that-groups-overlap.md)
- [Ship the licence notices of the crates compiled into qrun](../../tickets/open/2026-12-24-ship-dependency-licences.md)
- [Find the home folder of users from a directory service in the static Linux build](../../tickets/open/2026-12-25-static-build-does-not-know-every-user.md)
- [Do not name a process of another container in the advice of a job without a record](../../tickets/open/2026-12-26-kill-advice-of-a-job-without-a-record.md)
- [Give up on a frozen daemon also when its connection queue is full on Linux](../../tickets/open/2026-12-26-linux-full-queue-of-a-frozen-daemon.md)
- [Add `qrun status --watch`, a live table for a person at a terminal](../../tickets/open/2026-12-26-status-watch-for-people.md)

</details>

<details><summary>Closed in this milestone: 53 tickets, and the docs that changed</summary>

No ticket waits in `tickets/review/`. Changed since milestone 1: the [README](../../README.md), all seven [feature docs](../../docs/README.md), [architecture](../../docs/architecture.md), [knowledge](../../docs/knowledge.md), and new [decisions](../../docs/decisions/README.md) and [research](../../docs/research/README.md).

- [Keep one queue for a user when a command has another HOME](../../tickets/done/2026-12/2026-12-24-another-home-is-another-queue.md)
- [Do not let a cancelled job's own jobs go on without a word](../../tickets/done/2026-12/2026-12-24-cancel-leaves-what-the-job-queued.md)
- [Do not say "cancelled" when the daemon could not save that](../../tickets/done/2026-12/2026-12-24-cancel-while-queue-cannot-be-saved.md)
- [End all of a cancelled job, also what `timeout` or cargo-nextest started](../../tickets/done/2026-12/2026-12-24-cancelled-job-goes-on.md)
- [Run the checks on GitHub for macOS and Linux](../../tickets/done/2026-12/2026-12-24-ci-on-github.md)
- [Exit with the job's code when the reader of the output goes away](../../tickets/done/2026-12/2026-12-24-closed-pipe-exit-code.md)
- [Show the start and the end of a cut line, and fix what else the review of the output limit found](../../tickets/done/2026-12/2026-12-24-cut-line-hides-its-end.md)
- [Let the daemon end itself when idle, so that an upgrade takes effect](../../tickets/done/2026-12/2026-12-24-daemon-upgrade.md)
- [End what a finished job leaves running, before the next job starts](../../tickets/done/2026-12/2026-12-24-end-what-a-finished-job-leaves.md)
- [Say in the "do not poll" line of status what is in the queue](../../tickets/done/2026-12/2026-12-24-first-status-shows-no-queue.md)
- [Keep the last task id when the disk is full](../../tickets/done/2026-12/2026-12-24-full-disk-empties-last-id.md)
- [Decide how agents may run qrun on Linux before a change is merged](../../tickets/done/2026-12/2026-12-24-how-agents-run-linux.md)
- [Give every job an empty input, so that a job that reads it does not hang the queue](../../tickets/done/2026-12/2026-12-24-job-reading-input-hangs.md)
- [Do not let a job that calls qrun wait for itself](../../tickets/done/2026-12/2026-12-24-job-that-calls-qrun-hangs.md)
- [Do not report a job that never started as a job that failed with exit 1](../../tickets/done/2026-12/2026-12-24-job-that-never-started.md)
- [On Linux, keep the daemon alive after the sandbox or the login that started it](../../tickets/done/2026-12/2026-12-24-linux-daemon-outlives-its-caller.md)
- [On Linux, keep the output of a job that writes to /dev/stderr](../../tickets/done/2026-12/2026-12-24-linux-dev-stderr-empties-log.md)
- [Say what happens to the daemon on Linux when the user logs out](../../tickets/done/2026-12/2026-12-24-linux-logout-ends-the-daemon.md)
- [On Linux, start no second daemon beside one whose directory was deleted](../../tickets/done/2026-12/2026-12-24-linux-second-daemon-beside-a-lost-one.md)
- [Never delete the log of a daemon that is alive](../../tickets/done/2026-12/2026-12-24-log-of-a-live-daemon-deleted.md)
- [Bound the size of the printed output, not only its number of lines](../../tickets/done/2026-12/2026-12-24-long-lines-unbounded-output.md)
- [Compare a job with a shell that has no extra files open](../../tickets/done/2026-12/2026-12-24-mac-test-red-on-github.md)
- [Check that queued jobs can use Documents, Desktop and Downloads on macOS](../../tickets/done/2026-12/2026-12-24-macos-protected-folders.md)
- [Tell an agent what is ahead, what it attached to and what it has not read](../../tickets/done/2026-12/2026-12-24-notes-of-run-and-submit.md)
- [Queue this project's heavy commands in qrun alone, without agentq](../../tickets/done/2026-12/2026-12-24-one-queue-without-agentq.md)
- [Do not lose the end of a colour in a line that was overwritten](../../tickets/done/2026-12/2026-12-24-overwritten-line-loses-its-reset.md)
- [Report the true result when the daemon cannot save its queue](../../tickets/done/2026-12/2026-12-24-queue-file-cannot-be-saved.md)
- [Say that a sandbox blocks qrun instead of that the daemon is not running](../../tickets/done/2026-12/2026-12-24-say-when-a-sandbox-blocks-qrun.md)
- [Fix small faults an agent meets on the command line](../../tickets/done/2026-12/2026-12-24-small-cli-faults.md)
- [Study whether the daemon can refuse callers that are inside a sandbox](../../tickets/done/2026-12/2026-12-24-study-refusing-sandboxed-callers.md)
- [Make the built-in daemon and the test suite work on Linux](../../tickets/done/2026-12/2026-12-24-suite-passes-on-linux.md)
- [Keep the tests' commands from waiting for the children of other tests](../../tickets/done/2026-12/2026-12-24-test-commands-wait-for-foreign-children.md)
- [Name a test for every statement about the commands](../../tickets/done/2026-12/2026-12-24-tests-for-the-commands.md)
- [Name a test for every statement about the daemon](../../tickets/done/2026-12/2026-12-24-tests-for-the-daemon.md)
- [Give every integration test a QRUN_HOME that no other test has](../../tickets/done/2026-12/2026-12-24-tests-that-share-a-home.md)
- [Keep the tests of scripts/q from failing with "Text file busy" on Linux](../../tickets/done/2026-12/2026-12-24-text-file-busy-in-the-tests-of-q.md)
- [Do not let two jobs wait for each other's group](../../tickets/done/2026-12/2026-12-24-two-jobs-wait-for-each-other.md)
- [Make two tests of the idle daemon independent of the machine's load](../../tickets/done/2026-12/2026-12-24-two-unsteady-tests-of-the-idle-daemon.md)
- [Clean up finished jobs that nobody waited for](../../tickets/done/2026-12/2026-12-24-uncollected-tasks-stay-for-ever.md)
- [Keep a queue file that cannot be read, and say what to do after a crash](../../tickets/done/2026-12/2026-12-24-unreadable-queue-file.md)
- [Say only what is true when run refuses, and print no more than the job wrote](../../tickets/done/2026-12/2026-12-24-what-run-refuses-and-prints.md)
- [Do not say "cancelled" for a queued job that starts and ends just before its removal](../../tickets/done/2026-12/2026-12-25-cancel-says-cancelled-of-a-job-that-ran.md)
- [On Linux without systemd, keep the daemon out of the process tree of the run that starts it](../../tickets/done/2026-12/2026-12-25-daemon-dies-with-the-run-that-started-it.md)
- [On macOS, end the rest of a finished job also if a process of another user is among it](../../tickets/done/2026-12/2026-12-25-group-with-a-process-of-another-user.md)
- [On macOS a stopped job can end before the rest of it has](../../tickets/done/2026-12/2026-12-25-macos-ends-a-stopped-job-early.md)
- [Do not say "not queued" of a job that started while its removal was refused](../../tickets/done/2026-12/2026-12-25-refused-removal-is-taken-for-gone.md)
- [Lose no job without a word when qrun submit is process 1, and say how to get past a lost daemon](../../tickets/done/2026-12/2026-12-25-submit-as-the-first-process-of-a-container.md)
- [Find out why two tests fail now and then on macOS, one of which looks like an overlap](../../tickets/done/2026-12/2026-12-25-two-tests-fail-now-and-then-on-macos.md)
- [Say what may have happened to a job when the queue stays unsavable and the daemon does not come back](../../tickets/done/2026-12/2026-12-25-unsaved-job-when-the-daemon-stays-away.md)
- [Do not let the shell read a command that begins with a dash as its own options](../../tickets/done/2026-12/2026-12-26-command-that-begins-with-a-dash.md)
- [Give each job its share of the time when several must be ended, also after one that cannot be](../../tickets/done/2026-12/2026-12-26-each-job-gets-its-share-of-the-time.md)
- [Say in each decision record which of its points a later one has changed, and correct four stale remarks](../../tickets/done/2026-12/2026-12-26-mark-what-later-decisions-changed.md)
- [Keep a usage error short, and drop its tip that queues a wrong job](../../tickets/done/2026-12/2026-12-26-usage-errors-long-and-misleading.md)

</details>

## Your answers

1. **Is milestone 2 signed off?** Advice: **yes**, with the red test on GitHub's Mac cleared up before other work. It also accepts the 32 decisions above. If you would rather see it green first, answer "wait".
2. **Should qrun refuse callers inside a sandbox?** Advice: **no**, leave it. An agent in Codex with network access can get out of its sandbox through qrun, as it can through Docker, and the README says so. Closing that works on the Mac only, and puts new code where a mistake can lose jobs. ([The question in full](../../tickets/needs-input/2026-12-24-refuse-sandboxed-callers-or-not.md))
3. **Should the text that agents get about qrun be corrected first in milestone 3?** Advice: **yes**. Agents use the installed qrun already, and the text is wrong in places: it promises a wake-up that Codex does not give. ([ticket](../../tickets/open/2026-12-24-instructions-true-in-each-harness.md))
4. **Do you take the advice on the 15 ideas?** Advice: **yes**.

"Yes, no, yes, yes" is a full answer.
