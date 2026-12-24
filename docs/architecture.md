# Architecture

## Stack

- Rust, edition 2021, one binary crate `qrun` with a library (`src/lib.rs`) so the
  parts can be unit-tested.
- Dependencies: `clap` (CLI parsing, with `derive` and `env`), `serde_json`, `toml`,
  `chrono`. No async runtime.
- Needs [pueue](https://github.com/Nukesor/pueue) with its daemon running.
  Developed and tested against pueue 4.0.5 on macOS. Supported versions and
  platforms: see [goals](goals.md#supported).

## Main idea

pueue owns the queue, the daemon and the running of jobs. qrun is a thin layer that
shells out to the `pueue` binary and reads its JSON output. qrun keeps no daemon and
no queue state of its own; the only things it stores are finished logs and
results, the lock file, and what the last `status` call showed.

## Parts

| File | Holds |
|---|---|
| `src/main.rs` | The clap CLI: parses arguments, calls one function in `cmd`, exits with its code. |
| `src/cmd.rs` | The commands (`run`, `submit`, `wait`, `status`, `log`, `cancel`), dedupe, saving results, pruning logs, the printed report. |
| `src/pueue.rs` | `Client`: runs the `pueue` binary (`status --json`, `add`, `wait`, `log --json`, `group`, `kill`, `remove`) and parses its JSON into `Task`, `State`, `Outcome`. Also the `Error` type with its exit code. |
| `src/config.rs` | Group limits from the config file, and the paths (config, cache, logs). |
| `src/fmt.rs` | Durations, tail of a text, truncation for the status table. |
| `src/quote.rs` | Shell-quotes an argument list into one command line. |
| `tests/integration.rs` | End-to-end tests against the real pueue daemon. |

## How a job flows

1. `queue` (used by `run` and `submit`) resolves the directory, shell-quotes the
   arguments into one line, loads the config, and checks the daemon is up.
2. It takes an exclusive file lock on `<cache>/lock`, so that two qrun
   processes cannot both miss each other's task and queue a duplicate.
3. It creates the pueue group if missing (see [groups](features/groups.md)), then looks
   for an identical live task (see dedupe in [run](features/run.md)). If none, it calls
   `pueue add -g GROUP -w DIR -p -- LINE` and reads the task id.
4. `wait_for` blocks on `pueue wait ID -q`, then reads the finished task.
5. `finalize` writes the full output and a JSON result file to the log directory,
   removes the task from pueue, and prunes old logs.
6. `report` prints the header, the tail and the result line, and returns the job's
   exit code.

## Task identity

pueue reuses task ids after tasks are removed. qrun tells tasks apart by
id plus pueue's `created_at` time. `run` remembers the creation time of the task it
queued; if the id now belongs to another task, or to none, the result is read from the
saved result file.

## Where data lives

| Path | Holds | Override |
|---|---|---|
| `~/.config/qrun/config.toml` | Group limits. | `QRUN_CONFIG` |
| `~/.cache/qrun/logs/` | `YYYYMMDD-HHMMSS-ID.log` (full output) and `.json` (result) per collected task. Pruned after 7 days. | `QRUN_HOME` (the cache directory) |
| `~/.cache/qrun/status-last` | The tasks and states shown by the last `status` call, and when (see [status](features/status.md)). | `QRUN_HOME` |
| `~/.cache/qrun/lock` | The lock file used while queueing. | `QRUN_HOME` |

`QRUN_PUEUE` names the pueue binary. `QRUN_GROUP` sets the default group.

## Exit codes

- The job's own exit code, for `run` and `wait`.
- `125`: an error of qrun itself.
- `130`: the task was cancelled while queued (see [cancel](features/cancel.md)).
- `2`: the pueue daemon is not running. One line with the fix is printed.
- Every line qrun itself writes starts with `qrun:`. Errors and the notes of `run` and
  `submit` go to stderr. What a command was asked for goes to stdout: the report of
  `run` and `wait`, the output of `status` (also `queue empty` and the repeat line),
  the path or log of `log`, and `cancelled task ID`.

## Constraints

- Output is small by design: every command prints as little as an agent needs.
- No colour unless stdout is a terminal and `NO_COLOR` is unset.
- One machine. No network, no remote queues.
