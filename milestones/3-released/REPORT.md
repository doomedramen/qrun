# Milestone 3, Released: review pack

The same pack as a page, easier on a phone: `index.html`.

**qrun 0.2.0 is built and rehearsed, but not released.** Nobody can install it yet. The last step is to publish it, and only you can do that. Everything before it is done and green.

**My advice:** publish, answer "done", and sign off once the loop has installed qrun from the public addresses.

## Waiting on your answer

**Three things only you can do**

1. **Have an account on crates.io** with a confirmed e-mail address: log in at <https://crates.io> with GitHub, then <https://crates.io/settings/profile>. Answer "ready". ([ticket](../../tickets/needs-input/2026-12-26-crates-io-account.md))
2. **Publish qrun 0.2.0.** About an hour, most of it waiting; push the tag before 16:00 UTC. [The ticket](../../tickets/needs-input/2026-12-26-publish-the-first-release.md) has every command to copy, and [releasing](../../docs/releasing.md) says what to do if one fails. Stop at the first that fails.
   - The tag `v0.2.0`, on commit `d373441` (not the newest). GitHub builds a draft in about 15 minutes.
   - The crate: `cargo publish --locked` from a fresh clone. This can never be undone.
   - The draft: `gh release edit v0.2.0 --draft=false --latest`, right after that.
3. **Four settings of the repository on GitHub.** Those marked as ideas have no ticket.
   - Idea: switch on secret scanning with push protection.
   - Idea: switch on "immutable releases", before you publish the draft. Nobody can then exchange a released file, you included. The rehearsal ran without it.
   - Switch on private vulnerability reporting (question 6 below).
   - Idea: a new description in place of "Terse job queue for AI agents on top of pueue": **"One queue for the heavy commands of all your AI coding agents, so that benchmarks and test suites never run at the same time."**

**Seven questions. "Yes to all" takes every recommendation.**

1. **Leave it as it is that an agent in a sandbox can give qrun a job?** Yes. Refusing helps on the Mac only, and puts new code where jobs can be lost. ([ticket](../../tickets/needs-input/2026-12-24-refuse-sandboxed-callers-or-not.md), option 1)
2. **Build a flag with which a job asks macOS for a permission in its own name?** Yes, after the release. Your yes to screen recording then holds for one program, not for every job. ([ticket](../../tickets/needs-input/2026-12-26-a-flag-for-the-jobs-own-permission.md), option 1)
3. **Promise in public what stays the same in later versions?** Yes, a short section: commands, exit codes, JSON fields, config. A change to one means 0.3, not 0.2.1. ([ticket](../../tickets/needs-input/2026-12-29-what-stays-the-same-after-0-2-0.md), option 1)
4. **Keep the checks as they are while GitHub has too few Macs?** Yes: a push or a release then sometimes waits for a Mac. ([ticket](../../tickets/needs-input/2026-12-30-what-if-github-has-no-mac.md), 1a, 2a, 3a)
5. **Write down how the loop queues and lands its work?** Yes to all five points. **Look at the first:** our test suites then run beside your other projects' heavy jobs. Say no to it if one of those measures times. ([ticket](../../tickets/needs-input/2026-12-30-write-down-how-the-loop-queues-and-lands.md))
6. **Let people report a security hole in private, through GitHub?** Yes. You switch it on, an agent writes the `SECURITY.md`. ([ticket](../../tickets/needs-input/2026-12-29-a-private-way-to-report-a-security-hole.md), option 1)
7. **Idea: refuse a job that is only `cd`, `export`, `set` or the like, and show the right form?** Yes, in the next version. `qrun run -- cd web && ./bench.sh` queues only the `cd`, says `ok`, and the benchmark runs outside the queue.

## What you notice

**Getting it**

- One command installs it, on macOS and Linux, without Rust. `cargo install --locked qrun` is the other way.
- `qrun instructions` prints the text for `AGENTS.md`. The docs cover Claude Code, Codex, Antigravity, Grok Build (once Cursor), Gemini CLI, OpenCode and Copilot CLI, mostly from the harnesses' own docs, not from trials in each.
- The README is written anew, for a newcomer.

**Seeing the queue**

- [`qrun status --watch`](media/watch.txt) shows it live. `status` names the project and the worktree, and marks a job that `(nobody waits)` for.

**Fewer wrong conclusions**

| Case | Before | Now |
|---|---|---|
| A script on standard input ([before](media/script.before.txt), [now](media/script.after.txt)) | `ok (exit 0)`, though it never ran | refused, exit 125 |
| A harness stops a wait ([before](media/stopped.before.txt), [now](media/stopped.after.txt)) | nothing said; `status` could not tell two worktrees apart | says that the job goes on, and how to get its result or end it |
| `NAME='two words' CMD` ([before](media/variable.before.txt), [now](media/variable.after.txt)) | `command not found` | works |
| The queue cannot be reached ([before](media/unreachable.before.txt), [now](media/unreachable.after.txt)) | exit 2, which a job can end with too | exit 125, like every error of qrun |

**Harder to break:** full disks, moved folders, containers that share a queue, other users on the machine, cancelled jobs that went on. [STATUS.md](../../STATUS.md) has a line for each piece.

## Shown on clean machines

| | Install and first job | One run alone | Two at once | Two through qrun |
|---|---|---|---|---|
| macOS | [transcript](media/install-macos.txt) | 3.2 s | 6.8 s and 7.0 s | [3.0 s and 3.3 s](media/overlap-macos.txt) |
| Linux container | [transcript](media/install-linux.txt) | 2.8 s | 5.6 s and 5.6 s | [2.8 s and 2.7 s](media/overlap-linux.txt) |

The files to be released, installed from a folder because they are not public yet. GitHub's Mac has a Rust, which was taken off the `PATH`.

**Of what the roadmap asks, two points stay open until you publish:** `cargo install qrun` from crates.io, and the binaries from one command. Both are rehearsed. The rest is done.

## Try it

In a queue of its own, with the `qrun` you have:

1. `export QRUN_HOME=/tmp/qrun-try`
2. `qrun run -- echo hello`
3. `qrun submit -- sleep 30`, then `qrun status --watch`. Ctrl-C ends the view, not the job.

I ran these, with another folder.

## Known gaps

- What runs under `sudo`, and a Docker container, goes on after a cancel. The docs say how to end it.
- A script larger than the pipe, sent with `cat big | qrun run -- bash -s`, can still end `ok` without having run ([ticket](../../tickets/open/2026-12-31-refuse-a-shell-that-waits-for-its-script.md)).
- On a Mac, a job with a stopped process in it can be killed by the system ([ticket](../../tickets/open/2026-12-29-a-queued-suite-was-killed-and-nobody-knows-by-whom.md)). Rare.
- Smaller ones wait for milestone 4 ([list](#tickets)).

## Decisions made by agents

30 wait for your review. The sign-off accepts them; name one to change it. These five come first, because they fix what strangers get, or because qrun now refuses something that used to go through.

1. **The first release is 0.2.0, with an install script and no Homebrew, and you take every public step.** It decides how each later release goes too. ([record](../../docs/decisions/2026-12-26-how-the-first-release-is-made.md))
2. **A script on standard input is refused.** Scripts that relied on the old `ok` now get 125. ([record](../../docs/decisions/2026-12-29-a-script-on-standard-input-is-refused.md))
3. **If the log cannot be saved, `run` still ends with the job's own exit code**, and a line says where the output is. A script that looks only at the code does not learn that the log is missing. ([record](../../docs/decisions/2026-12-29-a-log-that-cannot-be-saved-hides-no-result.md))
4. **qrun uses no folder of another user, not even as root, and nothing switches that off.** It closes a way to run commands as somebody else, and stops setups that shared a folder. ([record](../../docs/decisions/2026-12-29-no-folder-of-another-user.md); the exit code it names is 125 by now)
5. **Containers share a queue only for a folder that both have.** Otherwise the job is refused, where it could run in the wrong folder. ([record](../../docs/decisions/2026-12-30-containers-share-a-queue-only-with-the-same-folder.md))

<details><summary>The other 25, one line each</summary>

- A dependency needs one of six permissive licences; `option-ext` may have the MPL-2.0. The CI checks it. ([record](../../docs/decisions/2026-12-26-licences-that-a-dependency-may-have.md))
- `qrun instructions` prints the block for agents and nothing else, and writes into no file of a project. ([record](../../docs/decisions/2026-12-26-qrun-instructions-prints-the-block.md))
- On Linux, a running daemon tells the home folder of a user whom the user database no longer knows. ([record](../../docs/decisions/2026-12-27-a-daemon-remembers-the-users-home.md))
- The installer carries its version and checksums, tries the new `qrun` before it replaces the old one, and leaves a link alone. ([record](../../docs/decisions/2026-12-27-details-of-the-install-script.md))
- `status --watch` changes no setting of the terminal and uses no second screen. One case was added later. ([record](../../docs/decisions/2026-12-27-how-a-watch-draws-and-what-it-says.md))
- `PROJECT` is the folder name of the repository, looked up when the job is queued; `DIR` is the place in it. ([record](../../docs/decisions/2026-12-27-how-status-names-the-project.md))
- `(nobody waits)` stands in the table only, not in `--json`, and not if qrun is unsure. The width of the folder was decided anew later. ([record](../../docs/decisions/2026-12-27-the-mark-of-a-job-that-was-left.md))
- The Linux binary asks `getent` for a home folder that is not in `/etc/passwd`, and stops if it gets no answer. ([record](../../docs/decisions/2026-12-27-the-static-build-asks-getent.md))
- When exactly a stopped wait says that its job goes on. ([record](../../docs/decisions/2026-12-27-when-a-stopped-wait-says-that-its-job-goes-on.md))
- The README is short; using, agents and installing have a page each. ([record](../../docs/decisions/2026-12-28-the-readme-has-three-pages-behind-it.md))
- How qrun tells after a crash, on Linux, which processes are of this start of the machine. Partly changed later. ([record](../../docs/decisions/2026-12-29-a-boot-is-also-known-by-its-pid-namespace.md))
- On macOS a process counts as stopped only once no system call is under way in it. ([record](../../docs/decisions/2026-12-29-a-process-on-macos-is-stopped-once-no-call-is-under-way.md))
- In a Linux system service, qrun uses your systemd manager only if you have lingering on. ([record](../../docs/decisions/2026-12-29-a-user-manager-nobody-named-counts-only-with-linger.md))
- `NAME=value` is a variable only when a command follows it. ([record](../../docs/decisions/2026-12-29-a-variable-counts-only-before-a-command.md))
- `status --watch` names a daemon that runs and cannot be reached. ([record](../../docs/decisions/2026-12-29-a-watch-names-a-daemon-it-cannot-reach.md))
- A line stays when only terminal codes come after its carriage return, unless they erase it. ([record](../../docs/decisions/2026-12-29-codes-alone-overwrite-nothing.md))
- Commands lock two things, so that a deleted lock file lets no second one in. ([record](../../docs/decisions/2026-12-29-commands-lock-the-daemons-directory-too.md))
- Pruning deletes only files with a name that qrun gives. The exception for `jobs/` is gone since. ([record](../../docs/decisions/2026-12-29-only-files-with-a-name-of-qrun-are-deleted.md))
- On macOS the list of processes is made in a way that no slow program can hold up. ([record](../../docs/decisions/2026-12-29-the-list-of-processes-on-macos-waits-for-none-of-them.md))
- On macOS, a daemon started outside the login session ends 10 to 20 seconds after its last job, not after 10 minutes. ([record](../../docs/decisions/2026-12-30-a-daemon-outside-the-login-session-ends-sooner.md))
- A daemon whose folder is moved stays with that folder, and no second one starts beside it. ([record](../../docs/decisions/2026-12-30-a-daemon-stays-in-its-own-folder.md))
- A script through a pipe that is still being written is not refused, only noted. So a script larger than the pipe can still end `ok` without having run. ([record](../../docs/decisions/2026-12-30-a-full-pipe-is-no-reason-to-refuse.md))
- A GitHub job that got no machine is started again by itself, up to eight tries. ([record](../../docs/decisions/2026-12-30-a-job-without-a-machine-is-started-again.md))
- A new daemon touches only folders in `jobs/` that a daemon made. ([record](../../docs/decisions/2026-12-30-only-folders-with-a-name-of-a-daemon-are-taken-over.md))
- The note on a job that already runs says that it may miss edits since it began. ([record](../../docs/decisions/2026-12-30-the-note-says-what-a-job-may-miss.md))

</details>

## More ideas

Ten more wait under `PROPOSED` in [knowledge](../../docs/knowledge.md#ideas). None is needed for the release. I would do these three first:

- **A `run` inside a job of the same group just runs its command.** Then a project can put qrun into its own `Makefile`. Today that call is refused.
- **A hook that gives every session the block**, in place of a copy in each `AGENTS.md`. Only docs, but to be tried in Claude Code and Codex first.
- **The result line says that the job had begun before the call.** An agent that edits and runs again can otherwise take the old result for the new one.

One lapses when you publish: a daemon that tells older commands what it can serve is of use only if it is in 0.2.0. I would let it go. Without it such a command gets exit 125 for a while, and no job is lost.

## Checks

All on `3ec50ac`, the last commit that changed more than tickets and `STATUS.md`. None failed. The two without a result need you to publish. The commit to be released, `d373441`, has the same program and has green runs of its own: [Release](https://github.com/doomedramen/qrun/actions/runs/52885812317), [CI](https://github.com/doomedramen/qrun/actions/runs/52885812190), [Try a release](https://github.com/doomedramen/qrun/actions/runs/52887907222).

| Check | Newest result, 31 December 2026 |
|---|---|
| `cargo test` on macOS | 540 passed, 0 failed, 2 min 15 s |
| `cargo test` on Linux | 548 passed, 0 failed, 2 min 14 s |
| Build, tests, clippy and format on GitHub: macOS, Linux with and without systemd | passed, [CI](https://github.com/doomedramen/qrun/actions/runs/52896051173) |
| Oldest supported Rust, the published crate, licences of the dependencies | passed, the same run |
| Known security holes in the dependencies | none found, [Release](https://github.com/doomedramen/qrun/actions/runs/52896051237) |
| Four binaries, and the installer on four systems | passed, the same run |
| Install, first job and overlap demo on fresh machines, with `install.sh` and with `cargo install` | passed, [Try a release](https://github.com/doomedramen/qrun/actions/runs/52899320449) |
| The trial after a merge: `scripts/q run -g check -- sh -c 'exit 3'` | exit 3, 0.8 s, run for this pack |
| The installed `qrun` is that of `main` | the same file, compared for this pack |
| The draft release on a tag, and an install from the public addresses | only possible when you publish |

## Docs changed

New: [using](../../docs/using.md), [agents](../../docs/agents.md), [installing](../../docs/installing.md), [releasing](../../docs/releasing.md), [checks](../../docs/checks.md) and the feature doc on [instructions](../../docs/features/instructions.md). Rewritten: the [README](../../README.md). Changed: the seven other [feature docs](../../docs/README.md), [architecture](../../docs/architecture.md), [knowledge](../../docs/knowledge.md), [decisions](../../docs/decisions/README.md) and [research](../../docs/research/README.md).

## Tickets

No ticket waits in `tickets/review/`.

<details><summary>Done in this milestone: 71</summary>

- [Put only what the build needs into the published crate, as version 0.2.0](../../tickets/done/2026-12/2026-12-24-crate-holds-only-the-crate.md)
- [Show Gemini CLI a sign of life while waiting, and the "do not poll" line](../../tickets/done/2026-12/2026-12-24-gemini-cli-wait-and-status.md)
- [Make the agent instructions true in every harness they name, and in its sandbox](../../tickets/done/2026-12/2026-12-24-instructions-true-in-each-harness.md)
- [Build and test the four release binaries on GitHub, into a draft release](../../tickets/done/2026-12/2026-12-24-release-binaries.md)
- [Say in the docs that jobs of different groups run at the same time](../../tickets/done/2026-12/2026-12-24-say-that-groups-overlap.md)
- [Ship the licence notices of the crates compiled into qrun](../../tickets/done/2026-12/2026-12-24-ship-dependency-licences.md)
- [Find the home folder of users from a directory service in the static Linux build](../../tickets/done/2026-12/2026-12-25-static-build-does-not-know-every-user.md)
- [Install a released binary with one command, safely while the daemon runs](../../tickets/done/2026-12/2026-12-26-install-script.md)
- [Decide whether the name stays qrun, now that a known tool has a command of that name](../../tickets/done/2026-12/2026-12-26-keep-the-name-qrun.md)
- [Do not name a process of another container in the advice of a job without a record](../../tickets/done/2026-12/2026-12-26-kill-advice-of-a-job-without-a-record.md)
- [Give up on a frozen daemon also when its connection queue is full on Linux](../../tickets/done/2026-12/2026-12-26-linux-full-queue-of-a-frozen-daemon.md)
- [Let `log` say when the job has not ended](../../tickets/done/2026-12/2026-12-26-log-says-that-a-job-has-not-ended.md)
- [Add `qrun instructions`, which prints the block for agents](../../tickets/done/2026-12/2026-12-26-print-the-instructions-block.md)
- [Write the README for someone who has never seen the project](../../tickets/done/2026-12/2026-12-26-readme-for-a-newcomer.md)
- [Rehearse the release from end to end, and write down the steps for the human](../../tickets/done/2026-12/2026-12-26-rehearse-the-release.md)
- [Let `status` tell whose a job is, and that its wait was stopped](../../tickets/done/2026-12/2026-12-26-status-tells-whose-job-was-left.md)
- [Add `qrun status --watch`, a live table for a person at a terminal](../../tickets/done/2026-12/2026-12-26-status-watch-for-people.md)
- [Let a stopped `run` or `wait` say that its job goes on](../../tickets/done/2026-12/2026-12-26-stopped-wait-says-the-job-goes-on.md)
- [Study whether a job on macOS can be responsible for itself, so that a permission goes to its own program](../../tickets/done/2026-12/2026-12-26-study-permission-for-the-jobs-own-program.md)
- [Do not take a user for unknown while the directory server is down](../../tickets/done/2026-12/2026-12-27-a-dead-directory-server-looks-like-an-unknown-user.md)
- [On Linux, let a wait that goes on through an upgrade start the daemon again](../../tickets/done/2026-12/2026-12-27-a-wait-that-outlives-an-upgrade-on-linux.md)
- [Tell agents in Codex how to wait in one turn, and name the harnesses of today](../../tickets/done/2026-12/2026-12-27-block-for-the-harnesses-of-today.md)
- [Tell every agent in the block that its build disturbs a benchmark, and to compare versions in turns](../../tickets/done/2026-12/2026-12-27-block-says-a-build-disturbs-a-benchmark.md)
- [Let the test of a job ended while it is cancelled bear that the job is gone before CONT](../../tickets/done/2026-12/2026-12-27-hangup-test-signals-a-job-that-is-gone.md)
- [Keep two commands apart also when the lock file is deleted while one of them uses it](../../tickets/done/2026-12/2026-12-27-lock-file-deleted-while-in-use.md)
- [Say that a container goes on after a cancel, and how to end it](../../tickets/done/2026-12/2026-12-27-say-that-a-container-outlives-a-cancel.md)
- [Show in `status` which project a job belongs to](../../tickets/done/2026-12/2026-12-27-status-names-the-project.md)
- [Let the table of `status` show no code for the terminal that stands in a command](../../tickets/done/2026-12/2026-12-27-status-prints-codes-of-a-command-raw.md)
- [Do not let status --watch call the queue empty while a daemon it cannot reach runs a job](../../tickets/done/2026-12/2026-12-27-watch-calls-a-lost-daemon-an-empty-queue.md)
- [Find out why a_job_does_not_go_on_while_it_is_ended can say "not started](../../tickets/done/2026-12/2026-12-28-a-test-gives-up-before-its-job-has-started.md)
- [Send an agent that looks for jobs to cancel to a status that shows their ids](../../tickets/done/2026-12/2026-12-28-block-looks-for-jobs-in-a-status-without-ids.md)
- [Cut long worktree names in `status` so that they stay apart](../../tickets/done/2026-12/2026-12-28-cut-worktree-names-look-alike.md)
- [Print the text of a line when only a code for the terminal comes after its carriage return](../../tickets/done/2026-12/2026-12-29-a-colour-code-after-a-carriage-return-hides-the-line.md)
- [On a full disk, give a finished job's result and say what is wrong](../../tickets/done/2026-12/2026-12-29-a-full-disk-hides-the-result-of-a-job.md)
- [Name what a job runs as another user also where /proc hides it](../../tickets/done/2026-12/2026-12-29-a-hidden-program-of-another-user-is-not-named.md)
- [Say that the job goes on when run or wait gives up on the daemon](../../tickets/done/2026-12/2026-12-29-a-run-that-gives-up-does-not-say-that-its-job-goes-on.md)
- [Refuse a script on standard input that is larger than the pipe](../../tickets/done/2026-12/2026-12-29-a-script-larger-than-the-pipe-still-ends-ok.md)
- [Do not report ok for a script that was given on standard input and never ran](../../tickets/done/2026-12/2026-12-29-a-script-on-standard-input-never-runs.md)
- [Keep the daemon answering on macOS while some other program is slow to start](../../tickets/done/2026-12/2026-12-29-a-slow-start-of-any-program-silences-the-daemon.md)
- [Give the test of codes in names a job that lasts](../../tickets/done/2026-12/2026-12-29-a-test-counts-on-a-sleep-that-ends-at-once.md)
- [Make a new shared_secret when the old one is empty, and say what to do when it is missing](../../tickets/done/2026-12/2026-12-29-an-empty-secret-closes-the-queue-for-good.md)
- [Keep the jobs of two containers that share one QRUN_HOME apart](../../tickets/done/2026-12/2026-12-29-containers-that-share-a-queue-overlap.md)
- [On Linux, start the daemon in the user's systemd also when XDG_RUNTIME_DIR is not set](../../tickets/done/2026-12/2026-12-29-daemon-of-a-system-service-dies-with-it.md)
- [Keep a daemon whose folder was moved from writing into another queue](../../tickets/done/2026-12/2026-12-29-daemon-writes-into-a-folder-that-took-its-place.md)
- [Let five rare errors name what is wrong and what to do](../../tickets/done/2026-12/2026-12-29-error-lines-that-do-not-name-the-cure.md)
- [Name status --json in the errors that say where a job may still show up](../../tickets/done/2026-12/2026-12-29-errors-send-an-agent-to-a-status-without-ids.md)
- [End with 125, not 2, when the queue cannot be reached](../../tickets/done/2026-12/2026-12-29-exit-code-2-or-125-without-a-daemon.md)
- [Leave folders in the daemon's `jobs/` alone that no daemon made](../../tickets/done/2026-12/2026-12-29-foreign-folders-in-the-daemons-jobs-are-deleted.md)
- [Make four unit tests about ending jobs hold on a busy Mac](../../tickets/done/2026-12/2026-12-29-four-unit-tests-fail-on-a-busy-mac.md)
- [Say in --help what ID, CMD and --json are](../../tickets/done/2026-12/2026-12-29-help-leaves-arguments-without-a-word.md)
- [End a cancelled job as a whole also where /proc hides other users' processes](../../tickets/done/2026-12/2026-12-29-hidden-proc-lets-a-cancelled-job-go-on.md)
- [Have the test for the memory of qrun measure qrun, also on a busy machine](../../tickets/done/2026-12/2026-12-29-memory-test-measures-the-test-program.md)
- [Use no folder of another user, and let no other user hold the lock](../../tickets/done/2026-12/2026-12-29-other-users-can-get-into-the-queue.md)
- [Delete only qrun's own files when old logs are pruned](../../tickets/done/2026-12/2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md)
- [Keep other users of the machine from reading saved logs and results](../../tickets/done/2026-12/2026-12-29-saved-logs-can-be-read-by-other-users.md)
- [Say which file in task_logs to delete when the disk is full](../../tickets/done/2026-12/2026-12-29-the-full-disk-line-names-files-by-another-number.md)
- [Name the right .zprofile in the installer if ZDOTDIR is set](../../tickets/done/2026-12/2026-12-29-the-installer-does-not-know-zdotdir.md)
- [Give advice in the installer that makes qrun found in a new terminal](../../tickets/done/2026-12/2026-12-29-the-installers-advice-does-not-make-the-command-found.md)
- [Find out why two tests failed in one run on a Mac](../../tickets/done/2026-12/2026-12-29-two-mac-tests-fail-under-load.md)
- [Find out why two processes of a cancelled job were still there, once on macOS](../../tickets/done/2026-12/2026-12-29-two-processes-of-a-cancelled-job-were-left-on-macos.md)
- [Let a variable in front of the command have a value with a space](../../tickets/done/2026-12/2026-12-29-variable-with-a-space-is-not-set.md)
- [Say in the docs for users what a stranger trips over](../../tickets/done/2026-12/2026-12-29-what-the-docs-for-users-leave-out.md)
- [Put right what the README and docs/agents.md say about grok, unattended runs and other harnesses](../../tickets/done/2026-12/2026-12-29-what-the-docs-say-about-harnesses.md)
- [On macOS a daemon that was started while nobody was logged in stays outside the login session, so jobs cannot use the keychain](../../tickets/done/2026-12/2026-12-30-a-daemon-stays-outside-the-login-session.md)
- [Say that a Linux desktop short of memory can end the daemon and every running job](../../tickets/done/2026-12/2026-12-30-a-desktop-short-of-memory-ends-every-running-job.md)
- [Tell users that the environment of a job, tokens included, is written to disk](../../tickets/done/2026-12/2026-12-30-a-jobs-environment-is-written-to-disk.md)
- [Make a red CI on main mean a fault](../../tickets/done/2026-12/2026-12-30-a-red-ci-on-main-means-a-fault.md)
- [No script or test of the project can end the user's login session](../../tickets/done/2026-12/2026-12-30-no-script-can-log-the-user-out.md)
- [Say what a running or waiting job sees of later edits](../../tickets/done/2026-12/2026-12-30-the-attached-note-is-not-true.md)
- [Mend the README's example of a comparison, and say in the docs for users what `ran` cannot measure](../../tickets/done/2026-12/2026-12-30-the-readmes-comparison-hides-a-failure.md)
- [Say that what stands behind && is not queued, and that Python holds its output back](../../tickets/done/2026-12/2026-12-30-what-stands-behind-the-command-is-not-queued.md)

</details>

<details><summary>Moved to milestone 4, After the release: 26, all of low priority</summary>

- [On Linux, start the daemon again through the link that led to qrun](../../tickets/open/2026-12-28-follow-the-link-that-led-to-the-program.md)
- [On macOS, say so when the qrun that would start the daemon again is gone or is another program](../../tickets/open/2026-12-28-macos-does-not-say-that-the-program-is-gone.md)
- [A command that waits long for the lock says who holds it, and launchctl has a limit](../../tickets/open/2026-12-29-a-command-waits-for-the-lock-without-a-word.md)
- [Start the daemon once more when the new one dies before it has answered](../../tickets/open/2026-12-29-a-daemon-killed-while-it-starts-is-not-started-again.md)
- [A first start on a full disk does not say why](../../tickets/open/2026-12-29-a-first-start-on-a-full-disk-does-not-say-why.md)
- [Start the next daemon although a job's program was held in its start when the last one died](../../tickets/open/2026-12-29-a-job-held-in-its-start-blocks-the-next-daemon.md)
- [On macOS a job with something stopped in it can be hung up by the system](../../tickets/open/2026-12-29-a-queued-suite-was-killed-and-nobody-knows-by-whom.md)
- [Print the whole report also to a stdout that does not block](../../tickets/open/2026-12-29-a-stdout-that-does-not-block-loses-the-report.md)
- [Do not show an early snapshot as the whole log of a job](../../tickets/open/2026-12-29-an-early-snapshot-is-shown-as-the-whole-log.md)
- [Put right two lines about a full disk, on an unsaved result and on which file in task_logs to delete](../../tickets/open/2026-12-29-an-unsaved-result-is-called-an-unsaved-log.md)
- [Print no output of an older job for a job that is still queued](../../tickets/open/2026-12-29-log-of-a-queued-job-shows-an-older-jobs-output.md)
- [Keep the daemon answering while pueue kills a group whose program is held in its start](../../tickets/open/2026-12-29-pueues-kill-of-a-group-has-no-time-limit.md)
- [List the job's own process group again before the last look](../../tickets/open/2026-12-29-the-last-look-leaves-out-the-jobs-own-group.md)
- [In a service that hides /run/user, the line about the daemon names a cure that does nothing there](../../tickets/open/2026-12-29-the-line-about-a-service-names-a-cure-that-does-nothing-there.md)
- [Two tests give up too early on a busy Linux machine](../../tickets/open/2026-12-29-two-linux-tests-fail-on-a-busy-machine.md)
- [Name a process group that never came to rest when the time to end a job is up](../../tickets/open/2026-12-29-what-the-last-look-at-a-job-could-not-reach-is-not-named.md)
- [Give a true reason when a queued job is given up although its folder may be the same](../../tickets/open/2026-12-30-a-queued-job-is-given-up-with-an-untrue-reason.md)
- [Let run print the saved result when the daemon goes away after the end of the job](../../tickets/open/2026-12-30-a-run-hides-a-result-that-is-saved.md)
- [Start a worktree with a copy of the build of main](../../tickets/open/2026-12-30-a-worktree-starts-with-the-build-of-main.md)
- [Tell containers with a boot id of their own from one machine that was started again](../../tickets/open/2026-12-30-containers-with-a-boot-id-of-their-own-look-like-one-machine.md)
- [Fit --help into a terminal of 80 columns](../../tickets/open/2026-12-30-help-is-wider-than-80-columns.md)
- [Put the checks into one script that the loop and the CI call](../../tickets/open/2026-12-30-one-script-for-the-checks.md)
- [Shorten the integration tests that take longest](../../tickets/open/2026-12-30-shorten-the-longest-integration-tests.md)
- [End what a finished job has left also when the 3 seconds went by without the daemon](../../tickets/open/2026-12-30-what-a-job-leaves-gets-one-signal-when-the-time-is-up.md)
- [Find out whether cargo install warns about rust-objcopy on every Mac](../../tickets/open/2026-12-31-a-warning-when-cargo-install-strips-on-macos.md)
- [Refuse a shell without a script when input waits, also while the writer lives](../../tickets/open/2026-12-31-refuse-a-shell-that-waits-for-its-script.md)

You asked for these two, and they are drafts until milestone 4 is planned, together with a low priority for long jobs:

- [Add qrun bump, which moves a waiting job to the front of its group](../../tickets/draft/2026-12-29-bump-a-waiting-job.md)
- [Add qrun pause and qrun resume, so that nothing new starts until the user says so](../../tickets/draft/2026-12-29-pause-and-resume-the-queue.md)

</details>
