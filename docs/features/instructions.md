# instructions

`qrun instructions`

Prints the block of Markdown that teaches an AI agent to use qrun, to add to a project's `AGENTS.md`:

```sh
(echo; qrun instructions) >> AGENTS.md
```

## Behaviour

- It prints the block on stdout and nothing else, from its heading `## Heavy jobs: use qrun` to its last line, which ends
  with a newline. Nothing on stderr, exit 0. It takes no options.
- It has nothing to do with a queue: it needs no daemon and starts none, reads no config file, and creates no file or folder. So it
  also works inside a sandbox, with a `QRUN_HOME` that cannot be written to and with a broken config file. The line about a `HOME`
  of another user ([daemon](daemon.md), "Starting") is left out.
- A reader that closes early, and output that cannot be written, are treated as for every command
  ([exit codes](../architecture.md#exit-codes)).
- The block is the same for every harness. What differs from one to another is said inside it.

## The text

`src/instructions.md` holds it, and it is built into the program. The README shows the same text under "What the agents are told". Change both
together: a test names the first line that differs.

## After an upgrade

The block of a new version can differ from the one that a project has. qrun does not look for an older block and writes into no file by
itself, so whoever upgrades replaces the old section. Added below it, the new one would stand beside rules that contradict it. [Agents and sandboxes](../agents.md#the-block-in-agentsmd)
says how to replace it.

`>>` adds to the file as it is. Without the `echo`, the heading would land on the last line of `AGENTS.md` if that has no newline at its end.

## Works when

The tests are in `tests/integration.rs` if no other file is named.

"Behaviour": `instructions_need_no_queue_and_no_config`, `instructions_leave_out_the_line_about_another_home`,
`the_other_commands_say_nothing_when_stdout_is_closed`, `output_that_cannot_be_written_is_one_line`.

"The text", in `tests/docs.rs`: `the_readme_shows_the_instructions_that_qrun_prints`, `the_first_line_that_differs_is_named`.

"After an upgrade" is advice, and states nothing that qrun does.
