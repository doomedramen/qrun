---
title: Make the agent instructions true in every harness they name, and in its sandbox
status: done
milestone: 3. Released
priority: P1
area: docs
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-instructions-true-in-each-harness
rejections: 0
---

## Problem

The instructions block in the README ("For agents") tells every agent to start `qrun wait ID` in the
background, because "you are notified when it finishes", and to "stop and let the one wait wake you".
Codex and, by default, Gemini CLI do not wake an agent. One that does as the block says ends its turn, and
nobody reads the result of the job.

The block also says that a wait that has gone quiet is still running. Claude Code stops a background
command at a time limit in unattended sessions, and when the foreground subagent that started it ends.
Then a new wait is needed, and the block forbids it.

`docs/knowledge.md`, "Harness-neutral instructions", puts instructions for Claude Code, Codex, Cursor and
others in scope for this milestone. Evidence: `docs/research/2026-12-24-waiting-in-each-harness.md`.

The block also says nothing about sandboxes. Those of Claude Code and Codex keep qrun from its daemon, and
only the README says what to do. The human chose on 2026-12-24 that the block explains it
(`docs/decisions/2026-12-24-review-pack-recommendations.md`, 7).

## Acceptance criteria

- [x] The block (in the README; `2026-12-26-print-the-instructions-block.md` moves it into a file and prints it) says what to do where the harness
      wakes the agent, and what to do where it does not: Codex, Gemini CLI.
- [x] It says that a job is not harmed when its `run` or `wait` is stopped, and that `qrun wait ID` is then
      started again. It still forbids a second wait beside one that runs.
- [x] It warns a subagent not to end its turn while its wait runs, unless its harness wakes it.
- [x] It explains how qrun is let out of the sandbox of Claude Code, Codex and Cursor. The agent asks its
      user for that setting and does not change it itself, because it opens a lot
      (`docs/features/daemon.md`, "Sandboxed agents").
- [x] It says to call `qrun run -C DIR -- CMD` as a plain command, with no `cd` and no redirection in the same
      call, because those keep it in the sandbox.
- [x] The README says that Claude Code reads `AGENTS.md` only where there is no `CLAUDE.md`, and how to
      import it.
- [x] Each statement about a harness was checked against its current docs, or by running it, and the
      ticket log says which. Cursor's behaviour was not documented on 2026-12-24.
- [x] The example for compiling outside the queue builds what the queued command needs: the same profile and
      target in both. Today `cargo test --no-run` comes before `cargo test --release`, so the job compiles again.
- [x] The block says that a command attaches only to one from the same directory and in the same group. The block
      and the README's note on dedupe say that the environment is not compared, and that a variable that
      matters belongs in the command: `qrun run -- MODE=new CMD`.
- [x] The block covers exit code 2 (the daemon cannot be reached) and a `run` that the harness ended (143, 130 or
      137, which are also qrun's `cancelled` and `killed`), for example so: without a result line the exit code is not
      the job's. After 2 or 125 read the message; otherwise the job goes on, and `qrun wait ID` has its result.
- [x] The block says that stopping a `run` or `wait` does not stop the job, that `qrun cancel ID` does, and that the id is
      in the first line of the output. Who stops another agent looks at `qrun status` once and cancels the jobs that
      agent left. Claude Code answers a stop with "Successfully stopped task" and the command, so its agent takes the job
      for ended (`docs/research/2026-12-25-a-job-nobody-waits-for.md`).
- [x] The block says that the output of a waiting `run` or `wait` shows nothing new until the job has ended, so that there
      is nothing to look at in it. Agents poll the output file of a background command
      (`docs/research/2026-12-25-when-a-harness-stops-a-wait.md`, part 5).
- [x] The README says that `qrun log ID` of an unfinished job gives a copy of the output so far, which does not grow.
- [x] The block says that `killed (exit 137)` can mean that somebody cancelled the running job, not only that the job or the
      system ended it, and that others may be waiting for a job that you cancel: whoever ran the same command is attached to it.
- [x] The block tells agents to put a time limit into a command that may hang: `qrun run -- timeout 600 CMD`, which ends with
      `failed (exit 124)`. The limit goes inside, after `--`: `timeout 600 qrun run ...` would end the wait and not the job. The log says
      which supported systems have no `timeout`, and the README what to do there (macOS 27.2.1 has `/usr/bin/timeout`).
- [x] The block has three lines for benchmarks: where their results matter, queue builds too, in the same group; compare two versions in
      one job, not in two; look at the CPU time beside the time on the clock (`/usr/bin/time -p CMD`). The advice to compile outside the
      queue is narrowed to match.
- [x] The block says never to run the command without qrun because the wait is long or was stopped: the job goes on, and the
      command would run twice (added 2026-12-26 from `docs/research/2026-12-26-other-queues-for-agents.md`, part 3).
- [x] The block is no longer than it is now, or the log says why it has to be.

## Notes

**This is the first ticket of milestone 3** (the human, 2026-12-26,
`docs/decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md`): agents use the installed qrun already, and the block is wrong
in places. The time limit and the lines for benchmarks come from the same answers; reasons and findings are in
`docs/knowledge.md`, "Tell an agent, or a person, what they cannot see".

A wording to start from, for the bullets on `run` and on one wait per task:

> - For a wait that does not fit your harness's limit for one command: `qrun submit -- CMD...` prints a
>   task id, then `qrun wait ID`. If your harness tells you when a background command ends (Claude Code,
>   OpenCode, Copilot CLI), start that wait once in the background and stop. If it does not (Codex,
>   Gemini CLI), stay in your turn: in Codex look at that one session with the longest `yield_time_ms`; in
>   Gemini CLI run the wait in the foreground.
> - One wait per task. A quiet wait is still running. Only if your harness says that it was stopped, start
>   `qrun wait ID` again: the job goes on without it.

Check the times again before the release: these harnesses change every few weeks.

When a harness stops a wait, and what it sends: `docs/research/2026-12-25-when-a-harness-stops-a-wait.md`. New there:
Claude Code also stops waits of an idle session when memory is critically short; a command that it moves
to the background, or a turn that is interrupted in Codex, leaves the wait running.

Where the block can get shorter: `docs/research/2026-12-24-instructions-block-against-the-program.md`, part 4.

## Log

- 2026-12-24: filed from the research turn on agent harness conventions.
- 2026-12-24: the sandbox added, from the human's answers to the review pack of milestone 1.
- 2026-12-24: four criteria added from the research turn on docs against code: the example, attaching, exit code 2, `log`.
- 2026-12-25: exit codes of a stopped `run`, and the output file of a wait, added from the research turn on agent harness
  conventions.
- 2026-12-25: one criterion added, that a stop does not cancel, from the research topic on jobs that nobody waits for.
- 2026-12-26: one criterion added, on 137 and on cancelling a shared job, from the research turn on using qrun as an agent
  (`docs/research/2026-12-26-a-day-with-only-the-readme.md`, part 4).
- 2026-12-26: made the first ticket of milestone 3 by the human. Two criteria added from the ideas the human accepted: a time limit in
  the command, and benchmarks.
- 2026-12-26: checked while preparing milestone 3: every criterion still stands against the README of today. The table of harnesses and the
  order of the README are `2026-12-26-readme-for-a-newcomer.md`, not this ticket.
- 2026-12-26: criterion added on running the command without qrun, sent by the orchestrator from the research turn on other queues.
  Checked: Block's [post](https://engineering.block.xyz/blog/the-missing-piece-for-local-ai-development) says it of its first
  version (the time limit ended waiting commands, the agents then ran the build directly), and in the trials below the job went on.
- 2026-12-26: done. The block in the README is rewritten; around it stand `AGENTS.md` and `CLAUDE.md`, `timeout`, `time` and
  Cursor; the environment and the copy that `log` gives are in "Behaviour notes".
  - **Length**: 2514 characters, before 2415. The rule against running CMD without qrun came last and costs the difference. All other
    additions were paid for: gone are `N ahead`, the "do not poll" line of `status`, `-g` and `--tail`, and what the refusal
    inside a job says by itself.
  - **qrun, by running it** (installed `qrun`, macOS 27.2.1, a `QRUN_HOME` of its own): a `run` ended with TERM (143), KILL (137) and
    INT went on as a job, and `qrun wait 3` gave its output and exit 4; `timeout 1 qrun run` left the job, too. `MODE=new` as part of
    the command arrives; with `M=new` before `qrun` the call attached to the job without it. Another directory and another group made new
    jobs. The file of a waiting `wait` had 0 bytes, that of a `run` its first line. A cancelled running job was
    `killed (exit 137)` for the attached caller too, a queued one `cancelled (exit 130)`. No daemon: exit 2, a wrong directory: 125,
    a sandbox of `sandbox-exec` that closes files and socket: 2, each with a message and no result line. `qrun run` inside a job of its group: refused.
    `log` of a running job: a file that stayed at 2 lines. `cargo test --release --test sim --no-run`, then the same queued without
    `--no-run`: nothing compiled in the job.
  - **Harnesses, from their docs and sources of today; none was run**:
    Claude Code: woken, a foreground subagent's commands stop with it, time limit in unattended sessions
    ([tools](https://code.claude.com/docs/en/tools-reference#background-commands),
    [interactive mode](https://code.claude.com/docs/en/interactive-mode#how-backgrounding-works)); a background subagent is notified
    ([subagents](https://code.claude.com/docs/en/sub-agents)); `excludedCommands` does not cover a `cd` or a redirection
    ([settings](https://code.claude.com/docs/en/settings-reference#sandbox-excludedcommands));
    `AGENTS.md` ([memory](https://code.claude.com/docs/en/memory#agents-md)).
    Codex: an empty look waits 5 to 300 s, the exit code comes with the next look (`unified_exec/mod.rs`, `process_manager.rs`); the rule, and
    that a redirection escapes it ([rules](https://learn.chatgpt.com/docs/agent-configuration/rules)).
    Gemini CLI: 300 s without output, `backgroundCompletionBehavior` is `silent` (`docs/reference/configuration.md`).
    OpenCode: "notify the session when they finish" ([tools](https://opencode.ai/v2/docs/tools/)).
    Copilot CLI: a turn starts when a background command ends (changelog, 1.0.129).
    Cursor: the allowlist, and that allowlisted commands run outside the sandbox in Auto-review
    ([run modes](https://docs.grok.com/build/agents-window/agent/security/run-modes)). Waking is only in a reply of its staff in the
    forum (2026-09-18), so the block does not name Cursor there, and "if unsure, stay" holds.
  - **`timeout`**: macOS 27.2.1 has it (its own manual page: from FreeBSD). Apple's published `shell_cmds-329` (April 2026) and
    `shell_cmds-326` have none, so macOS 26 and older probably lack it; not run there. Ubuntu 24.04 and Debian stable have it, exit 124
    (`docker run --rm`). Alpine not run; by the source of BusyBox its `timeout` ends the command by a signal, so qrun would
    say `killed`, not `failed (exit 124)`. `/usr/bin/time` is missing in both Linux images; `bash -c 'time -p CMD'` works there.
- 2026-12-26: checks: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass;
  `scripts/q run -g heavy -- cargo test`: `qrun: task 827 ok (exit 0), waited 9m22s, ran 1m21s`. After it only the README (one note moved) and this log changed.
- 2026-12-26: changes from the review, all made. Block: a subagent leaves its wait only if it runs in the background and is
  woken; "Ended without a result line", because a `run` moved to the background has none yet; queue time counts for the harness's limit;
  how to stay when unsure; `/usr/bin/time` inside the job. README: `qrun wait ID` first where `run` was killed; `AGENTS.md` from
  v2.1.277 and `.claude/CLAUDE.md` ([docs](https://code.claude.com/docs/en/memory#agents-md), read again); Cursor's promise holds for
  Auto-review only ([docs](https://docs.grok.com/build/agents-window/agent/security/run-modes)). Tried: the same loop had `user 0.01` with
  `/usr/bin/time -p qrun run -- ...` and `user 1.22` with `qrun run -- /usr/bin/time -p ...`. The block has 2512 characters.
- 2026-12-26: done, merged. The agent instructions block in the README and the text around it are rewritten to be true in each
  harness; only the README changed. Review: approved with changes, all made. Checks on the branch rebased on main: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run` exit 0; `scripts/q run -g heavy -- cargo test`:
  `qrun: task 830 ok (exit 0), waited 1m29s, ran 1m18s`.
