---
title: Run jobs through a built-in, private daemon that starts by itself
status: done
milestone: 1. Agreed behaviour
priority: P1
area: daemon
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-built-in-daemon
rejections: 0
blocked-by: 2026-12-24-rename-to-qrun.md, 2026-12-24-prove-built-in-daemon.md
---

## Problem

`docs/features/daemon.md` describes the built-in daemon. Today `src/pueue.rs` runs the
installed `pueue` against the user's default daemon, which people have to install and
start by hand. This ticket adds the daemon and moves qrun onto it.

Two parts have tickets of their own and are not done here. The client goes on running
the installed `pueue` program, pointed at the private daemon with `-c`, until
`2026-12-24-typed-pueue-client.md`. The daemon is started as a plain detached process on
every platform until `2026-12-24-daemon-reduced-priority.md`.

## Acceptance criteria

- [x] `qrun daemon`, hidden from `--help`, runs pueue's daemon in the foreground inside
      the qrun process until SIGTERM. The crate `pueue` is pinned with `=`.
- [x] The daemon's files lie where `docs/architecture.md` ("Where data lives") says, in
      a directory of mode 0700. With `QRUN_HOME` set, nothing but the config file is
      read or written outside it.
- [x] `run`, `submit`, `wait`, `status`, `log` and `cancel` start the daemon if it is
      not running, wait until it answers (at most 10 seconds), and print nothing about
      it.
- [x] A command that started the daemon returns as soon as its own work is done, also
      when its output is a pipe: the daemon holds none of the caller's files open.
- [x] Ten `qrun run` of different commands, started at the same moment with no daemon
      running: one daemon, ten successes, no two jobs overlap.
- [x] With one job running and one queued, the daemon is stopped with SIGTERM. The next
      command starts it again, the queued job runs, and no group is left paused.
- [x] qrun sets mode 0700 when it creates the daemon's directory and does not change an
      existing one.
- [x] The daemon cannot be started because its directory cannot be created: one line with
      the reason and the path of `daemon.log`, exit 2. A socket path that is too long:
      one line, exit 125.
- [x] `tests/integration.rs`: every test has its own `QRUN_HOME` and daemon, stopped at
      the end also when the test fails. No test is skipped, and none uses the machine's
      pueue daemon. After `cargo test` no daemon of a test is
      left (checked by the process ids in the tests' own directories; a `qrun daemon`
      that serves the loop may be running on the same machine).
- [x] Each behaviour above has a test.
- [x] `README.md` no longer tells people or agents to start a pueue service, and neither
      does any message of qrun.

## Notes

- Read `docs/research/2026-12-24-built-in-daemon-proof.md` first. Where it differs from
  this ticket on a fact, the finding is right.
- Start the daemon while holding the lock file, so that only one starts, and hold it until
  the daemon answers: with two started at once, `pueue.pid` can name the dead one.
- A daemon that is killed (SIGKILL) while a job runs has a ticket of its own,
  `2026-12-24-daemon-crash-overlap.md`. It is not built here, but the way the daemon is
  started and its groups are resumed should leave room for it.
- pueue pauses a group after a restart if it held unfinished jobs (seen on a private
  daemon, 2026-12-24).
- The path of a Unix socket is limited to 103 bytes on macOS, and temporary directories
  there are about 50 long: keep the names of test directories short.

## Log

- 2026-12-24: filed.
- 2026-12-24: built. `src/daemon.rs` holds the hidden command `qrun daemon` and the start on
  demand; `src/pueue.rs` calls the installed `pueue` with `-c` on the private config.
  Evidence, all on macOS; Linux was not run:
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: exit 0.
  - `agentq run -g heavy -- cargo test`: exit 0, 20 unit and 27 integration tests, none
    ignored. Afterwards `pgrep -f "$PWD/target/debug/qrun daemon"` found nothing.
  - `cargo run -- status` with a private `QRUN_HOME`: `qrun: queue empty`; its daemon was
    stopped after that.
  - The tests notice the faults they are for. With one line taken out at a time, the test
    named failed: closing the caller's files (`the_daemon_keeps_no_file_of_the_caller_open`),
    resuming groups (`the_queue_goes_on_after_the_daemon_was_stopped`), `alias_file`
    (`qrun_home_holds_everything`), removing `pueue.pid`
    (`a_leftover_pid_file_does_not_stop_the_daemon`), mode 0700, the start lock
    (`ten_runs_at_once_...`), the daemon's own lock (`a_second_daemon_gives_up`), the repeat
    of a step (`commands_do_not_fail_while_the_daemon_stops`). Not noticed: taking out
    `env_clear` for the daemon, because pueue itself gives a job only its caller's
    environment.
  - A throwaway script: 60 rounds of SIGTERM or SIGKILL to the daemon and 8 `submit` at the
    same moment. No command failed and there were never two daemons. In one round there was
    none at the end: the stopping daemon had still answered all nine commands. Jobs
    queued in such a moment are kept and start with the next command.
  - That script first showed 28 of 480 commands failing while the daemon was stopping. So a
    step is now repeated when the daemon goes away under it. This also makes a blocked `run`
    go on after a restart (`a_blocked_run_survives_a_stopped_daemon`), which is a criterion
    of `2026-12-24-typed-pueue-client.md`: that ticket has to keep it.
  - When a test fails, the commands it started end before its daemon is stopped. Checked by
    making `commands_do_not_fail_while_the_daemon_stops` fail 8 times: no daemon was left.
  - Decision for review: `docs/decisions/2026-12-24-daemon-lifetime-lock.md`.
- 2026-12-24: closed. Review verdict: approve with changes; its findings are now criteria
  of `daemon-reduced-priority`, `typed-pueue-client` and `daemon-crash-overlap`. Merged
  after a rebase on `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check` and `agentq run -g heavy -- cargo test` (task 320, 20 unit and 27
  integration tests) all exit 0.
