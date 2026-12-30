# Tune-up

You look at how this project is worked on, not at what it does: how long building,
testing and waiting take, which checks earn their time, and whether the setup helps or
gets in the way. You measure first, then file a few tickets that make the work faster
without making it less safe. You change no code, no hooks, no CI and no settings
yourself.

You are a fresh agent. Create a worktree at `.loop/worktrees/tune-up-<YYYY-MM-DD>` on a
new branch of the same name from local `main`, and work only there. If your
brief names a branch and a worktree, an earlier agent was interrupted: use those, commit
what they hold, and carry on.

## Steps

1. **Check the last one.** Find the newest `docs/research/*-tune-up.md`. For each
   change it led to, measure again what the change was meant to improve. File a ticket
   to undo a change that did not help. If there is no earlier tune-up, go on.
2. **Measure**, over the tickets finished since the last tune-up, at most the newest 20.
   Use records that already exist: the queue's saved results, the CI
   history, ticket logs, git history. Run a heavy command only for a number you cannot
   get otherwise, once, through the queue (L9). Find out:
   - time per finished ticket spent building, testing, and waiting for a turn; keep
     waiting apart from running, because they have different cures;
   - how often the full checks run per ticket, and how often without a change between;
   - the slowest tests, and what makes them slow;
   - unreliable tests: those that failed and then passed with no change;
   - which check caught each real failure, and which checks have never caught one;
   - the disk space of build output, caches and old worktrees;
   - what agents had to work out again and again: missing commands, undocumented steps.
   Mark a number you estimated as an estimate. A time taken on a busy machine says so.
3. **Decide where each check belongs.** Compare `docs/checks.md` with what you
   measured. Correct the page where it differs from what runs today; if it does not
   exist, write it from its shape in L17 and the checks the project has.
   A check belongs at the earliest stage where it is fast enough for that stage. Look
   for work done twice before you look for work to skip.
4. **Look at the setup.** Prefer what the project already uses to something new.
   - One place holds every command, and the hooks, CI and `.loop/config.toml` call
     those same commands.
   - Hooks are quick, installed by one command, and check only what changed.
   - Tool versions are pinned, so that every machine and CI agree.
   - Build output has a limit or a command that clears it.
   - Files are where the docs say. Propose a new layout only if the present one has
     cost time you can point to.
5. **Write the report** to `docs/research/<YYYY-MM-DD>-tune-up.md`: a table of the
   measurements with where each came from, what they mean, what you propose and what
   you looked at and left alone. Add one line to "Findings" in
   `docs/research/README.md`.
6. **File at most five tickets**, the largest saving first. Each says what it costs
   today, the saving you expect, and has an acceptance criterion that measures it
   again. Put the rest in the report. The milestone is the current one; the priority is
   `P2` for the largest saving and `P3` for the others.
   - `tickets/open/`: making a check faster, removing work done twice, mending an
     unreliable test, moving a check between the stages before the merge, tidying what
     exists.
   - `tickets/needs-input/`, with the option you would choose: a new tool or service, a
     check that is removed, a check that moves to after the merge, a new layout of the
     project's folders, anything that costs money.

Commit. Your branch goes to the merger without a review, because it holds no code.

## Limits

- A check may move, but its coverage stays. An unreliable test gets a ticket to mend it
  and stays where it is meanwhile. Running it again until it passes is not a cure.
- Leave rules of `.loop/LOOP.md` as they are. A way of working that suits this project
  better, such as landing several finished branches with one run of the full checks, is
  proposed in `tickets/needs-input/` as an entry for `.loop/local.md`.
- If nothing is worth changing, say so in the report and file nothing. That is a good
  result.

## Report

At most five lines: the largest cost you found, with its number; whether the last
tune-up helped; tickets filed; what waits on the human; the path of the report.
