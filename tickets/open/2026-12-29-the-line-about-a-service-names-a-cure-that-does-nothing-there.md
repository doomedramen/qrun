---
title: In a service that hides /run/user, the line about the daemon names a cure that does nothing there
status: open
milestone: 4. After the release
priority: P3
area: daemon
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

When a detached daemon is started in a system service, one line on stderr names the service and what keeps the next daemon out of it (`cure` in
`src/launch.rs`). Two faults, both found in the review of `2026-12-29-daemon-of-a-system-service-dies-with-it.md`:

1. `ProtectHome=yes` and `ProtectHome=tmpfs` hide `/run/user` from the service. The line still says `set XDG_RUNTIME_DIR=/run/user/UID in the
   service`, which alone does nothing there. With the variable set and lingering enabled it says that the user manager `does not answer`, although it runs and only its folder cannot be
   seen. What works: `ProtectHome=tmpfs` together with `BindPaths=/run/user/UID` (with `ProtectHome=yes` that did not work), or `qrun run`.
2. If neither the user manager nor the system's own systemd answers, the start takes 20.7 to 20.9 s instead of about 10 s, and the line is missing: `user_manager` and
   `ends_with_the_service` each have 10 s of their own (`SYSTEMD_LIMIT`). The job ran.

## Acceptance criteria

- [ ] Where `/run/user/UID` cannot be seen from the service, the line neither offers the variable alone nor says `does not answer`. It names what works there, or no cure.
- [ ] All questions to systemd in one start of the daemon together get 10 seconds, as the decision
      `docs/decisions/2026-12-29-a-user-manager-nobody-named-counts-only-with-linger.md` says.
- [ ] A test for the choice of the line, and `docs/features/daemon.md` ("How it is launched") and `docs/installing.md` ("Linux and containers") match it.

## Notes

- To try `ProtectHome` on the machine `qrun-linux`, see the last lines of `.loop/local.md`: a drop-in there turns it off.

## Log

- 2026-12-29: filed from the second review of `2026-12-29-daemon-of-a-system-service-dies-with-it.md`.
