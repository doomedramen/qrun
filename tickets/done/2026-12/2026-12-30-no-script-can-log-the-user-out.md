---
title: No script or test of the project can end the user's login session
status: done
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-30
raised-by: human
owner: loop-implementer
branch: 2026-12-30-no-script-can-log-the-user-out
rejections: 0
---

## Problem

`launchctl bootout gui/UID/LABEL` unloads one service. With an empty `LABEL` it unloads the whole domain: macOS ends the login session, with every
app, every agent and the shared queue. A trial script of an agent did that on 2026-12-30 at 11:35, and probably on 2026-12-24 and 2026-12-27.

`scripts/overlap-demo.sh` and `scripts/release` had the same hole: they took the label out of a file with `sed` and used it unchecked. Both now unload only a label
`dev.qrun.daemon.HEX`, and `.loop/local.md` has the rule. Nothing yet keeps the next script from the same mistake.

## Acceptance criteria

- [x] A test runs the clean-up of `scripts/overlap-demo.sh` and of `scripts/release` with a `launchctl` of its own first on `PATH`, which only records its calls: with an empty label, no label, `dev.qrun.daemon.` and a foreign label
      nothing is called; with a full label both domains are. It fails with the old lines put back. It never reaches the real `launchctl`.
- [x] A test fails when a file in `scripts/`, `tests/`, `docs/` or `.github/` calls `launchctl bootout` without the check, or the log says why that cannot be told reliably.
- [x] `unload` in `src/launch.rs` and `unload_jobs` in `tests/integration.rs` refuse a target that does not end with a label of qrun. Today the label is computed and cannot be empty; the check holds when somebody changes that.
- [x] It is looked up which other commands in the repository could reach more than their own service or process when a variable is empty (`kill`, `rm -r`, `launchctl kickstart`), and what was found is mended or named here.

## Log

- 2026-12-30: filed on the human's word. The two scripts were mended at once on `main` by the orchestrator, without a review: tried with sh, bash and dash and a `launchctl` that only records, five labels each. The reviewer of this ticket looks at that commit too.
- 2026-12-30, implementer. The real `launchctl bootout` was never run by hand. In the tests it is out of reach three times over: a stand-in is first on `PATH` and looked at right before each script starts
  (else exit 99, nothing runs), `sandbox-exec` refuses `/bin/launchctl`, and the stand-in for `id` names a user that is not there.
  - **The scripts** (`tests/unload.rs`, new). The real files run from start to end with a stand-in for qrun that leaves the definition: no label, an empty one, a space, `dev.qrun.daemon.`, a foreign one, one with ` x` behind it,
    two on two lines, and no user id: nothing is called. A full label: both domains. Shown to fail, `cargo test --test unload` each time: with both scripts from before 431b972 the demo asked for `bootout gui/54321/`;
    with only the old lines about the label in `scripts/release`, that one did too; without the stand-in both tests stop with "this is not the stand-in". With `bash` and `dash` in the place of `sh`: 4 passed each.
    On Linux (dash; the file built alone with `rustc --test`): 4 passed in 0.25 s.
  - **Review of 431b972.** The check of the label holds in sh, bash and dash: a line break, a space, a `*` and a `/` are refused. In a UTF-8 locale bash takes `A-F` for `[a-f]`: harmless, the target still names one service.
    Two holes were left, both mended here. If `id -u` prints nothing, the target was `gui//LABEL`; what `bootout` makes of that was not tried (`print` takes it for a domain). And see `kill` below.
  - **The check over the files** (`every_call_in_the_repository_has_the_check`). It covers `scripts/`, `tests/`, `docs/`, `.github/` and the README. A call is `launchctl bootout` with a target behind it. It passes with `/dev.qrun.` written out
    in the target or with the check on the line above; a Rust test may not hold `"bootout"` at all and calls `launch::unload`. Prose that names the command is no call: no false alarm in the files of today.
    It does not see a call put together from variables, one that gets its target from `xargs` or backticks, one with two spaces, one with `/dev.qrun.` later on the line, or a check above that looks at another variable. Scripts outside the repository, such as those that agents write for a trial, are covered only by the rule in `.loop/local.md`.
  - **`unload`** refuses whatever is not `gui|user/NUMBER/dev.qrun.daemon.HEX`, with or without `.trial`. `unload_jobs` calls it now, so there is one check. `only_a_job_of_qrun_is_unloaded` asks the check alone (`is_job`) and not `unload`:
    a test that calls `unload` with an empty label would log the user out on the day the check is lost. `unload("no-domain/x")`, which names no domain, notices if `unload` stops asking.
  - **Other commands that could reach too far**, found with `rg` for `kill`, `pkill`, `killall`, `rm -r`, `rm -f`, `remove_dir_all`, `kickstart`, `systemctl` and `-delete`:

    | Where | Verdict |
    |---|---|
    | `scripts/release`, `kill "$daemon"` | mended: it was only "not empty", so a `0` in `pueue.pid` ended the whole process group, in CI the step. Now the check of the demo. The test has a `0` there and fails without this |
    | `tests/integration.rs`, `rm -rf "$0"/*`, twice | mended: with an empty argument it was `rm -rf /*`. Now `"${0:?}"`. The argument is a joined path and was never empty |
    | `scripts/overlap-demo.sh`, `kill "$daemon"` and `kill $pids` | fine: the first is checked, the others come from `$!`, and `kill` without a number is an error |
    | `rm -rf "$tmp"` and `"$dir"` in the four scripts, `rm -r DIR` in the header of the demo, `rm` in the README | fine: the folder comes from `mktemp` and the script ends if that fails; `rm -rf ""` does nothing; the README has whole paths |
    | `kill "$(cat FILE)"` in the README, in the header of the demo and in the scripts inside `tests/integration.rs` | fine: an empty file gives an error of `kill` |
    | `kill -s KILL -- -N` in messages, docs and one test | fine: qrun puts the number in, which `may_end` and `signal_group` keep above 1 when qrun itself sends the signal; the test reads it as a number first |
    | `libc::kill` in `src/` | fine: the calls for a group refuse 1 and below and the own group, `tree::signal` 1 and below and itself; the others have the id of a child of their own, or send signal 0 |
    | `kill` of a process id in the tests | fine: from `daemon_pid`, which asks `ps` and the lock first, or from `ps` |
    | `launchctl kickstart`, `print`, `bootstrap` in `src/launch.rs` | fine, by reading: `kickstart` has no `-k`, so it ends nothing, and neither do the others |
    | `systemctl start` and `stop` of `user@$(id -u).service` in `ci.yml` | fine: only on the runner; without a number the unit is no valid one |
    | `remove_dir_all` in tests and `src/` | fine: a joined path with a name of its own; what the daemon deletes has a ticket of its own (`2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md`) |
  - **Checks** on macOS, all passed: `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo build` (together 57 s with `cargo test --no-run`);
    `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, ran 2 min 0 s, waited 0.3 s. On Linux only `tests/unload.rs` was run, not the suite.
- 2026-12-30: closed by the merger. No script, test or function of the project unloads anything but a service of qrun, so an empty label can no longer end the login session. Review: approved. Checks on the top of the stack it was landed in are in the merger's entry below, or in its report.
- 2026-12-30: merger, checks on the top of the stack of three branches (c0f046b). macOS: build (10 s), clippy (60 s) and fmt (under 1 s) pass; `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast` 501 passed, 0 failed, ran 2m24s after 0.2 s of waiting. Linux (`qrun-linux`): clippy (58 s), and `cargo test --no-fail-fast` 506 passed, 0 failed (143 s; job ran 3m23s with clippy, after 0.2 s of waiting).
