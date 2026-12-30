---
title: On macOS a daemon that was started while nobody was logged in stays outside the login session, so jobs cannot use the keychain
status: in-progress
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-30
raised-by: human
owner: loop-implementer
branch: 2026-12-30-a-daemon-stays-outside-the-login-session
rejections: 1
---

## Problem

Reported as [issue 1](https://github.com/doomedramen/qrun/issues/1): a queued `git push` with `credential.helper = osxkeychain` failed with `failed to get: -25308` (`errSecInteractionNotAllowed`), and the same command worked in a terminal.

The cause, seen on the machine of the report on 2026-12-30:

- The login session ended at 11:35 and a new one began in the same minute. The service has run since then in the domain `user/UID`; `launchctl print gui/UID/LABEL` does not find it, although somebody is logged in.
- In a job, `launchctl managername` prints `Background`; in a terminal it prints `Aqua`. `security show-keychain-info` in a job: "User interaction is not allowed".
- `src/launch.rs` takes `user/UID` when `gui/UID` does not exist. That is so for a moment at each logout and login, and always for a daemon first used over ssh. Any command in that moment (an agent that goes on, a `wait` that starts the daemon again)
  starts the daemon there, and nothing brings it back: it stays until it is stopped or the machine shuts down.

So every job of every project runs without the keychain, dialogs and other things of the login session, for days, and no line says so.

## Acceptance criteria

- [ ] When somebody is logged in graphically and the daemon runs in `user/UID`, it gets into `gui/UID` without losing a job, running or queued, and without two jobs of a group overlapping: for instance the next command that finds it with nothing running starts it anew there.
      As long as that is not possible, `run` and `submit` say in one line that jobs have no access to the login session (the keychain), and what to do. A `run` that needs none of it is not refused.
- [ ] A daemon that is started while the session ends or begins is either started in the right domain or corrected by the rule above.
- [ ] A user who works over ssh only, with nobody logged in, sees no new line and no change.
- [ ] `docs/features/daemon.md` describes it, `docs/installing.md` or `docs/using.md` says in a sentence what a job can reach of the login session, and a decision record holds the choice.
- [ ] Tests that need no logout: the choice as a function of what launchctl reports, and an integration test with a daemon put into `user/UID` on purpose, if a test may do that safely.

## Notes

- Nobody may be logged out for a trial. A daemon can be put into `user/UID` with a `QRUN_HOME` of its own and its own plist.
- The real daemon of the machine is in this state now and is not to be touched.

## Log

- 2026-12-30: filed from the issue on GitHub; the domain of the running daemon and the session of a job looked up as described above.
