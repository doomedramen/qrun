# A watch names a daemon that runs and cannot be reached, and looks for it at most every 10 seconds

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-27-watch-calls-a-lost-daemon-an-empty-queue.md |
| Status | to review |

## Decision

1. When nothing listens on the daemon's socket, `status --watch` looks for the daemon's process as a command does before it starts one:
   launchd knows it on macOS, `/proc` on Linux. If there is one, the watch shows
   `qrun: the daemon runs (process 123), but cannot be reached; see qrun status`, at once.
2. An answer counts for 10 seconds, or until that process has ended or a daemon has answered in between.
3. The directory does not have to exist. The part of its path that is left is followed, and on Linux that is also what the daemon has to see.

This adds a case to point 3 of [how a watch draws](2026-12-27-how-a-watch-draws-and-what-it-says.md). The line without any daemon stays.

## Why

1. `status` never says that the queue is empty when it cannot know ([status](../features/status.md), "Errors"). Its own line does not fit into a window,
   where a long line is cut: the `kill` at its end would be lost. A line without a `kill` may also stand there at once,
   while a daemon starts or ends. `status` gives that advice only after 10 seconds.
2. A watch can stay open all day without a daemon. On macOS each search starts `launchctl` twice, and one start took about 80 to 130 ms on a busy Mac.
   Whether a known process still lives costs one system call, so the end of the daemon is seen with the next drawing.
3. The watch writes nothing, so it cannot make the directory, as `status` does before it looks.

No thread, although a `launchctl` that hangs then holds up the drawing: least code ([goals](../goals.md), priority 3); Ctrl-C still ends the watch.

## Alternatives considered

- **The whole line of `status`, over several rows**: more code, and it does not fit into a low window.
- **`daemon.lock`**: it is gone with the directory, and to try it takes it for a moment.
- **A search with each drawing**: two new processes every second on macOS.
- **The process id from the connection while the daemon still answers**: a watch that begins later has none.

## Consequences

- A daemon that is started and lost between two drawings is called an empty queue for up to 10 seconds.
- What is not found on Linux is still called an empty queue: a daemon in another container, for example ([daemon](../features/daemon.md), "How it is launched").
- Updated: [status](../features/status.md), [architecture](../architecture.md).
