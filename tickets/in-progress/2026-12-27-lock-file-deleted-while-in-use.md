---
title: Keep two commands apart also when the lock file is deleted while one of them uses it
status: in-progress
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-lock-file-deleted-while-in-use
rejections: 0
---

## Problem

The lock that keeps commands apart is `~/.cache/qrun/lock`. If the cache is cleared while a command holds the lock or waits for it, the next command makes a
new file and locks that. Both then queue at once: the same command runs twice, or two jobs get the same id, and one `run` says `task 74 is
gone`, exit 125, although its job ran. `docs/architecture.md` ("Task identity") promises that an id never comes to mean another task, also after the cache was
cleared. `lock` in `src/daemon.rs` does not check that the file it has locked is still the one at the path.

To see it, with a `QRUN_HOME` of your own and its daemon running:

1. `kill -STOP` the daemon (its id is in `daemon/pueue.pid`).
2. `qrun submit -- sh -c 'echo x >>/tmp/n' &`, and 0.3 s later `rm "$QRUN_HOME/lock"`.
3. The same `submit` again, in the background; `kill -CONT` the daemon within 4 s.

`/tmp/n` has two lines: 5 of 5 rounds, and 0 of 5 without the `rm`. With two different commands both got the same id in 8 of 25 rounds.

P3 because the lock is normally held for a fraction of a second, so a cleared cache hardly ever meets it. If it is to be done, then best before the first
release: later an older and a newer qrun have to agree on the lock.

## Acceptance criteria

- [ ] The steps above give one job, and two different commands get two ids, both for a command that waits for the lock when the file is deleted and for one that
      holds it.
- [ ] A test shows both cases and fails without the change.
- [ ] A daemon that ends itself when idle still keeps commands out (`a_daemon_that_ends_itself_keeps_the_commands_out`).
- [ ] An installed qrun from before the change and the new one still keep each other out ("Two versions at once" in `docs/architecture.md`), or the log says why
      this is no longer needed before the first release.
- [ ] The docs that name the lock file say what is true after it.

## Notes

- `docs/research/2026-12-27-where-two-jobs-still-overlap.md`, part 2.
- To look at the file again once it is locked, and to open it anew if the path names another one, covers only the command that waits. For the one that
  holds it, the lock has to lie where no cache is cleared, such as the daemon's directory. Not tried.
- `identity` in `src/daemon.rs` compares two files already.
- The release does not have to wait for this. Afterwards a lock in another place is still possible if a newer command takes the old lock too, always in the same order: 0.2.0 knows only
  `lock` in the cache (`docs/research/2026-12-27-what-0-2-0-fixes-for-good.md`, part 4). Not tried.

## Log

- 2026-12-27: filed by the research turn on races and identity.
- 2026-12-27: note on a change after the release added by the research turn on the pueue boundary.
