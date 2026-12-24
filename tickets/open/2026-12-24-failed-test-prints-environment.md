---
title: Do not print the whole environment when a test fails
status: open
milestone: 2. Hardened
priority: P3
area: tests
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`a_job_does_not_notice_that_it_is_recorded` in `tests/integration.rs` compares two texts that hold the
output of `env | sort`, with `assert_eq!`. When it fails, it prints the whole environment of whoever ran
the tests, twice. That can hold access tokens, and the log of a CI run on a public repository can be read
by anybody. It also hides the one line that differs. Noticed while the test was made to fail for
`2026-12-24-mac-test-red-on-github.md`.

## Acceptance criteria

- [ ] When the test fails, it shows the lines that differ, and of a variable of the environment only the
      name, never the value.
- [ ] It still fails for an extra open file, an extra or changed variable, and a changed command line.
      The log shows each.

## Log

- 2026-12-24: filed.
