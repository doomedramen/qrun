---
title: Keep other users of the machine from reading saved logs and results
status: done
milestone: 3. Released
priority: P2
area: logs
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-saved-logs-can-be-read-by-other-users
rejections: 0
---

## Problem

The daemon's directory has mode 0700, "which keeps out other users" (`docs/features/daemon.md`, "Sandboxed agents"). The logs and results do not: `~/.cache/qrun/logs/` is made with mode 0755 and
its files with 0644 (umask 022; `new_log_file`, `save_output` and `save_result` in `src/cmd.rs`). They hold all that a job printed and its whole command line, also a token in it. No doc says so.

Who can reach them depends on the home folder. On the Mac where this was seen it is `drwxr-x---` with group `staff`, which is the group of ordinary accounts on macOS, and `~/.cache` is 0755. That another
account can read a log was not tried, because there is none to try it with.

P3: it takes a second account on the machine, and a later version can still change the mode of a folder that is there.

## Acceptance criteria

- [x] A folder `logs/` that qrun makes has mode 0700, as the daemon's directory. The mode of one that is there is either changed too or left, and the log says why.
- [x] A test shows the mode, and `docs/features/log.md`, "Saved files", states it.

## Notes

- `docs/research/2026-12-29-a-variable-with-a-space.md`, part 2.

## Log

- 2026-12-29: filed.
- 2026-12-29: raised to P2 by the orchestrator: best done before the first release, because later the folders of users are already there.
- 2026-12-29: `logs/` is now made by the function that makes the daemon's directory (`create_private_dir` in `src/daemon.rs`): `mkdir` with mode 0700, so it is never open, also not for a moment.
  Its parent, `~/.cache/qrun`, is made as before.
- 2026-12-29: choice: a folder that is already there is left as it is. Reasons:
  - It is the rule for the daemon's directory too ("The mode of an existing directory is the user's choice", with a test).
  - qrun cannot tell a folder that an earlier version made 0755 from one that the user opened on purpose; changing it at each job would undo the user's `chmod` each time.
  - Nothing can fail: a link, or a folder of somebody else, is used as before.
  - The price: whoever used a version from before today keeps an open folder until they run `chmod 700 ~/.cache/qrun/logs`. `docs/features/log.md` says so. There is no release yet, so these are few.
- 2026-12-29: `create_private_dir` now accepts any error of `mkdir` when the directory is there, as `create_dir_all` did for `logs/`. Before, only "it exists" counted, and macOS answers `mkdir /` with another error.
- 2026-12-29: who else reads the folder (searched in `src/` for `log_dir`, `cache_dir`, and each place that writes a file): only `qrun` commands of the same user, never the daemon. Another account that shares the home folder
  was already kept out by the daemon's directory; root reads it all the same. Outside the daemon's directory qrun writes `logs/`, `status-last` (ids, creation times and states, no command line) and `lock` (empty). So no ticket was needed.
- 2026-12-29: test `a_new_folder_for_logs_is_private_and_an_existing_one_is_not_changed`: umask 000, 022 and 077, a folder with 0755, a link to one with 0750. With the old code it fails (`umask 000`, 0777 instead of 0700).
- 2026-12-29: evidence, at commit 3423401. Only this log was added after it.
  - Mac: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean; `scripts/q run -g heavy -- gtimeout 600 cargo test`: exit 0, no failure, 265 integration tests, task 1331, ran 1m38s.
  - Linux (`qrun-linux`): `timeout 600 sh -c "cargo clippy --all-targets -- -D warnings && cargo test"` through the queue: exit 0, no failure, 270 integration tests, task 1332, ran 1m38s.
- 2026-12-29: left over: the folder `~/slp` in the machine `qrun-linux` (a clone and its build). A safety check refused a command with `rm -rf ~/slp` in it, so it was not removed; a person has to.
- 2026-12-29: closed by the merger. Merged: `logs/` that qrun makes has mode 0700; one that is there is left. Review: approve. On the stack with `2026-12-29-variable-with-a-space-is-not-set`, rebased onto `main` (a74629a):
  `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0. Mac: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`, task 1349, exit 0, 268 integration tests.
  Linux (`qrun-linux`): `scripts/q run -g qrun-linux -- ...` clippy, then `timeout 600 cargo test`, task 1350, exit 0, 273 integration tests. The user allowed these runs to go past the shared queue group.
