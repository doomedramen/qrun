# Spec research: name, pueue versions, Linux, edge cases, release

Date 2026-12-24. Done during the spec interview by a read-only agent. `[ran]` was
reproduced on a private pueue 4.0.5 daemon with the installed `agentq` binary;
`[code]` was read from the source only. Nothing was run on Linux or on pueue 3.x.
Background, not requirements: each item becomes a ticket when milestone 2 or 3 is
planned.

## Name

- The crate name `agentq` is taken on crates.io (v0.2.1, created 2026-09-08, a
  library: "embeddable job queue ... for agent tool calls"). PyPI `agentq` is taken
  too. No Homebrew formula, nothing on npm.
- Unused on crates.io: `agentq-cli`, `agent-q`, `agentqueue`, `agentq-pueue`,
  `pueue-agentq`. A crate of another name can still install a binary called `agentq`.

## pueue versions

- All subcommands and flags agentq uses exist in 3.4.1 and 4.0.5; group and log JSON
  have the same shape. The task status JSON differs: 4.x nests times and result in the
  state (`{"Done":{enqueued_at,start,end,result}}`), 3.x does not.
- On 3.x agentq would report every finished job as "error (exit 1)" with 0s times
  `[code]`. There is no version check.
- Realistic minimum: 4.0.0 (2025-03-09), with a clear refusal below it.
- Shipped: Homebrew, Arch, cargo, nixpkgs unstable 4.0.5; nixpkgs 26.05 and Alpine
  edge 4.0.4; Debian and Ubuntu have no package. Upstream has static Linux binaries
  and a systemd unit.

## Linux

- `File::lock` needs Rust 1.89; `Cargo.toml` has no `rust-version`.
- The daemon hints in `src/pueue.rs` and the README say `brew`. Linux needs for
  example `systemctl --user enable --now pueued`. Fallback binary paths are macOS only.
- `XDG_CONFIG_HOME` and `XDG_CACHE_HOME` are ignored.
- With `HOME` unset, files go to `.cache/agentq` in the current directory `[ran]`.

## Edge cases, worst first

1. Non-UTF-8 output is lost `[ran]`: pueue's JSON log returns an error string, agentq
   saves that as the log, reports ok, and removes the task (and pueue's own log).
2. Several waiters on one task race `[ran]`: of three attached `run`s one got "no log
   for task", exit 125, though the job succeeded. `finalize` takes no lock.
3. Id reuse `[ran]`: pueue gives highest id + 1, so 0 again once empty. `wait 0` after
   a second `submit` returned the second job's result. `run` is guarded by creation
   time; `wait`, `log` and `cancel` are not.
4. `cancel` on a queued task ignores a failed `pueue remove`, so it can print
   "cancelled" while the job runs `[code]`.
5. Dedupe attaches to a stashed task, so `run` blocks until someone enqueues it
   `[ran]`. A paused group blocks with no message `[code]`. Dedupe ignores differences
   in environment `[code]`.
6. A job that dies of SEGV or TERM is reported "killed (exit 137)", the same as a
   cancel `[ran]`. pueue does not expose the signal.
7. `log --print | head` panics on the broken pipe, exit 101 `[ran]`.
8. Output is bounded by lines only: one 300 KB line is printed in full with
   `--tail 5` `[ran]`. ANSI codes pass through `[code]`.
9. The whole log is held in memory several times over `[code]`.
10. Saved file names use whole seconds plus id; two tasks with the same id in one
    second would overwrite each other `[code]`.
11. If saving the log fails, the exit is 125 and the job's own code is lost `[code]`.
12. Any `pueue status` failure is reported as "daemon is not running"; an unreadable
    config file is treated as empty `[code]`.
13. A limit of 2^32 wraps to 0, which pueue treats as unlimited `[code]`.
14. The lock blocks with no message or timeout; pruning runs only on collect, so
    never-collected tasks stay in pueue `[code]`.

Test gaps: no integration test for `log`, `cancel`, the status table, concurrency, or
any item above.

## Release

- Blockers: the GitHub repo is private and has no licence; `Cargo.toml` lacks
  `license` and `repository`; crates.io requires a licence.
- CI: ubuntu and macOS matrix, pinned pueue (release binaries on Linux, brew on
  macOS), `pueued -d`, fail if the daemon is absent. A private daemon through
  `PUEUE_CONFIG_PATH` worked and keeps tests off the shared queue. Add jobs on Rust
  1.89 and pueue 4.0.0.
- Binaries: cargo-dist (v0.34.0) generates the release workflow, installers and a tap
  formula; a hand-written matrix and tap is less machinery but more upkeep. A tap can
  declare `depends_on "pueue"`. Start with a tap, not homebrew-core.
- Smallest sound path: settle the name, CI, crates.io, then cargo-dist with a tap.

## Still uncertain

Behaviour on Linux and on pueue 3.x and 4.0.0; Fedora packaging.
