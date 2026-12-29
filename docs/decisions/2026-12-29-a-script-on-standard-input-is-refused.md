# A `run` or `submit` that is given a whole script on its input is refused

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-a-script-on-standard-input-never-runs.md |
| Status | to review |

## Decision

1. `run` and `submit` queue nothing and end with exit 125 and one line if their standard input is a file with something left to read, or a pipe or a
   socket that holds data and that nobody can write to any more. That is what a here-document, `< file` and `cat file |` leave behind.
2. If a pipe or a socket holds data and its writer is still there, the job is queued as before, and one more line on stderr says that the job does not
   get that input.
3. qrun looks for at most 0.1 s, before it takes the lock or starts a daemon, and takes nothing from the input.

## Why

- `qrun run -- bash -s <<E` ended with `ok (exit 0)` for a script that never ran. A success for work that was not done is what "Must never happen" in
  the [goals](../goals.md) is there to prevent, and correctness is the first priority. After a note alone, `qrun run -- bash -s <<E && deploy` still deploys.
- A refusal can still become "pass the input on" in a later version. A call that works today could not become an error later as easily.
- Point 2, which the ticket did not have: well-known harnesses keep one shell and write each command to its input, with a line behind it that
  prints a mark. That line waits in the input while the command runs. The sample code on Anthropic's page on the bash tool does it, in every language it shows
  (`{command}\necho {sentinel}\n`), and so does LangChain's `ShellToolMiddleware`; Anthropic's computer-use demo does it for a command of several lines. (Read on
  2026-12-29.) To refuse there would break every call. Their writer stays; that of a here-document is gone before the command starts, unless the text
  is larger than the pipe holds (64 KiB on Linux) and the shell is dash.

## Alternatives considered

| Option | For | Against |
|---|---|---|
| a note on stderr for all | breaks no call | `qrun run -- bash -s <<E && deploy` still deploys; a line for each round of a loop |
| **refuse, exit 125, nothing queued** | no wrong success; the line says the cure | also refuses calls where the input was meant for somebody else, see below |
| pass the input on | works as elsewhere | an open pipe without an end, as harnesses give, would hang the job; it eats the rest of a loop's list; the dedupe would have to compare input; a feature |

- **Refuse every pipe with data**, as the ticket had it: see point 2.
- **Refuse files only, and note pipes.** bash 5 and dash make a pipe of a here-document, so on Linux the usual case would get only the note.
- **Compare the input with that of the parent process**, and refuse only if they differ. It would let loops and hooks pass, but
  `timeout 600 qrun run -- bash -s <<E`, or a script that passes its input on to qrun, would be a wrong success again.

## Consequences

- Refused until the call has `</dev/null`, which the line names, although the input was meant for somebody else:
  - `while read f; do qrun run -- test "$f"; done < list`, in each round but the last;
  - a git hook that gets a list on its input, such as `pre-push`, if it has not read it yet;
  - the JSON that an agent such as Claude Code gives to its hooks. An exit code of 125 does not block anything there, so a hook that runs the tests would stop
    testing, with only a notice;
  - a script that is itself given to a shell as a here-document, a file or a pipe (`bash -s < script`, also through `ssh`), if there is more of it after the call.
- Not refused, though the script does not run: `slow | qrun run -- bash -s` if `slow` has not ended when qrun looks. If it has written
  something by then, the line of point 2 says it; if not, nothing does. The same goes for a script larger than the pipe holds, from `cat big |` or a here-document in dash: it gets the second line only.
- A harness as in point 2 gets that line with every call, until the call has `</dev/null`.
- A harness that leaves an empty pipe or socket open costs each `run` and `submit` 0.1 s.
- Updated: [run](../features/run.md) ("Standard input"), [submit and wait](../features/submit-wait.md), [using](../using.md), [architecture](../architecture.md),
  the block for agents.
