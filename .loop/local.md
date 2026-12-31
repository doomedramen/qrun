# Local rules

What this project does differently from the loop's defaults. Read this straight after
`.loop/LOOP.md`. Where it disagrees with that file or with a brief in `.loop/roles/`,
this file wins (rule L15). Anything not listed here follows the loop exactly. A refresh
of the loop never replaces this file, and the human may edit it at any time.

## Rules that differ

- L9 (heavy commands go through the queue): here, the queue is this project's own
  tool. The project dogfoods
  ([decision](../docs/decisions/2026-12-24-dogfood-the-queue.md)): the prefix in
  `.loop/config.toml` is `scripts/q run -g qrun-mac --`, run from the root of your
  worktree. The suite on Linux goes into the group `qrun-linux`:
  `scripts/q run -g qrun-linux -- orb -m qrun-linux bash -lc '...'`. Each of the two has a limit of 1, and no full suite of the loop
  runs in `heavy`, where the jobs of the human's other projects wait. The price: a suite can run beside such a job
  ([decision](../docs/decisions/2026-12-31-the-loop-has-queue-groups-of-its-own-and-lands-in-stacks.md), also for the four rules that name the human's yes of 2026-12-31).
  `scripts/q` uses the `qrun` built from `main` when it works, and the `qrun`
  on `PATH` when it does not ([how it picks](../docs/architecture.md#dogfooding)). Both
  use the same daemon, so there is one queue. Cancel a job with the built
  `qrun cancel ID` (`target/release/qrun` in the main checkout). `ID` is the number that
  `run` printed when it started: `qrun: queued task ID in group qrun-mac`, or `attached to task ID`
  when the same command was already in the queue.
- Every role: that one daemon serves every project on this machine. Never stop it, never
  restart it, and try nothing out on it. A trial gets a `QRUN_HOME` of its own, and with
  it a daemon of its own, which you stop when you are done, with the `kill` and the
  `launchctl bootout` in the header of `scripts/overlap-demo.sh`. Take the process id and the
  label from the files in your own folder, never by guessing which daemon looks new: other
  agents' trials and test runs start daemons that look just like yours.
- Every role: never run `launchctl bootout` unless the label matches `^dev\.qrun\.daemon\.[0-9a-f]+$`, checked by the
  script itself right before the call. With an empty label, `launchctl bootout gui/UID/` ends the whole login session of
  the human: every app, every agent and the shared queue. A trial script did that on 2026-12-30. The check to copy is the
  one in `clean` of `scripts/overlap-demo.sh`; a variable that is only "not empty" is not enough.
- Merger brief: here, after each merge that changes code, the merger also runs these in the main
  checkout, one by one (none of them is a heavy command):
  1. `cargo build --release`, so that `scripts/q` finds a `qrun` built from the new `main`.
  2. `scripts/q run -g check -- sh -c 'exit 3'`, which must end with exit 3.
  3. `ln -f ~/.cargo/bin/qrun target/release/qrun-previous`, which keeps the installed `qrun` as a way back.
  4. `cargo install --path . --locked`. The human's other projects use the installed `qrun`, and it is to be
     as new as `main` (the human, 2026-12-24). Never put it there with `cp`: while a daemon runs, every
     later command would die with exit 137.

  If a step fails, the merger stops there, says so in its report and files a P1 ticket. The installed
  `qrun` then stays as it was. If it was the build that failed, `scripts/q` falls back to it by itself.
- L11 and every brief, for a branch that changes only files in `docs/`, `tickets/`, `milestones/` and `.loop/`, or `STATUS.md` and `ROADMAP.md` (the human's yes of 2026-12-31): it needs
  `cargo test --test docs`, with `cargo test --test unload` if it changes anything in `docs/`, and no other check, from the implementer, the reviewer and the merger. (`tests/unload.rs` reads all of `docs/`, and guards against another logout.) If it changes `docs/using.md`, it needs `cargo test --test integration` too, which reads that page. `README.md` and
  `SECURITY.md` are not in this list.
- Reviewer brief, step 3 (the human's yes of 2026-12-31): do not repeat a full suite that passed on the same commit. The implementer writes the task number and the commit into the ticket log. Look the result up with
  `target/release/qrun wait ID --tail 5` in the main checkout: the first line names the command, the last one the result. Commits after that one count as the same only if
  they change nothing but files of the rule above, and not `docs/using.md`; after other changes in `docs/`, run the docs and unload tests again. Run the ticket's own tests yourself, also without the change, to see them fail. If there is no such result, run the suite.
- Merger brief and orchestrator (the human's yes of 2026-12-31): several approved branches may land together. Stack them, each rebased onto the one before, and run the checks once on top, on each system. If a check fails,
  land the branches one by one, each with its own checks. The merger's suite is never left out, unless every branch falls under the rule for docs above.
- Merger brief, after the push (the human's yes of 2026-12-31): look at the last finished CI run of `main`, with `gh run list --branch main` and `scripts/ci look ID` ([a red run](../docs/architecture.md#a-red-run)). Do not wait for the run
  of your own push. A failed test gets a ticket. A run that only got no machine is started again by itself; if that has given up, `gh run rerun ID --failed`.
- Every role: a failure that looks like the queue's own fault (exit 125, a job lost,
  a wrong exit code, two heavy jobs overlapping) is a finding about this project. File
  a P1 ticket with the exact command and output, then rerun the command with the `qrun`
  from before the last merge: `target/release/qrun-previous` in the main checkout, in the place of
  `scripts/q` (the installed one is as new as the one that failed). It talks to the same daemon, so
  it helps against a fault in the command `qrun`, not against one in the daemon. If the
  job is still queued or running, cancel it first, with the built `qrun cancel ID` and the
  id that `run` printed. Otherwise the rerun attaches to it.
- Every role: no `sudo` on this Mac, not even to look.
- Added to `docs/decisions/README.md`: when only a part of a record is changed, the record keeps its status, followed by the part and the newer record:
  `to review; point 2 is overturned by <file>`, with a few words on what holds now. The rest of it still holds, and only
  that is accepted at the gate. Whoever writes the newer record adds this to the older one, in the same branch. Nothing
  else in the older record changes.
- Every role: a queued job holds up every other agent that waits in its group, so keep it under 5
  minutes. To show that a fault is gone, repeat the one test for as many rounds as fit in
  that time, and prefer a test that provokes the fault directly over more rounds. Give it a limit of its own, because a test that hangs ends by itself
  never: on 2026-12-27 one held the queue for 7 hours. `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`, and on Linux
  `timeout 600` inside the `bash -lc`.
- Every role: from the moment your test run starts until it has ended, build nothing in the same worktree, also no `cargo build` or
  `cargo test --no-run`. The tests start `target/debug/qrun` over and over, and a build replaces it. Tried on 2026-12-29 with one test: a command that starts
  in that moment is not found, or macOS kills it (signal 9) before it prints anything.
- Every role: to try qrun on Linux you may use OrbStack on this Mac (the human, 2026-12-24,
  [ticket](../tickets/done/2026-12/2026-12-24-how-agents-run-linux.md)), within these limits:
  - You may start OrbStack, create one Ubuntu machine named `qrun-linux`, download an Ubuntu image and
    a Rust toolchain for it, and run throwaway containers. Use the machine if it is there already.
    Remove each container when you are done with it; the machine stays.
  - Touch no other machine, container, image or volume, and no setting of OrbStack. Remove things by
    name only, never with a `prune`.
  - Before you start it, look whether it runs, with `orbctl status`. (`orb list` and most other `orb` commands
    start it by themselves.) If you started it, create the file
    `.loop/worktrees/orbstack/started-by-the-loop` in the main checkout (it is not committed). While you use OrbStack,
    keep a file named after your ticket in the same folder, and delete it when you are done. If
    `started-by-the-loop` is there and no other file is, delete it and stop OrbStack. If OrbStack was
    running before, leave it running.
  - A build there goes into a folder of the machine itself, never into the `target/` of a checkout,
    which holds the programs for the Mac. The test suite is a heavy command there too (L9).
  - To try qrun there without a systemd user manager, unset one variable and point the other to nothing:
    `env -u DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR=/nonexistent qrun ...`. With both unset, qrun finds the manager by
    itself, and with only the second one changed, systemd can still answer.
  - On `qrun-linux` the file `/run/systemd/system/service.d/zzz-lxc-service.conf` silently turns off `PrivateTmp`, `ProtectHome`, `ProtectSystem` and more, also
    with `systemd-run -p`. A drop-in for the unit named `zzzz.conf` gets past it.
