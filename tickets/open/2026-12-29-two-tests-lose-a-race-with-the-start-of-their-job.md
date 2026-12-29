---
title: Two tests fail when their job is quicker or slower than they expect
status: open
milestone: 3. Released
priority: P3
area: tests
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

Seen on macOS, the first one once and the second one in two full suites of two, at a load of 100 to 280, on a branch that touches neither the start of a job nor its output
(`2026-12-29-a-slow-start-of-any-program-silences-the-daemon`):

- `a_job_keeps_its_project_when_the_folder_is_gone`: `status` showed no job at all. The test deletes the folder of its two jobs right after
  `submit`. Likely: they had not started by then, so they failed. Not checked.
- `no_code_in_a_name_or_a_command_reaches_the_terminal`: the job is `sleep 60` with a second argument, which macOS refuses at once
  (`sleep: invalid time interval`, exit 1). If it runs before the test has cancelled it, its message, with the codes that the job itself has written, is
  in what `wait` prints, and the test takes that for qrun's own text. Eight copies at once at a load of 280: 1 of 24 passed, on this branch and on two others.

## Acceptance criteria

- [ ] The first test deletes the folder only when the first job runs, and does not need the second one to start without it.
- [ ] The second test has a job that takes any argument and goes on until it is cancelled, on both systems.
- [ ] Neither depends on load.

## Log

- 2026-12-29: filed by the implementer of the ticket above.
