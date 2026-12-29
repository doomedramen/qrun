---
title: Delete only qrun's own files when old logs are pruned
status: in-progress
milestone: 3. Released
priority: P1
area: logs
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-pruning-deletes-files-that-qrun-did-not-write
rejections: 0
---

## Problem

Each time a job is collected, `prune_logs` in `src/cmd.rs` deletes every file directly in `$QRUN_HOME/logs` that is older than 7 days, whoever made it. Nothing is printed, and nothing brings the file back.
Whoever points `QRUN_HOME` at a folder that has a `logs/` already, such as a project, loses what is in it. Subfolders stay.

```
mkdir -p proj/logs; echo mine >proj/logs/notes.txt; touch -t 202612010000 proj/logs/notes.txt
QRUN_HOME=$PWD/proj qrun run -- true; ls proj/logs      # notes.txt is gone
```

Two hunters found it independently, 6 of 6, and it was repeated for this ticket. `docs/features/log.md`, "Pruning", speaks only of the saved log and its result. `docs/using.md` calls `QRUN_HOME` "one directory for everything" and recommends it.

P1, although no job is harmed: it destroys a user's files for good, the setting is one that the docs suggest, and the repair is small.

## Acceptance criteria

- [ ] Only names that qrun gives are deleted: `YYYYMMDD-HHMMSS.UUUUUUZ-ID` with `log`, `json` or `part`, and the older form of the name if a decision still wants that pruned (look for it in `docs/decisions/`).
- [ ] A test with old files of other names (`notes.txt`, `server-2026-01.log`, `fooZ-7.log`) finds them unchanged after a job, and an old log, result and `.part` of qrun gone. It fails without the change.
- [ ] `saved_files` in `src/cmd.rs`, which takes any name that ends in `Z-NUMBER`, uses the same rule, so that a foreign file neither raises the next id nor is taken for a log.
- [ ] `docs/features/log.md`, "Pruning", says it.

## Notes

- Same file as `2026-12-29-a-full-disk-hides-the-result-of-a-job.md` (`src/cmd.rs`), other functions.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
