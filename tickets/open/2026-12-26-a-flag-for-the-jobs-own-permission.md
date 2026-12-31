---
title: Decide whether a job can ask macOS for a permission in its own name
status: open
milestone: 4. After the release
priority: P2
area: daemon
created: 2026-12-26
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

When a queued job wants to record the screen or watch the keyboard, macOS asks about `qrun`, and your yes then holds for every job of
every agent. You raised this in the review of milestone 2. It can be changed: qrun can start a job so that macOS holds the job's own program
responsible. In trials exit code, output, `cancel` and the clean-up after a crash stayed as they are. No dialog was opened in the trials, so that
the dialog then shows the other name is very likely, but not seen.

Apple does not document the function this needs. Chromium, Homebrew and Apple's debugger LLDB use it too. If it disappears, jobs would be as today.

## Question

Which jobs should ask in their own name?

1. **Only a job that asks for it, by a flag** (recommended), for example `qrun run --own-permissions -- ./record`. macOS would ask about `record`, and
   your yes would hold for `record` only. All other jobs stay as they are, so nothing that works today can break. The price: about 70 lines and tests, and
   whoever queues the job has to know the flag. If a dialog names `qrun`, you answer no and have the job run again with the flag.
2. **Every job.** No flag to know. The price: jobs that read in Documents because you allowed `qrun` to lose that, and each program asks for
   itself. A dialog that nobody answers, at night for example, very likely holds up its queue.
3. **Leave it.** Costs nothing. The README now says to answer no and run such a program outside the queue, where nothing keeps it from
   overlapping with other jobs.

With 1 and 2 alike:

- A program you built yourself is very likely asked about again after every build, unless it is signed with a lasting certificate.
- For a script the name is that of the language, such as `Python`, and a yes holds for other scripts too.
- For a tool that comes with macOS, such as `screencapture`, it can be the shell. That is nearly as broad as `qrun` is today.
- If you have already allowed `qrun` to record the screen, take that back in System Settings, Privacy & Security. Otherwise all other jobs keep it.

## Answer

Option 1: by a flag, built after 0.2.0. (The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the milestone 3 review pack.)

## Acceptance criteria

For option 1 ([decision](../../docs/decisions/2026-12-31-a-job-asks-macos-in-its-own-name-by-a-flag.md)):

- [ ] `run` and `submit` take one flag, off by default. Its name is recorded in a decision, and `--help` says in one line what it does.
- [ ] On macOS a job that is queued with it is its own responsible process: a test asks the system (`responsibility_get_pid_responsible_for_pid`) from inside a job, and gets the job's program with the flag and `qrun` without it.
- [ ] Without the flag nothing changes. With it, exit code, output, `cancel`, the clean-up after the job and after a crash of the daemon are as for any other job, and the job does not inherit an ignored `SIGPIPE`. Each has a test.
- [ ] A call with the flag never attaches to an unfinished job without it, because that one would ask as `qrun`.
- [ ] If macOS does not have the function any more, the job runs as without the flag, and a line on stderr or in the log says so.
- [ ] What the flag does on Linux, where nothing asks, is settled by the decision procedure and written down.
- [ ] A job that waits in the queue while qrun is upgraded still starts.
- [ ] The docs for people (`docs/installing.md`, "Permissions on macOS", and the README if it names the case) and `docs/features/daemon.md` say when to use it, and what "With 1 and 2 alike" above says of scripts, tools of Apple and programs that are built anew.
- [ ] A real dialog has been seen once with the name of the job's program. This needs the human at the screen: if they are not there, the rest is finished and this one item goes to `tickets/needs-input/`.

## Notes

- The finding, with what was tried and the helper's source: `docs/research/2026-12-26-permission-for-the-jobs-own-program.md`.
- If it is built: "To mind when it is built" in the finding. The first try with a real dialog needs you at the screen.
- It touches `src/main.rs`, `src/cmd.rs`, `src/jobs.rs`, `docs/features/daemon.md` ("Starting") and the README.

## Log

- 2026-12-26: filed from the research turn on `2026-12-26-study-permission-for-the-jobs-own-program.md`.
- 2026-12-31: acceptance criteria for option 1 written, after the human's answer.
