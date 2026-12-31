# A daemon outside the login session ends as soon as it has no job, and no command stops it

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | agent |
| Ticket | 2026-12-30-a-daemon-stays-outside-the-login-session.md |
| Status | to review |

## Decision

On macOS. The daemon is outside when `launchctl managername` says `Background` in it, and the user is logged in graphically when launchd has the domain `gui/UID`.

1. A daemon that is outside while the user is logged in ends itself at the second look that finds it without an unfinished task, so 10 to 20 seconds after the
   last one, in place of 10 minutes. It ends in the same way as any idle daemon: with the lock held that whoever queues a job needs. The next command starts one
   inside, as it always did when `gui/UID` was there.
2. Until then `run` and `submit` print one line that names the cause and the way out. They queue the job all the same.
3. If launchd does not take the definition in `gui/UID` (the caller is in a sandbox, or the session is only just beginning), the one that is still loaded in
   `user/UID` is started again, if the definition was made by the same path of qrun; otherwise the command ends with exit 125 until one outside a sandbox
   has run. Point 1 then holds for that daemon too.
4. The daemon notes at its start in the file `session` whether it is outside, with its process id. Only if there is no such note, as from an older qrun, a
   command asks launchd.

## Why

- Correctness, priority 1 in [goals](../goals.md): [no command ever stops a daemon](2026-12-24-daemon-ends-itself-when-idle.md). This keeps to that, and takes the way that
  an upgrade takes. So there is no new way to lose a job, change an id or let two jobs of a group overlap.
- A daemon with queued jobs has one running too, or gets one at once, so there is no moment to move with only queued ones.
- Two looks and not one: whoever waited for the last job then has its result before the daemon goes. The time counts from the first look that finds no
  unfinished task, not from the last one that found one: a job that spans a look can have ended just before the next.
- The note: a command asks nothing of launchd in the usual case. One question takes 3 to 10 ms, as long as a whole `submit`.

## Alternatives considered

- **The next command stops the idle daemon and starts it inside**: up to 20 seconds sooner, and it works with the daemon of an older qrun. But then a command signals a
  daemon that others use.
- **Move while jobs are queued, with the group paused**: a running job would still be in the way, and the queue is resumed by any command.
- **A definition that names the session** (`LimitLoadToSessionType` with one of the two): the file would say where it is loaded. But after an upgrade a
  caller in a sandbox could not start the daemon, because launchd does not let it load a new definition.
- **Refuse the job**: most jobs need nothing of the login session.
- **A line in `status` too**: it is not about the queue, and the watch would repeat it.

## Consequences

- On a machine whose queue is never empty for 20 seconds the daemon stays outside, and the line is printed each time.
- The daemon of an older qrun stays for its 10 minutes. The line then says so.
- Where all callers are in a sandbox, the daemon is started again, outside, after each pause of 20 seconds, with the condition of point 3.
- Costs, release builds, medians of 10: `submit` 6.7 ms before and after, `run` 546 ms before and 547 ms after. Outside the session `submit` takes 9 ms in place of 6, also for a user who
  works over SSH only. A start takes up to 12 ms longer (59.8 and 68.9 ms before, 71.3 and 78.4 ms after).
- Updated: [daemon](../features/daemon.md) ("Starting", "How it is launched"), [installing](../installing.md), [architecture](../architecture.md).
