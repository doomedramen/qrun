---
title: Study whether a job on macOS can be responsible for itself, so that a permission goes to its own program
status: done
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-26
raised-by: human
owner: unassigned
branch:
rejections: 0
---

## Problem

A queued job that wants to record the screen or watch the keyboard makes macOS ask for `qrun`, not for the program that needs it. The
human met this on 2026-12-26: it takes "giving blanket permissions to 'qrun' (not the thing that is running via qrun". Once
given, the permission holds for every job of every caller.

The cause is known from the folders: macOS holds the daemon responsible for each job
(`docs/research/2026-12-24-macos-protected-folders.md`). That finding did not look for a way to make the job's own program responsible.

This ticket is a study with a recommendation. No code is merged for it.

## Acceptance criteria

- [x] A finding in `docs/research/`, listed in its `README.md`, answers: can a job on macOS be made responsible for itself, so that the
      prompt names the program that wants the permission? It says what was tried, what was read and where, and what is only likely.
- [x] `responsibility_spawnattrs_setdisclaim`: what it does, on which macOS versions, who uses it (terminals and editors are said to;
      name the source file of each, or say that it was not found), and what happens where it is missing.
- [x] What counts as the program when qrun runs the command through `sh -c`: the shell, or what the shell starts? Shown for a plain
      command, for a script and for `cd DIR && CMD`.
- [x] Where it could go: in pueue's way of starting a task, or in a small helper of qrun between the two. For each: how much code,
      and what it does to the exit code, the output, `cancel`, the end of a finished job's processes and the records after a crash.
- [x] Whether starting an app bundle with `open -W` avoids the problem today, and what is lost by it: exit code, output, `cancel`.
- [x] What jobs would lose that rely today on a permission given to `qrun`, such as reading in Documents, and whether programs that are
      rebuilt all the time (tests, benchmarks) would then be asked about again and again.
- [x] The README and `docs/features/daemon.md` ("Starting") say what holds in the meantime about screen recording, input monitoring and
      accessibility: who is asked about, for whom the permission then holds, and what to do instead. Only what the finding supports.
- [x] The recommendation goes to the human as a ticket in `tickets/needs-input/`, with the options and what each costs, if it is to
      build something or if it changes who gets a permission. If it is to leave things as they are, the finding says why.

## Notes

- **No trial may open a dialog on the human's screen or change a privacy setting.** So no trial touches the screen, the
  keyboard, accessibility or a protected folder. Which process is responsible can be asked without any of that: the finding on
  folders did it with `responsibility_get_pid_responsible_for_pid`, in a small C program.
- A trial gets a `QRUN_HOME` and a daemon of its own (`.loop/local.md`).
- The command of a job is started at the end of `shell_command` in `src/jobs.rs`, with `exec /bin/sh -c "$1"`.
- To check, not known: whether `posix_spawn` with `POSIX_SPAWN_SETEXEC` (`man posix_spawnattr_setflags`) together with the function
  above lets a helper replace itself and keep the process id, on which `cancel` and the records depend.
- Not the same question: `2026-12-24-refuse-sandboxed-callers-or-not.md` is about callers inside an agent's sandbox.
- Order of priorities: correctness first, "a thin layer over pueue" third (`docs/goals.md`).

## Log

- 2026-12-26: filed from the human's words on question 2 of the review pack of milestone 2.
- 2026-12-26 (research turn): closed, all criteria met. The finding is `docs/research/2026-12-26-permission-for-the-jobs-own-program.md`, the
  question to the human `tickets/needs-input/2026-12-26-a-flag-for-the-jobs-own-permission.md`: a flag for the job that needs it (recommended), every job, or
  nothing. Tried on macOS 27.2.1 with a helper in C and a private daemon: `qrun run -- sh -c "exec HELPER /bin/sh -c 'RESP'"` names `RESP` as responsible,
  without the helper it is `qrun`. The process id and the start time stay, and `cancel`, exit 7, a background process and a daemon killed with SIGKILL came out as without it.
  `open -W` was read about, not tried: an app that does not start can open a dialog. No trial asked for a permission. Nothing in `src/` was changed.
