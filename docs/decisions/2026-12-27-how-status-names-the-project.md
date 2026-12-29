# `status` has a column `PROJECT`, found when the job is queued, and `DIR` is the place in that project

| Field | Value |
|---|---|
| Date | 2026-12-27 |
| Made by | agent |
| Ticket | 2026-12-27-status-names-the-project.md |
| Status | to review |

## Decision

The human asked for the name of the repository in the list of tasks. These are the details ([status](../features/status.md), "Table" and
"The project"):

1. **A column of its own**, `PROJECT`, before `DIR`. `-` outside a repository.
2. **`DIR` is the place in the project**: `.` for its own folder, `./src` below it, `fix-login` or `fix-login/src` for a linked worktree, wherever
   that lies. A worktree that has the name of the project is shown with the folder it is in, `ab12/shop`.
   If the table has another worktree of the project whose folder has the same name, as many folders are put before it as it takes to differ:
   `feature/login` and `bugfix/login`.
   In a narrow window the path below the worktree goes first, then that shared last name: `ann/api/…`. A name that is still too long keeps its
   first three columns and its end, `add…yment-page/…`; a date in front of it goes before that, `…add-login`. Where less than 4 columns are
   left for the rest, only `…` stands there. (Changed on 2026-12-29, ticket `2026-12-28-cut-worktree-names-look-alike.md`: before, only the first folder was kept, and names lost their start.)
3. **The name** is that of the folder of the repository. A submodule belongs to the project around it. For a bare repository it is its folder
   without `.git`, or the folder around it if its own is hidden (`shop/.bare`).
4. **It is found when the job is queued** and noted in a file, `projects/ID`. `status` looks at nothing else. An attached `run` or `submit`
   notes it too.
5. **What gives way** in a narrow window: first the directory, then the project, neither below 10 columns, until 20 are left for the command.
   Then the command. The mark never gives way. The other columns are only as wide as they need to be.
6. **The window** is that of the terminal, and 80 columns without one.
7. **`--json` does not get the name.**

## Why

- 2: the project is not said twice, and `.loop/worktrees/`, which says nothing, takes no room. `./` tells a folder of the project from a worktree.
- 2, what is cut: names of worktrees differ at the start (`add-payment-page`, `fix-payment-page`) or at the end (`login-page`, `login-form`), so
  both are kept. Many begin with a date, which tells the least: `202…` would say nothing. Nor does `…i`.
- 3: in two worktrees of a project its submodule would otherwise be the same name and the same `.`, and nothing would tell them apart. A
  person works on the project, and the library is a part of it.
- 4: before this, `status` never looked at the directory of a job, so a dead network drive could not hold it up, and it is to stay so (priority 1 in
  [goals](../goals.md)). `run` and `submit` look at the directory anyway. A folder that is deleted while its job waits keeps its name.
- 5 and 6: with fixed columns of 28, the mark alone reached over the edge of a window of 80, and the command was not seen at all. In a wide window there is
  no reason to cut.
- 7: a script has the whole `dir`. A field can be added at any time, and not be taken away.

## Alternatives considered

- **Look when the table is drawn**: names also for the jobs of an older qrun, but it can hang, and a deleted worktree has no name. A thread with a
  time limit does not help: a process that hangs in the system on a dead drive cannot end either.
- **The name in the label of the task**: its form is shared with older versions, and jobs are told apart by it.
- **Guess from the path**, such as the folder before `.claude`: wrong in too many places, and nothing for a worktree beside the project.
- **One column**, `shop/fix-login`: a name that is cut could not be told from a folder that is cut.
- **The submodule as a project of its own**: see 3.

## Consequences

- The jobs that an older qrun has queued have no name until they end or somebody attaches.
- Two different repositories in folders of the same name look the same. `--json` has the whole directory.
- A worktree of a submodule has the name of the submodule, because it does not lie in the project.
- A job in the folder of a bare repository itself has no project; its directory says the name.
- Without a terminal a directory outside a repository often has less than the 28 columns from before.
- In a narrow window two worktrees whose names differ only in the part that is cut look the same: `add-old-api-page` and `add-new-api-page` in 10 columns, or
  `2026-12-28-add-login` and `2026-12-29-add-login`.
- Updated: [status](../features/status.md), [architecture](../architecture.md), [knowledge](../knowledge.md), the README.
