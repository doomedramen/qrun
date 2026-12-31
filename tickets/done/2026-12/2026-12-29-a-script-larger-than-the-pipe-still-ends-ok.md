---
title: Refuse a script on standard input that is larger than the pipe
status: done
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-script-larger-than-the-pipe-still-ends-ok
rejections: 0
---

## Problem

`run` and `submit` refuse input that is whole: a file, or a pipe or socket with data whose writer is gone. A script larger than the pipe holds (64 KiB on Linux) keeps
its writer, which waits until somebody reads. So `cat big | qrun run -- bash -s`, and in dash also a here-document of that size (`bash -s <<E` with 200 KB), are
queued and end with `ok (exit 0)` for a script that never ran, with only the extra line on stderr. The review of
`2026-12-29-a-script-on-standard-input-never-runs.md` tried both; `cat big` did it 3 times of 3.

A pipe that is full when qrun looks could be refused as well.

## Check first

A pipe with data and a living writer is not refused because some harnesses keep one shell and write each command to its input, with a line behind it that prints a mark
([decision](../../docs/decisions/2026-12-29-a-script-on-standard-input-is-refused.md)). Such a pipe can be full too, and a refusal there would break a call that is right:

- one tool call with a long text behind the call of qrun, such as `qrun run -- make` and then `cat > file <<'E'` with more than the pipe holds: all of it is written at once,
  and the shell has read only as far as the line with qrun;
- many commands that the harness has written ahead, without waiting for the mark of each.

Find out whether harnesses that do this are in use (Anthropic's sample code for the bash tool, LangChain's `ShellToolMiddleware`), and whether such a call is likely enough to
matter. If it is, the extra line stays the answer, and this ticket is closed with that reason.

## Acceptance criteria

- [x] The question above is answered in the log, with what was read or tried.
- [ ] If it is built: `run` and `submit` with a full pipe on standard input queue nothing and end with 125 and the line that is there already, on macOS and Linux, for `cat big |` and for a large
      here-document in dash. A pipe with data that is not full, with a living writer, is queued as before.
- [x] Tests for both, and [run](../../docs/features/run.md) ("Standard input"), [using](../../docs/using.md) and a decision record say it.

## Notes

- `look` in `src/input.rs`. `FIONREAD` tells how much waits; `F_GETPIPE_SZ` tells the size of a pipe on Linux only. On macOS a pipe grows with use, and a socket has a buffer of its own.
- A writer that writes in blocks can leave the pipe a little less than full and wait all the same.

## Log

- 2026-12-29: filed from the review of `2026-12-29-a-script-on-standard-input-never-runs.md`.
- 2026-12-30, implementer: **the question.** Yes, such harnesses are in use and such a call is ordinary, so no refusal is built. Read on this day: Anthropic's page on the bash tool
  writes `{command}\necho {sentinel}\n` in one go in Python, TypeScript, C#, Go, Java, PHP, Ruby and Rust; `computer_use_demo/tools/bash.py` of Anthropic's quickstarts and LangChain's
  `shell_tool.py` write the whole command and then the mark. None writes several commands ahead. But one call with `qrun run -- make` and then `cat >file <<'E'` with a long text is
  enough, and agents write files like that.
  Tried with 220 KB and a small program in the place of qrun that asks `FIONREAD` after 0.1 s, on macOS and on `qrun-linux`: `cat big |`, a here-document in dash, and such a call fed to
  bash and to dash. On macOS 65536 bytes waited in all four; on Linux 65536 of 65536 in three and 65494 in the call fed to bash. The writer was there each time. So nothing that qrun can
  see in the pipe tells them apart. Other ways (who else reads the pipe, a wait, reading it) are a guess, a wait, or take the input; the reasons are in
  `docs/decisions/2026-12-30-a-full-pipe-is-no-reason-to-refuse.md`.
- 2026-12-30, implementer: the first criterion is met. The second has no tick because it asks only for what is built, and nothing is. The third is met for the behaviour as it stays: the line on stderr was there and is right for this case, `run.md`, `using.md` and the
  decision say what happens, and `a_shell_that_is_fed_more_than_a_pipe_holds_can_queue` keeps a later change from refusing such a call. With a refusal at more than 60 KB put into `src/input.rs` as a
  trial it failed (`mark 125`). No code of qrun changed for this ticket.
  Checks for all three tickets on this branch, on the final code: `cargo build` ok (0.5 s, all built), `cargo clippy --all-targets -- -D warnings && cargo fmt --check` ok (42 s);
  `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast`: 528 passed, 0 failed, 2 min 1 s, waited 0.2 s;
  on Linux (`qrun-linux`, `scripts/q run -g qrun-linux -- orb -m qrun-linux bash -lc 'timeout 600 cargo test --no-fail-fast'`): 540 passed, 0 failed, 1 min 47 s, waited 0.2 s.
- 2026-12-31, implementer: after the review, the decision also names a refusal by the command, with a ticket of its own, `2026-12-31-refuse-a-shell-that-waits-for-its-script.md`.
- 2026-12-31: closed by the merger. A full pipe on standard input stays accepted, with the reason in a decision; only folders with a name of a daemon are taken over in `jobs/`; the installer names the files zsh reads with `ZDOTDIR`. Stack checked at 1e0c3b9: macOS 539 and Linux 547 passed, 0 failed. Review: approved.
