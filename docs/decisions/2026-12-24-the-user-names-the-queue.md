# Without `QRUN_HOME`, the user names the queue, not `HOME`

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-another-home-is-another-queue.md |
| Status | accepted; "a lookup that fails" in the second point is overturned for the static build by 2026-12-27-the-static-build-asks-getent.md: such a command ends with exit 2 |

## Decision

- qrun takes the home folder of its queue from the user database (`getpwuid` of the real user id). This goes
  for the daemon's files, the lock, the saved logs and results, and the config file.
- `HOME` counts only where the database gives no folder: no entry, a lookup that fails, a path that is not
  absolute, a folder that does not exist, or one that the user neither owns nor may write to. The user's own folder
  counts also when it may not be read or written, and so does one that qrun may not look at.
- A command whose `HOME` is the home folder of another user (its owner's folder in the user database), and not
  the folder of its queue, says in one line on stderr that it uses another queue and that jobs can overlap. That is root
  under a `sudo` that keeps `HOME`. Every command says it, because `status` and `wait` look into the other queue too.
- `QRUN_HOME` and `QRUN_CONFIG` work as before. `QRUN_HOME` is the way to a queue of one's own.
- The daemon gets the same folder as its `HOME`. A job keeps the `HOME` of the command that queued it.
- `~` in the table of `status` stays the caller's `HOME`, because the caller's shell reads it that way.

## Why

Priority 1 in [goals](../goals.md), correctness: jobs in one group never overlap beyond its limit. Two
commands with different `HOME`s had two daemons, each with a `heavy` of its own, and nothing said so
([finding](../research/2026-12-24-what-names-the-queue.md)).

- The lock and the results go with the daemon: the lock keeps its commands apart, and `wait` and `log` look
  there for the tasks it had.
- The config goes with it too. Each `run` sets the limit of its group from the file ("the config wins"), so a
  command with another `HOME` would set a limit of 2 back to 1, or raise one of 1.

## Alternatives considered

- Go on by `HOME` and print a note where the two differ: the jobs overlap all the same.
- Fall back to `HOME` where the user's folder cannot be written to: a sandbox that opens only its own `HOME`
  would silently get a second queue again. It gets one line and exit 2, and can set `QRUN_HOME`.
- An entry without a usable folder as an error: qrun worked for such users with a `HOME`. `nobody` has
  `/nonexistent` on Linux and `/var/empty`, which belongs to root, on macOS. Others have `/` or `/dev`. Two commands
  of such a user with two `HOME`s still have two queues, and nothing says so: there is no folder to share.
- `HOME` for every folder that the user does not own: some containers run as a user who may write to a home
  folder of somebody else. Those would get a second queue with every other `HOME`.
- Root in the queue of the user whose `HOME` it kept, as before this change. Tried with real `sudo`: if the user's
  daemon runs, root's job runs as the user, not as root, and leaves files of root in the user's folder, after which
  the user's own `run` can fail (`cannot write ... Permission denied`, exit 125; in 2 of 4 trials, where root's
  command was the first to create `logs/` or `last-id`). If root comes first, the
  user's next command cannot lock the queue (exit 2).
- Only the daemon's files by the user, the config and the logs by `HOME`: see "Why".

## Consequences

- Where `HOME` is the folder in the user database, nothing changes: same folder, same launchd label, same queue.
- Whoever set `HOME` to keep a trial apart now lands in the real queue, and has to set `QRUN_HOME`.
- A queue that lived under another `HOME` is not moved. Its daemon finishes the jobs it holds, a `run` or
  `wait` of the old qrun that waits there still reports, and the daemon ends once it has been idle for 10
  minutes. The new qrun does not see it: `status`, `wait ID`, `log ID` and `cancel ID` do not find its tasks, and
  a job queued there can overlap with one in the real queue until it is done. Its logs stay in
  `.cache/qrun/logs/` under that `HOME`, where nothing prunes them any more. If its daemon was
  stopped with jobs in the queue, only an older qrun with that `HOME` starts them again.
- An older qrun beside a new one still goes by `HOME`, so with another `HOME` it still has its own queue.
- Two users have two queues, as before. That now holds for `sudo` too where it keeps `HOME`: a job of root can overlap
  with one of the user, where before it waited behind it if the user's daemon ran. This is a loss against
  "Must never happen" in [goals](../goals.md), so it is said each time. Root leaves no files in the user's folder.
  `qrun run -- sudo CMD` waits in the user's line. Tried in a container with `sudo` and `env_keep += "HOME"`.
- A home folder that may not be entered (parent with mode 700) is exit 2, and needs `QRUN_HOME` and `QRUN_CONFIG`. Before,
  a writable `HOME` was enough there. qrun cannot tell this from a sandbox that hides the user's own folder.
- Two more cases are now `cannot lock ...`, exit 2, and `QRUN_HOME` avoids both:
  - qrun under `fakeroot`, which makes it look like root: it goes to `/root`, where it may not write. Before,
    it went by `HOME`, exit 0.
  - A second account whose home folder in the user database is a world-writable one that it shares, such as `/tmp`, also
    with a `HOME` of its own: the files of the queue there belong to the account that came first.
- A macOS sandbox can hide the user database (tried: `sandbox-exec` without `mach-lookup` finds no entry).
  qrun then goes by `HOME`, which for most callers is the same folder. (Concluded; qrun itself was not run in such a sandbox.)
- Not tried: system accounts and `sudo` on macOS, and services of systemd.
- Updated: [daemon](../features/daemon.md), [groups](../features/groups.md),
  [architecture](../architecture.md), the README.
