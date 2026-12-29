---
title: Keep the pipe of the input test from the programs that other tests start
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

`a_pipe_is_whole_only_once_its_writer_is_gone` in `src/input.rs` failed once on macOS, in a full suite on a busy machine (load about 200):

```
thread 'input::tests::a_pipe_is_whole_only_once_its_writer_is_gone' panicked at src/input.rs:103:9:
assertion `left == right` failed
  left: Fed
 right: Whole
```

The test drops the only writer and looks at once. Likely cause, by reading only: on macOS Rust makes a pipe first and marks it close-on-exec after that
(the comment at `own_files_only` in `tests/integration.rs`), so a program that another unit test starts in between holds the writer too, until it ends.

## Acceptance criteria

- [ ] The cause is shown, for example by a program that is started between the two calls.
- [ ] The test does not depend on what other tests start at that moment, and still fails if the look takes a pipe with a writer for whole.

## Log

- 2026-12-29: seen once in the full suite of `2026-12-29-a-full-disk-hides-the-result-of-a-job.md`, which does not touch `src/input.rs`.
