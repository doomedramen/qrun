# Moving a job to the front: pueue's swap does not go with `--low`, and its edit can leave a job that never starts

Date 2026-12-29. Track: job queues. The question: what do others offer, and what went wrong there, when one job is to go before the others, and what does
that mean for `qrun bump ID` and `--low`, both chosen for after 0.2.0? Second: has pueue anything new that the release must follow?
Builds on [the first look at `--low`](2026-12-24-what-names-the-queue.md), part 3.

## Answer

| Part | What we found | For |
|---|---|---|
| 1 | pueue has no release after 4.0.5 and no new fault that reaches qrun | 0.2.0: nothing to do |
| 2 | pueue can reorder in two ways. Swapping ids moves an ordinary job safely, but never moves a low job before an ordinary one. A raised priority does both | `bump` and `--low` should share one mechanism, the priority |
| 3 | pueue changes a priority in two requests. A client that dies between them leaves a job that never starts and that `status` calls `queued` | `bump` has to mend that |
| 4 | Four things in qrun assume the order of the ids, or do not show another one | both |
| 5 | Wherever several people share a queue, moving to the front is kept for an administrator, or for one's own jobs. The nearest tool, xq, gives it to agents too, with a rule in its text | `bump` for people only is the usual choice |
| 6 | Strict priorities let low jobs starve, and small queues offer nothing against it | `--low`: say so; `bump` is the way out |

No fault of the present program was found, so there is no ticket. Nothing here has to be in 0.2.0.

## How this was found

Issues, manuals and source of the tools named below, read on 2026-12-29; none of them was run except pueue. The trials ran on macOS (Darwin 27.2.0) with a copy of the installed
`qrun` 0.2.0, a `QRUN_HOME` of its own, and the client of pueue 4.0.5 on that queue (`pueue -c QUEUE_FOLDER/pueue.yml`). The jobs wrote the time of their start into a file.

## 1. News at pueue

4.0.5 of 2026-11-18 is the newest release, `main` has no commit after it, and the heading for 4.0.6 in the changelog is empty. The newest issue is
[#690](https://github.com/Nukesor/pueue/issues/690), with the open fix [#691](https://github.com/Nukesor/pueue/pull/691): Windows only. The author still fixes bugs and takes no new
features ([#669](https://github.com/Nukesor/pueue/issues/669)), so a better way to reorder will not come from there soon.

Order is what its users ask for most often lately, and all of it is open: insert a job in the middle ([#636](https://github.com/Nukesor/pueue/issues/636)), move one to the front or
the end ([#660](https://github.com/Nukesor/pueue/issues/660), [#685](https://github.com/Nukesor/pueue/issues/685)). The reason it is hard there: the id is both the name of a job and its place
([#661](https://github.com/Nukesor/pueue/issues/661)). qrun's own numbers do not have that problem.

## 2. Two ways to reorder

pueue starts the queued job with the highest priority, and among equals the one with the lowest id (`get_next_task_id` in `process_handler/spawn.rs`).

| | Swap ids (`switch`) | Raise the priority (`edit`) |
|---|---|---|
| Fourth of four jobs to the front | started second, right after the running one; each result came with the right number | the same |
| The others | keep their order only if the job is swapped with each one before it, one request each. One swap with the first job sends that job to the back | keep their order |
| A low job (priority -1) before an ordinary one | **no**: swapped to the lower id, it still started last | yes, by the rule above |
| Requests | one per place, each saved | two, see part 3 |
| Another command that has just read pueue's id | would act on the wrong job. `cancel` holds qrun's lock, so `bump` must hold it too | ids do not change |

So with `--low` in the plan, the priority is the one to take. For a job to be first for certain it needs *one more* than the highest priority among the other queued jobs of its group, and at
least 1. Buildkite only makes it equal to the highest, and says itself that the job then may not run next
([docs](https://buildkite.com/docs/pipelines/configure/workflows/managing-priorities#promoting-a-job-to-the-highest-priority)). xq does the same as proposed here: the place of the first
one, minus one ([`moveToFront`](https://github.com/freddi-kit/xq/blob/main/Sources/XQCore/Model.swift)).

## 3. The job that never starts

`edit` first locks the job and hands it out, and a second request puts it back with the changes (`message_handler/edit.rs`). Tried, with the client killed between the two:

- The job behind it ran, then the group was empty, and the locked job did not start. `qrun status --json` said `queued`, and a new job was told `1 ahead`. qrun shows a locked job by the
  state it had before (`From<pueue_lib::Task>` in `src/pueue.rs`), because nothing in qrun locks one today.
- After `kill -9` of the daemon, the next one made it `stashed` without a time. It never starts, and a `wait` on it was still waiting when its limit of 5 s ended it.
- `pueue enqueue` freed the locked job at once, and it ran. Its waiting time then counts from there.

It takes a `kill -9` or a lost daemon in a few milliseconds, but the result is a job that waits for ever. What `bump` can do: hold back the signals that can be held back, as `cancel` does
(`Uninterrupted`), and have the daemon's start or the next command that sees a locked job give it back with `enqueue`. A `bump` that fails for another reason gives the job back itself (`EditRestore`).

## 4. What assumes the order of the ids

| Where | Today | With another order |
|---|---|---|
| `N ahead` (`Snapshot::ahead` in `src/pueue.rs`) | counts the queued jobs with a lower id | an ordinary job behind one running, one ordinary and one low job was told `3 ahead`; right is 2 |
| the table of `status` | sorted by number | does not show who is next. After a `bump` it looks as before |
| the repeated check (`src/status_last.rs`) | compares number, time and state | said `no change` right after a swap |
| a `run` that attaches to a queued low job | keeps the job as it is | the caller waits behind everybody ([first look](2026-12-24-what-names-the-queue.md)) |

`mark_killed` in `src/jobs.rs`, which finds the job that was about to start in a crash, goes by priority already. The check for jobs that wait for each other (`src/deadlock.rs`) does not look at the order
at all: it takes every queued job for one that starts sooner or later. A `bump` changes nothing there.

An old command of 0.2.0 beside a newer daemon would count `N ahead` wrongly. That is one number in a note, during an upgrade, so it is no reason to change 0.2.0.

## 5. Who may do it, and how it is called

| Tool | Command | Who |
|---|---|---|
| [xq](https://github.com/freddi-kit/xq), the queue for Xcode builds of agents | `xq front N`, and `run --front` for a new job; also a button and an MCP tool | everybody. The text for agents: only your own jobs, others "only when the person you work for asks" |
| task-spooler | `-u [ID]`, "urgent" | everybody |
| pueue | `switch`, `edit`, `add --priority` | everybody |
| [LSF](https://www.bsc.es/support/LSF/9.1.2/lsf_command_ref/btop.1.html) | `btop` | a user before the user's own jobs; an administrator before all. A site can take it from users |
| [Slurm](https://slurm.schedmd.com/scontrol.html) | `scontrol top` | the same, and off for users unless a site turns it on |
| [Buildkite](https://buildkite.com/docs/pipelines/configure/workflows/managing-priorities) | "Promote to highest priority" | who may build; can be limited to maintainers |
| FreeBSD's [lpc](https://man.freebsd.org/cgi/man.cgi?query=lpc&sektion=8) | `topq` | a tool for the administrator; some of its commands need the group `operator` or root, and the manual does not say whether this one does |

- **What went wrong at Slurm.** On a mailing list a site found that one user's jobs had priorities nobody had given them: it was `top`, which the site had turned on without knowing. An answer there
  recalls, without being sure, that it could push jobs ahead of other users' too ([thread](https://groups.google.com/g/slurm-users/c/KFfg-IoeBG4)). Each agent has a good reason to be first, so with several agents a
  command open to all ends as a race of `bump`s. That supports "for people only".
- **How qrun can tell a person.** It has a rule already, for `status --watch`: a terminal on stdout, no `GEMINI_CLI`, `TERM` not `dumb`. The price: a person who tells an agent "put task 14
  first" gets a refusal from the agent and has to type it. xq's text is the other way, and it holds only as long as agents follow it.
- **What it prints.** xq names the job and its place, `moved #12 MyApp tests to the front of the queue (place 1 of 3)`. That is worth copying, because the reader may have mistyped the number. It should also say
  what runs now, since `bump` does not end that: xq's help adds "running jobs are not stopped".
- **The harmless cases.** The job runs already, is first already, has ended, or is unknown: one line each. In the fork of task-spooler that we look at, `-u` for the job at the head of the list would follow an
  empty pointer in the server, which holds the whole queue (`s_move_urgent` in [jobs.c](https://github.com/justanhduc/task-spooler/blob/1522ab0f/jobs.c); read, not run).

## 6. Low jobs that never get their turn

- The wish is an old one, and it is `--low`: a pile of unimportant jobs keeps the machine busy, and whatever comes later goes first ([pueue #170](https://github.com/Nukesor/pueue/issues/170),
  [task-spooler #50](https://github.com/justanhduc/task-spooler/issues/50)). pueue's author first wanted only priorities above the normal one, and changed that because nobody could then say
  "this one last" ([#427](https://github.com/Nukesor/pueue/issues/427)).
- pueue, Buildkite and xq have nothing against starvation. Jenkins has a second and a third [strategy](https://github.com/jenkinsci/priority-sorter-plugin) that share the turns between
  priorities, and Sidekiq [weights](https://github.com/sidekiq/sidekiq/wiki/Advanced-Options) in place of a strict order. `qex` lets at most 2 smaller jobs go before a large one, then keeps the room for it
  ([README](https://github.com/stephenc/qex)); that is about size, but the simple number is worth remembering.
- GNU `sem` keeps no order at all: each caller sleeps for a random time of up to a second and tries again (`Semaphore::acquire` in the
  [source](https://github.com/gitGNU/gnu_parallel/blob/master/src/parallel)). A caller can be unlucky for ever. nq declined priorities ([#39](https://github.com/leahneukirchen/nq/issues/39)).

For qrun: a limit such as "after 5 others a low job goes first" would be a rule of our own on top of pueue. With `bump` it is not needed at first: a person who sees in `status` that a low job
has waited for hours moves it. That works only if `status` shows which jobs are low, and only with the priority, not with the swap (part 2).

## Not checked

- The race between a swap and another command; that `cancel` holds the lock was read in `src/cmd.rs`.
- Linux. The order is pueue's own and the same there; the trials were not repeated.
- Which harnesses would pass the test for a person in `bump`. For `--watch` it was looked at in [status](../features/status.md).
- The reason that Slurm itself gives for turning `top` off.
