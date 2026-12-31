# A full pipe on standard input is no reason to refuse a `run` or `submit`

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | agent |
| Ticket | 2026-12-29-a-script-larger-than-the-pipe-still-ends-ok.md |
| Status | to review |

## Decision

[The decision on a script on standard input](2026-12-29-a-script-on-standard-input-is-refused.md) stays as it is, also for a pipe that is full: with a living
writer the job is queued, and the line on stderr says that it does not get the input. So `cat big | qrun run -- bash -s` can still end with exit 0 for a script
that never ran.

## Why

- A harness that keeps one shell writes a whole call at once. The sample code on Anthropic's page on the bash tool does it in every language, and so do
  Anthropic's computer-use demo and LangChain's `ShellToolMiddleware` (read again on 2026-12-30). If the call is `qrun run -- make` and then `cat >file <<'E'` with a long text,
  which is how agents write files, the pipe is full when qrun looks.
- The two cannot be told apart by what waits. With 220 KB, on macOS there were 65536 bytes for `cat big |`, for a here-document in dash and for such a call in bash and in dash. On
  Linux it was 65536 of 65536 for all but the call in bash, with 65494. The writer was there each time.
- A refusal would break calls that are right, for a fault that few meet and that a line already names.

## Alternatives considered

- **Refuse only if no other process has the pipe open for reading.** The shell of a harness has it open, and in `cat big | qrun run` only qrun has. But a harness that
  starts one `sh -c 'qrun run -- make'` for each call, writes something to its input and leaves it open looks like `cat big |` too, because the shell becomes qrun. And a
  shell of another user, or outside of a sandbox or container, cannot be seen, so its calls would be refused. That is still a guess, and a search through all processes.
- **Wait whether the writer goes on or goes away.** Nobody reads, so it does neither, and each call of such a harness would wait.
- **Read the input** to see how it ends: it takes from the shell the lines that come next.
- **Refuse by the command**: a shell without a script or with `-s` does nothing without input, so with data waiting it could be refused also while the writer
  lives. It does not see through `timeout 600 bash -s`. Not built here; it has a ticket of its own.

## Consequences

- `a_shell_that_is_fed_more_than_a_pipe_holds_can_queue` in `tests/integration.rs` fails if a full pipe is refused.
- Updated: [run](../features/run.md) ("Standard input"), [using](../using.md).
