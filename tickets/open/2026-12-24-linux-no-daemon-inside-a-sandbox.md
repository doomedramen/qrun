---
title: Never start the daemon inside an agent's sandbox on Linux
status: open
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-daemon-reduced-priority.md
---

## Problem

`docs/features/daemon.md` ("How it is launched"): on Linux, when no systemd user manager
answers, the daemon starts as a detached background process. The Linux sandboxes of Claude
Code and Codex run each command in a PID namespace of its own (`bwrap --unshare-pid
--die-with-parent`). When the command ends, the kernel kills everything in that namespace,
detached or not. A daemon started there dies with all its jobs, also those that other
agents queued. That is a lost job (`docs/goals.md`, "Must never happen"). On macOS the doc
already forbids this fallback.

By default the sandbox stops qrun earlier, because its folder is not writable. The case
needs a sandbox where the folder, or a `QRUN_HOME` inside the project, is writable and Unix
sockets are allowed. This was read in the source of both sandboxes and not run.

## Acceptance criteria

- [ ] First, shown on Linux: `qrun submit` as the whole command of a `bwrap --unshare-pid
      --die-with-parent` with a writable `QRUN_HOME` and no systemd. The log says what
      happened to the daemon and the job. If they survive, the ticket closes with that.
- [ ] Otherwise qrun does not start a detached daemon there. It prints one line that says it
      is inside a sandbox and has to be allowed to run outside it, exit 2.
- [ ] In an ordinary container without systemd the detached daemon still starts, and a job
      submitted by one `docker exec` finishes after that command has ended.
- [ ] How qrun tells the two apart is written in `docs/features/daemon.md`, and is
      unit-tested. Candidates: the variables `SANDBOX_RUNTIME`, `CODEX_SANDBOX`,
      `CODEX_SANDBOX_NETWORK_DISABLED` and `CURSOR_SANDBOX`, or the parent of the process.

## Notes

- `docs/research/2026-12-24-agent-sandboxes.md`.
- Related: `2026-12-24-say-when-a-sandbox-blocks-qrun.md` has the wording for a blocked
  socket. Use the same line if it fits.

## Log

- 2026-12-24: filed from the research turn on agent sandboxes.
