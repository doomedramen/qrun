---
title: On macOS a daemon that was started while nobody was logged in stays outside the login session, so jobs cannot use the keychain
status: done
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-30
raised-by: human
owner: loop-implementer
branch: 2026-12-30-a-daemon-stays-outside-the-login-session
rejections: 1
---

## Problem

Reported as [issue 1](https://github.com/doomedramen/qrun/issues/1): a queued `git push` with `credential.helper = osxkeychain` failed with `failed to get: -25308` (`errSecInteractionNotAllowed`), and the same command worked in a terminal.

The cause, seen on the machine of the report on 2026-12-30:

- The login session ended at 11:35 and a new one began in the same minute. The service has run since then in the domain `user/UID`; `launchctl print gui/UID/LABEL` does not find it, although somebody is logged in.
- In a job, `launchctl managername` prints `Background`; in a terminal it prints `Aqua`. `security show-keychain-info` in a job: "User interaction is not allowed".
- `src/launch.rs` takes `user/UID` when `gui/UID` does not exist. That is so for a moment at each logout and login, and always for a daemon first used over ssh. Any command in that moment (an agent that goes on, a `wait` that starts the daemon again)
  starts the daemon there, and nothing brings it back: it stays until it is stopped or the machine shuts down.

So every job of every project runs without the keychain, dialogs and other things of the login session, for days, and no line says so.

## Acceptance criteria

- [x] When somebody is logged in graphically and the daemon runs in `user/UID`, it gets into `gui/UID` without losing a job, running or queued, and without two jobs of a group overlapping: for instance the next command that finds it with nothing running starts it anew there.
      As long as that is not possible, `run` and `submit` say in one line that jobs have no access to the login session (the keychain), and what to do. A `run` that needs none of it is not refused.
- [x] A daemon that is started while the session ends or begins is either started in the right domain or corrected by the rule above.
- [x] A user who works over ssh only, with nobody logged in, sees no new line and no change.
- [x] `docs/features/daemon.md` describes it, `docs/installing.md` or `docs/using.md` says in a sentence what a job can reach of the login session, and a decision record holds the choice.
- [x] Tests that need no logout: the choice as a function of what launchctl reports, and an integration test with a daemon put into `user/UID` on purpose, if a test may do that safely.

## Notes

- Nobody may be logged out for a trial. A daemon can be put into `user/UID` with a `QRUN_HOME` of its own and its own plist.
- The real daemon of the machine is in this state now and is not to be touched.

## Log

- 2026-12-30: filed from the issue on GitHub; the domain of the running daemon and the session of a job looked up as described above.
- 2026-12-30: implementer. Reproduced with a daemon of its own in `user/UID` (qrun of `main`): `qrun run -- launchctl managername` prints `Background`, before the change on each run.
  - Chosen ([decision](../../docs/decisions/2026-12-30-a-daemon-outside-the-login-session-ends-sooner.md)): the way of an upgrade. The daemon ends itself, under the lock, 10 to 20 seconds after its last
    unfinished task; the next command starts it inside. `run` and `submit` print one line until then. No command stops a daemon, and there is no new call of `bootout`.
  - By hand, release build, usual limits: the line and `Background`; 21 seconds later the daemon had ended; the next `run` printed `Aqua` and no line. A caller in a job outside the session started
    a second daemon, and its job printed `Aqua`. The daemon of the qrun of `main`, outside: the line says 10 minutes. Not waited for: that those 10 minutes then help.
  - Stress, once: 12 rounds, a daemon put outside, looks every 20 ms, 4 callers with 4 `run` each in one group: 192 jobs, each ran once, none beside another, all exit 0, and all 12 rounds moved inside. 73 s.
  - Time, medians of 10, qrun of `main` and this one in turn: `submit` 6.7 and 6.7 ms, `run` 546.3 and 546.8 ms; outside: `submit` 6.3 and 9.2 ms, `run` 547.5 and 546.9 ms; start of the daemon 68.9 and 78.4 ms.
  - The three new tests in `tests/integration.rs` fail with the change turned off in the code (0 passed, 3 failed) and pass with it (8.1 s with 8 neighbours).
  - Not tried: a real logout or login, SSH itself (no server runs on this Mac), fast user switching, screen sharing, a Mac without a graphical login, reading from the keychain.
  - A slip in a trial: a script lacked a variable, so six daemons of the trial stayed after their folders were deleted. They were unloaded one by one through the checked script, after launchd had shown for each that its path was in the trial's folder.
  - Checks: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, ran 1m49s after 0.1 s of waiting (the integration tests: 300 passed, 0 failed). `cargo clippy --all-targets -- -D warnings`
    and `cargo fmt --check`: clean. Linux was not run: there the new code returns before it asks anything.
- 2026-12-30, review: rejected for one fault in `end_when_idle` (`src/daemon.rs`); the rest held (103 sandboxed operations over about 20 restarts, 5 moves, the older build beside the new command, each launchctl call).
  - **The fault.** `since` is reset at every look that finds a running job, so after a job that spans a look the first idle look already meets `idle_for >= pause`. The daemon ends 0 to 10 s after the job, not 10 to 20 (1.3 s after a job of 18.6 s). The decision, `daemon.md` and
    the comment are then false. Harm: with looks every 2 s, a sandboxed `run` whose path of qrun differs from the loaded definition got exit 125 for a job that ended with 3, in 6 of 21 runs. The result is kept, and the line names `qrun wait ID`.
  - **The fix, tried** (gone 11.3 s after the same job, 9 of 9 sandboxed runs gave 3): `let mut since = None;`, and in the loop
    `if !idle(&client, own) { (seen, since) = (now, None); continue; } let Some(first) = since.filter(|_| now == seen) else { (seen, since) = (now, Some(Instant::now())); continue; }; let idle_for = Instant::elapsed(&first);`
    A test with a job that spans a look: the daemon still lives just under one `pause` after the end of the job.
  - **Words**, in point 3 of the decision and in `daemon.md` ("it is started outside again"), add: "if the definition was made by the same path of qrun; otherwise the command ends with exit 125 until one outside a sandbox has run".
  - Not tried: ssh with nobody logged in, CI without `gui/UID` (by reading: no line, 10 minutes as before).
- 2026-12-31, implementer, after the review. Only the fault above, its test and the words.
  - **The fix** in `end_when_idle`: the time counts from the first look in a row that finds no unfinished task. New test: `a_daemon_outside_the_login_session_stays_a_while_after_a_long_job`,
    with looks each 2 s. It asserts only a lower bound, measured from before the end of the job, so load can only make the time longer. With the old code it failed in 6 of 6 runs (the daemon
    stayed 1.11 to 1.18 s), with the new one it passed in 6 of 6 (7.4 s each).
  - **The ordinary daemon**, a trial that is not kept: a limit of 30 s, so looks each 0.5 s, and five daemons whose job ended at five different moments between two looks. They ended 30.3 to 30.8 s
    after the job was told to end with the old code, 30.9 to 31.2 s with the new one. So with the real limit it ends up to one look (10 s) later than before, and no longer up to one look too early.
    A daemon that never gets a job also stays one look longer.
  - **Words**: point 3, a reason and a consequence of the decision, and `docs/features/daemon.md`. "10 to 20 seconds" and "at the second look" were false after a long job and are true now.
  - Not repeated: the reviewer's trial with a sandboxed `run` whose path of qrun differs (exit 125). Not run: Linux.
  - Checks, rebased onto `main` at acd9e98: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, ran 1m50s after 0.0 s of waiting (the integration tests: 301 passed, 0 failed).
    `cargo clippy --all-targets -- -D warnings` (2.9 s) and `cargo fmt --check`: clean.
- 2026-12-31: closed by the merger. On macOS a daemon outside the login session makes room for one inside without losing a job, and `run` and `submit` say so until then. Review: approved.
- 2026-12-31: merger, checks on the top of the stack of four branches (1e0c3b9). macOS: build (4 s), clippy (3 s) and fmt (under 1 s) pass; `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast` 539 passed, 0 failed, ran 2m10s after 0.1 s of waiting. Linux (`qrun-linux`): clippy (13 s), and `cargo test --no-fail-fast` 547 passed, 0 failed (116 s; job ran 2m10s with clippy, after 0.0 s of waiting).
