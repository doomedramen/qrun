# A log that cannot be saved hides no result: `run` and `wait` end with the job's own exit code

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-a-full-disk-hides-the-result-of-a-job.md |
| Status | to review |

## Decision

1. **The exit code.** If the log or the result of a job that has ended cannot be saved, `run` and `wait` print the report
   as always, from the daemon's own file, and end with the job's own exit code. One line on stderr, before the
   report, says that the job has run and how it ended, why the log is not saved, where the output is, and what `qrun wait ID` does
   later. The task stays in the daemon. Before, they printed one line and ended with 125.
2. **`log` and `cancel`** print that same line and still end with 125.
3. **No second copy.** The output of a finished job becomes the saved log without a copy:
   - on macOS as a clone (`fclonefileat`);
   - on Linux the file is moved, if nobody has it open for writing. The system says so: it gives a read lease
     (`fcntl`, `F_SETLEASE`) only for such a file.

   Where that cannot be done it is copied, as before. The saved log gets the time and the mode of a new file.
4. **The way out** when the output itself filled the disk: delete the file that the line names. `qrun wait ID` still gives the result
   then. When the disk is so full that no daemon can start, its line (exit 2) names the folder with the outputs. qrun deletes nothing by itself.
5. **"This is a bug"** is replaced only for pueue's two texts that say that the queue file could not be written.

## Why

- 1: "Wrong exit code" in [goals](../goals.md), "Must never happen": non-zero for a job that passed. Correctness is priority 1, and
  the code is known here. The docs did say 125 for this case, but they say too that 125 is an error of qrun or a
  job without a code of its own ([architecture](../architecture.md), "Exit codes"), and that a log that cannot be read, or a
  report that cannot be printed, changes no exit code. This is the same kind of failure. An agent that reads 125 runs the
  job again, which is a doubled job.
- 2: whoever calls `log` asks for the saved log, and there is none. The exit code of these two was never that of the job.
- 3, clone or move: a clone shares the blocks and not the later changes. ext4 has none. A moved file is the same file, so what a
  detached process prints later would show up in the saved log. Without a writer nobody can do that.
- 3, a moved file and a qrun that is killed: the move is one step from one name to the other. If the result is not saved
  after it, the task is still in the daemon, its own file is gone and the log is there. That state was known already (a daemon that
  could not save a removal), and the next `wait` takes the log that is there. Everything happens under the lock, so a second `wait`
  comes before or after. The daemon has closed the file by then and opens it only by its name, to delete it.
- 3, the time: pruning goes by it, and a job can print its last line more than a week before it is collected.
- 4: emptying the file (`: >FILE`) looks safer, but on a full APFS image of 20 MB the file then had 0 bytes and kept its 7 MB of
  blocks, 3 of 3 times, also after 40 seconds. Deleting it freed them at once.
- 5: any other failure to save, such as a queue that cannot be turned into text, may be a real bug and keeps its words.

## Alternatives considered

- **Still 125, with a better line.** An agent or a script that looks only at the code still takes a job that passed for one that failed.
- **A hard link.** The same file: later output shows up in it, and the daemon empties a file when it gives the number again.
- **Move on macOS too.** Nothing as simple as a lease says there whether somebody writes. APFS has clones, and is what macOS itself runs on.
- **Copy first, and move only when there is no room.** The copy would fill the disk to its end for a moment, and pueue ends the daemon with
  every running job if it cannot save its queue then.
- **`std::fs::copy`.** It clones on APFS, but copies to the end of a file that may still grow.
- **Have qrun delete the output to make room.** It would lose something that nobody has read.

## Consequences

- A `wait` prints the same report and line again until the log can be saved.
- If another process collects the job in the moment between the line and the report, the report says that the file cannot be
  read. The result line and the exit code are right all the same.
- Where neither works, on HFS+ or if `logs/` is on another file system, collecting still needs room for a copy. The same holds on
  Linux while something that the job has detached has the output open, unless the file system can share blocks (btrfs, XFS).
- Updated: [daemon](../features/daemon.md), [log](../features/log.md), [run](../features/run.md), [submit and wait](../features/submit-wait.md),
  [cancel](../features/cancel.md), [architecture](../architecture.md), [using](../using.md).
