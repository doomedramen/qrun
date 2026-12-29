# A bug hunt before the first release: a script that never ran is `ok`, and files that are not qrun's are deleted

Date 2026-12-29. Asked for by the orchestrator; no track was run. The question: what do strangers meet in 0.2.0 that is wrong, and what of it has to be mended before it is public?

## How

Six hunters, each with a part of its own, tried a copy of the installed 0.2.0 with a `QRUN_HOME` of its own: what a caller gets back, the daemon's life, Linux, odd surroundings, and install, security, crate and docs. The sixth, on overlap, was still at work when this was written.
macOS 27.2; Ubuntu 24.04 with systemd 255; Debian stable-slim and Alpine 3 in containers. This turn compared the claims with the code and repeated five of them on macOS: the script on standard input, the pruning, the lost line, the empty secret and the moved folder. All five were as
described. The Linux findings were checked by reading only.

## What was found

In the order in which to work them. "Same functions" means: not two at once.

| Ticket (`2026-12-29-...`) | | Area | Same functions as |
|---|---|---|---|
| `a-script-on-standard-input-never-runs.md` | P1 | cli | `error-lines` (`queue`) |
| `pruning-deletes-files-that-qrun-did-not-write.md` | P1 | logs | none (`prune_logs`, `saved_files`) |
| `daemon-of-a-system-service-dies-with-it.md` | P1 | daemon | none (`user_manager_answers`); the lock ticket is near it in `launch.rs` |
| `hidden-proc-lets-a-cancelled-job-go-on.md` | P1 | daemon | none (`boot`, `family_of` in `jobs.rs`) |
| `other-users-can-get-into-the-queue.md` | P2 | daemon | `daemon-writes` (`lock`, `start`); waits for the lock file ticket in review |
| `daemon-writes-into-a-folder-that-took-its-place.md` | P2 | daemon | `other-users`, `an-empty-secret` (`run`); waits for the lock file ticket too |
| `an-empty-secret-closes-the-queue-for-good.md` | P2 | daemon | `daemon-writes` (`run`), `a-daemon-killed` (`launch_and_wait`) |
| `a-full-disk-hides-the-result-of-a-job.md` | P2 | logs | `a-run-that-gives-up` (`wait_for`), `log-of-a-queued-job` (`save_output`) |
| `a-run-that-gives-up-does-not-say-that-its-job-goes-on.md` | P2 | cli | `a-full-disk` |
| `a-colour-code-after-a-carriage-return-hides-the-line.md` | P2 | cli | none (`tail.rs`) |
| `the-installers-advice-does-not-make-the-command-found.md` | P2 | release | none (`install.sh`) |
| `what-the-docs-for-users-leave-out.md` | P2 | docs | none; `using.md` is touched by two others |
| `a-daemon-killed-while-it-starts-is-not-started-again.md` | P3 | daemon | `an-empty-secret` |
| `log-of-a-queued-job-shows-an-older-jobs-output.md` | P3 | logs | `a-full-disk` |
| `a-stdout-that-does-not-block-loses-the-report.md` | P3 | cli | none (`out.rs`) |
| `error-lines-that-do-not-name-the-cure.md` | P3 | cli | several: last |

Also: three more ways into `2026-12-29-a-command-waits-for-the-lock-without-a-word.md`, in its log, and one question for the human, `2026-12-29-a-private-way-to-report-a-security-hole.md`.

## Where this turn differs from the hunters

- **A script on standard input** was P2 and is P1: an agent takes `ok (exit 0)` for a pass, and a here-document is ordinary. The ticket chooses a refusal over a note, and says what that costs.
- **Pruning** was P2 and is P1: it destroys a user's files for good, in a setting that the docs suggest.
- **The moved folder** was P1 and is P2: the effect is the worst there is, but it takes a folder that is moved, or a link that is turned, while its daemon lives.
- **`su USER -c`** was P1 by effect and is a paragraph in the docs, P2: a session of its own counts as detached on purpose, by a decision, and from outside `su -c` looks like the documented `setsid -w`.
- **A passed job that ends with 125 on a full disk** stays P2: it is documented, and the result is kept. The ticket asks for a decision on the code.

## What held

- Exit codes, quoting, twelve callers of one job, 72 jobs from six callers, `cancel` at 40 moments of a short job, a `wait` killed while it copied 200 MB.
- 126 hard ends and stops of the daemon under load, 755 jobs: none twice, none beside another, none lost without a word. About 235 idle ends while commands arrived. 30 commands at once on a new folder.
- Containers without a writable root, without capabilities, with 30 processes at most; `docker stop` and `start` with jobs queued.
- About 45 wrong command lines, 25 config files, odd names for folders, output of 200 MB in one line, windows of 0x0, a sandbox with several rules.
- The installer when a download is cut or wrong, the crate, `cargo deny`, the workflows (by reading), and what the docs for users say, but for what the tickets name.

## What was not reached

A disk that is really full while several jobs run, a power cut, a logout, a machine that sleeps, a real SSH login, `KillUserProcesses=yes`, a restart of the machine, an older systemd, x86_64, Podman, cgroup v1, a network volume, a second account on a Mac, the real sandboxes of the
harnesses, the overlap demo, and odd folder names on macOS under the daemon's own hunt (a safety check refused that trial; the hunt on surroundings covered most of them).
