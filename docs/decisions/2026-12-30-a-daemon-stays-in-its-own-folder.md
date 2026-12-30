# A daemon stays in the folder it was started in, whatever becomes of its path

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | agent |
| Ticket | 2026-12-29-daemon-writes-into-a-folder-that-took-its-place.md |
| Status | to review |

## Decision

1. The daemon makes its folder its working directory and names every file from there (`./state.json`), pueue included. The path without links
   is only used in what people read.
2. No command makes the daemon's folder, or `QRUN_HOME` with the lock file, while a daemon that was started for this path still lives and is known
   (launchd, `/proc`). It waits up to 10 seconds for the end of that daemon or for the folder to come back. Then it exits 125, and the line says where the folder is now, and
   the three ways out: move it back, use it there with `QRUN_HOME`, or end the daemon.
3. A daemon is started with a `QRUN_HOME` without links. On Linux it is also given `QRUN_DAEMON_DIR`, the path of its folder without links, by which
   commands know it in `/proc`: a link that is turned later must not make it the daemon of the other folder. A daemon that works in the folder of a command
   is the daemon of that folder too, also if it was started under another path.
4. A job writes its record by the path that people know. If that is not the daemon's folder any more, it takes `/.vol/DEVICE/INODE` (macOS) or
   `/proc/PID/cwd` of the daemon (Linux). If neither leads there, the job does not run (exit 125), as before.

## Why

- Correctness, priority 1 in [goals](../goals.md): a queue that was saved into another folder ran a job twice, or overwrote another queue.
- pueue saves the queue itself, whenever it likes. A look at the path before each save would need a change in pueue, and the folder could still be
  replaced between the look and the save. A working directory follows the folder itself, so there is nothing to look at and no time in between.
- The daemon had its files in the folder open before as well, so a disk is as busy as it was.

## Alternatives considered

- **Resolve the links once, and go on with that path**: settles the turned link, not the moved folder.
- **End the daemon when its folder is not at its path**: it would end jobs that run, for a move that may be undone a second later.
- **Follow the move and tell launchd or systemd**: a label is made from the path, and every version of qrun has to find the same one.
- **Leave the 10 seconds out**: a daemon that is just ending is waited for in the same place, and nobody can tell the two apart.

## Consequences

- `pueue.yml` in the folder has relative paths. Whoever tries the client of pueue on a private queue has to start it in that folder.
- A daemon of an older qrun still goes by the path. Under it a turned link can lose a queue as before, until it has ended.
- A folder that was copied, not moved, holds a second copy of the queue. A daemon that is started there runs its jobs too.
- A `QRUN_HOME` that is a link to a folder that was moved leads nowhere: `cannot lock .../lock: File exists`, exit 125, as before. Nothing is made.
- macOS: a disk that is detached by force is gone for the daemon also after it is attached again. It ends when it cannot save. Before, it went on by the
  path, but could not be reached and had to be ended by hand, and a job that ended in between kept its own result, where it is `killed (exit 137)` now.
- macOS: the first start in a folder takes about 30 ms longer, from two more looks of two `launchctl print` each: 135 ms in place of 106 ms (debug builds,
  median of 6), and 140 in place of 105 ms in the review (n 12). An ordinary command asks nothing more.
- Updated: [daemon](../features/daemon.md) ("Where the daemon works", "How it is launched", "After an upgrade"),
  [architecture](../architecture.md) ("Two versions at once").
