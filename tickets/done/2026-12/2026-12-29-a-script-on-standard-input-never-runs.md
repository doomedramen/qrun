---
title: Do not report ok for a script that was given on standard input and never ran
status: done
milestone: 3. Released
priority: P1
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-script-on-standard-input-never-runs
rejections: 0
---

## Problem

An agent hands over a script as it does everywhere else, and gets a success for work that was never done:

```
$ qrun run -- bash -s <<'E'
echo tests ran; exit 1
E
qrun: queued task 0 in group heavy
qrun: no output
qrun: task 0 ok (exit 0), waited 0.3s, ran 0.3s, log ...
```

Shown with `bash -s` and `python3 -`, each time. The same is to be expected of `psql < file.sql` or `patch < file`. A job's input is empty by design (`exec /bin/sh -c "$1" </dev/null` in `shell_command`,
`src/jobs.rs`), and `docs/features/run.md` and `docs/using.md` say so. But nothing says it where it happens, and the block for agents does not either. `queue` in `src/cmd.rs` never looks at its own input.

P1: exit 0 for a script that would have failed is what `docs/goals.md`, "Must never happen", is there to prevent, and a here-document is an ordinary thing for an agent.

## The choice

| Option | For | Against |
|---|---|---|
| a note on stderr | breaks no call | `qrun run -- bash -s <<E && deploy` still deploys; a line for each round of a loop |
| **refuse, exit 125, nothing queued** | no wrong success; the line says the cure | also refuses calls where the input was meant for somebody else, see below |
| pass the input on | works as elsewhere | an open pipe without an end, as harnesses give, would hang the job; it eats the rest of a loop's list; the dedupe would have to compare input; a feature |

Chosen: **refuse**, by priority 1 (correctness) in `docs/goals.md`. It can still become "pass it on" in a later version; a call that works today could not become an error later as easily.

What it costs, to be written into the decision: today `while read f; do qrun run -- test "$f"; done < list` works (tried), and so do a git `pre-push` hook, which gets a list on its input, and a script that is itself piped into a shell.
They will be refused until the call has `</dev/null`, so the line has to name that cure.

## Acceptance criteria

- [x] `run` and `submit` whose standard input is a regular file with something left to read, or a pipe or socket that holds data, queue nothing and end with 125 and one line. It says that a job gets no input, that a
      script goes into a file, and that `</dev/null` is the way if the input was not meant for the job.
- [x] A terminal, `/dev/null`, a closed input, an empty file and an open pipe without data are as before. An open pipe holds up a command by at most 0.1 s, and qrun takes nothing from the input.
- [x] It is checked before the lock is taken and before a daemon is started.
- [x] A pipe whose writer is slower than the look is not noticed. The docs say so.
- [x] Tests for a here-document, a file, a pipe with data, and an open pipe without data.
- [x] `docs/features/run.md`, `docs/features/submit-wait.md` and `docs/using.md` say it, the block for agents (README and `qrun instructions`) in at most one line, and a decision record (made by agent, to review) has the table above.

## Notes

- `FIONREAD` or `poll` tell whether a pipe holds data. For a file, compare its size with the present offset.
- Touches `queue` in `src/cmd.rs`, as `2026-12-29-error-lines-that-do-not-name-the-cure.md` does.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29, implementer, before any code: **well-known harnesses do feed a long-lived shell through a pipe, with more data behind each command**, so a refusal of every pipe with data would break all their calls.
  Read in their sources on this day:
  - Anthropic's page on the bash tool (platform.claude.com, "Bash tool"), whose sample code many harnesses copy, in every language it shows: `stdin.write(f"{command}\necho {sentinel}\n")`. While the command runs, the `echo` line waits in its input. Every call would be refused.
  - LangChain, `ShellToolMiddleware` (`langchain/agents/middleware/shell_tool.py`): writes the command and then `printf '<marker> %s\n' $?` as a line of its own. The same.
  - Anthropic's computer-use demo (`tools/bash.py`): `command; echo '<<exit>>'` in one line, so only a command of several lines leaves something behind.
  - ByteDance's trae-agent puts the command between `(` and `)`: bash reads all of it first, nothing is left.
  - Not affected: Codex (`/dev/null` for its shell tool, `codex-rs/core/src/spawn.rs`), Gemini CLI (a terminal, or `ignore`), Claude Code (measured in the harness of this session: an open socket without data).
  Tried with a small script on macOS 27.2 and Ubuntu 24.04: such a shell differs from a here-document in one thing, its writer is still there. A here-document is a file in bash 3.2 and zsh, but a **pipe** in bash 5.2 and dash, so
  "refuse files, note pipes" would miss it on Linux. The writer of that pipe is gone, though, as is that of `cat script | qrun run ...` as soon as `cat` has ended, and `poll` tells (`POLLHUP`; for a socket whose peer has only shut down its side, Linux says `POLLRDHUP`).
  So: refuse a file, and a pipe or socket that holds data and that nobody can write to any more; where the writer is still there, queue the job and add one line. This departs from the first criterion on purpose, as the brief of this job allows.
- 2026-12-29, implementer: done. `src/input.rs` looks at the input, `queue` in `src/cmd.rs` refuses (125, before the lock and the daemon) or adds a line to the note. Docs, the block for agents and
  [the decision](../../docs/decisions/2026-12-29-a-script-on-standard-input-is-refused.md) say it.
  - **The first criterion is met except for one case, on purpose**: a pipe or socket that holds data and whose writer is still there is queued, with a line on stderr (see the entry above). A reviewer who wants the
    criterion to the letter has to turn down point 2 of the decision.
  - Shown to fail without the change: with the look taken out, `a_script_on_standard_input_is_refused`, `a_refused_input_is_left_as_it_was` and `a_shell_that_is_fed_through_a_pipe_can_queue` fail; with every pipe with data
    refused, the last one fails.
  - By hand on macOS 27.2 and Ubuntu 24.04, each with a queue of its own: here-document, `cat file |` and a loop are refused, the loop with `</dev/null` works; `nohup`, `xargs`, `<&-` and this harness's socket are as before; a shell
    fed line by line gets its job and the note; an open pipe costs 0.093 s on Linux and 0.097 s on macOS.
  - `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass on macOS, clippy also on Linux.
  - `scripts/q run -g qrun-linux -- orb ... timeout 600 cargo test`: first run 280 passed, 1 failed, `no_code_in_a_name_or_a_command_reaches_the_terminal` (task 1375); second run all passed (task 1376).
  - `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: two runs failed with that same test and no other (tasks 1374, 1377, load average above 120). Its job is `sleep 60 CODES`, which `sleep` refuses, so it ends at once. That has
    nothing to do with this change, but no suite could pass, so the test is repaired in a commit of its own (ticket `2026-12-29-a-test-counts-on-a-sleep-that-ends-at-once.md`). Third run, with that: all passed
    (task 1378). The repaired test has not run on Linux.
- 2026-12-29, review of ed90873: approve with changes, words only. Found by the reviewer: with a here-document larger than the pipe, dash's writer is still there, so a 200 KB `bash -s <<E` in dash and `cat big | qrun run -- bash -s`
  (3 of 3) are queued and end `ok (exit 0)` with only the extra line; and the hooks of an agent, which get JSON on their input, were not named (`echo JSON | sh -c "qrun run -- true"` ends with 125). Done:
  the decision, `run.md` and `using.md` say both; the full pipe is `2026-12-29-a-script-larger-than-the-pipe-still-ends-ok.md`; the ticket on the test with `sleep` is closed, because b6c3fcc meets it.
  The error line names `</dev/null` already. No code was changed.
- 2026-12-29, after the merge stopped (task 1417) at `a_pipe_is_whole_only_once_its_writer_is_gone`: "left: Fed right: Whole". The cause is not a short moment. `SlowStart` in the tests of `src/jobs.rs`, from the branch on the slow start of a
  program, forks a child that starts no program of its own and so keeps every open file of the test process, also the writer of this pipe, until its test is over. On top of the stack (4b7dddb) the test failed in 20 of 20 runs (task 1419).
  It now runs itself again in a process of its own, where no other test forks, and still fails when `look` never sees that the writer is gone. The pipe in `a_script_on_standard_input_is_refused` had the same weakness; perl makes it now.
  The other tests in `src/input.rs` do not have it: `shutdown` holds for every process that has the socket.
  Evidence: 20 of 20 runs of both in this branch (task 1420), and 20 of 20 of all unit tests with this change on top of 4b7dddb (task 1421). Clippy and fmt pass.
  For a user the same means: if something else that was started at that moment still holds the writer for longer than the look, the job is queued with the extra line and not refused, as with a slow writer.
- 2026-12-29, closed by the merger: a script on standard input is refused with 125. Review: approved with changes, made. On top of the stack of seven branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 465 passed, 0 failed (task 1424); `timeout 600 cargo test --no-fail-fast` on Linux 467 passed, 0 failed, clippy exit 0 (task 1423).
