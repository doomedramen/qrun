---
title: Send an agent that looks for jobs to cancel to a status that shows their ids
status: done
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-28
raised-by: agent
owner: loop-implementer
branch: 2026-12-28-block-looks-for-jobs-in-a-status-without-ids
rejections: 0
---

## Problem

The block for agents (`src/instructions.md`, the same text in the README under "For agents") says: "After stopping another agent, look at `qrun status` once
and cancel its jobs." If any caller has printed the table within the last 5 minutes and nothing has changed since, `status` answers
with one line that has counts and no ids. The agent then cannot find the jobs, and the line tells it not to ask again.

Steps, with the installed 0.2.0 and a `QRUN_HOME` of its own (output not at a terminal):

```
qrun submit -- sleep 60; qrun submit -- sleep 61
qrun status | cat      # the table
qrun status | cat      # a second caller:
qrun: 1 running, 1 queued, no change since 0.1s ago; do not poll, a wait returns when its task is done
```

`status` does what `docs/features/status.md`, "A repeated check", says, and that rule is the human's. The fault is in the block. `qrun status --json` always
shows every task with its id, directory and command.

## Acceptance criteria

- [x] The sentence in the block leads to the ids whatever another caller did before. Proposed words, 7 bytes longer:
      "After stopping another agent, look at `qrun status --json` once and cancel its jobs."
- [x] `src/instructions.md` and the README say the same (`the_readme_shows_the_instructions_that_qrun_prints` passes).
- [x] When `status` prints its one line does not change.

## Notes

- [Finding](../../docs/research/2026-12-28-five-agents-with-only-the-block.md), trial 2.
- Against it: `--json` is also a way to poll. `tickets/done/2026-12/2026-12-24-first-status-shows-no-queue.md` had, as an option that was not picked, to name it in the
  line that `status` prints. Here only an agent that has just stopped another one reads it, with the word "once".
- `--json` has no mark `(nobody waits)`; the agent has to know the job by its directory and command.
- The release does not have to wait for this. It is better in it, because projects copy the block and keep the copy they have.
- `2026-12-26-readme-for-a-newcomer.md` changes the README at the same time.

## Log

- 2026-12-28: filed by the researcher.
- 2026-12-29: implemented, words only. The sentence in `src/instructions.md` and the README has the proposed words. The block went from 3398 to 3405 bytes
  (`wc -c src/instructions.md`); the docs give no fixed limit, only that it stays short.
  - `docs/features/status.md`, "A repeated check", says why the block names `--json`. All mentions of `status` in README, `docs/` (without research and
    decisions) and `src/` were read: no other one sends an agent to plain `status` for an id, except three errors in `src/cmd.rs`, filed as
    `2026-12-29-errors-send-an-agent-to-a-status-without-ids.md`. The others are for a person, or describe the command.
  - Trial with the built `qrun`, a `QRUN_HOME` of its own and stdout not a terminal (start of the paths cut):

    ```
    $ qrun submit -C .../a -- sleep 60; qrun submit -C .../b -- sleep 61
    A$ qrun status | cat
      ID GROUP STATE   WAITED    RAN PROJECT DIR              COMMAND
       0 heavy running   0.3s   0.8s -       …cratchpad/bls/a sleep 60
       1 heavy queued    1.0s      - -       …cratchpad/bls/b sleep 61
    B$ qrun status | cat
    qrun: 1 running, 1 queued, no change since 0.0s ago; do not poll, a wait returns when its task is done
    B$ qrun status --json | cat
    [{"command":"sleep 60","dir":".../a","group":"heavy","id":0,"ran_s":0.811,"state":"running","waited_s":0.286},{"command":"sleep 61","dir":".../b","group":"heavy","id":1,"ran_s":0.0,"state":"queued","waited_s":1.079}]
    C$ qrun status | cat
    qrun: 1 running, 1 queued, no change since 0.1s ago; do not poll, a wait returns when its task is done
    $ qrun cancel 1; qrun cancel 0
    qrun: cancelled task 1
    qrun: cancelled task 0
    ```

    The one line comes as before, also after `--json`. No code of `status` changed. The trial's daemon is stopped.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: no findings. `cargo test --test docs`: 5 passed, among them
    `the_readme_shows_the_instructions_that_qrun_prints`.
  - Full suite at f0534f7: `scripts/q run -g heavy -- gtimeout 600 cargo test`: task 1298 ok (exit 0), ran 1m33s, 419 passed, 0 failed, 0 ignored.
- 2026-12-29 (merger): closed and merged. The block for agents says to look at `qrun status --json` for the jobs to cancel.
  Review verdict: approve. Checks on the two branches stacked and rebased onto main (top bdc8815): `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and
  `cargo test --no-run`, each exit 0; `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS, exit 0 (task 1311, integration 264 passed). On Linux
  clippy, exit 0, and `timeout 600 cargo test`, exit 0 (task 1312, integration 269 passed, `a_number_from_another_container_is_not_named` among them).
