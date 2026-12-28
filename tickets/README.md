# Tickets

Every piece of work in this project is a ticket: one markdown file in this folder. Any
person or agent can file one, and any agent with no other context can pick one up. Git
history is the tracker.

## Folder = state

| Folder | Meaning |
|---|---|
| `draft/` | Work that is described but not approved to start. Only the human promotes a draft to `open/`. Ideas about what the project could be are not tickets: they live under "Ideas" in `docs/knowledge.md`. |
| `open/` | Ready to work. Tickets raised by agents during the loop go straight here. |
| `in-progress/` | Claimed. Has an `owner` and a `branch`. |
| `review/` | Work finished, waiting for review. With `owner: human` it is merged and waits for the human's own review. |
| `needs-input/` | Waiting for an answer only the human can give. The question is in the ticket. |
| `done/<YYYY-MM>/` | Finished. Kept as a record of what was done and why. Never deleted. |

A state change is a `git mv` between folders, committed on `main`. The `status:` field
always equals the folder name. During the loop the orchestrator makes these moves
(rule L14 in `.loop/LOOP.md`); a branch never moves a ticket.

The human may move a ticket at any time: promote a draft, answer a question, close
something as not wanted. Commit the move, or leave it uncommitted in the main checkout
and the loop commits it on its next turn.

## Identity

The filename is the ticket's identity: `<YYYY-MM-DD>-<kebab-slug>.md`, dated the day it
was filed. There is no counter, because agents working in parallel would take the same
number. If a name is taken, make the slug more specific. Refer to a ticket by filename,
so the reference survives a move between folders.

## Frontmatter

Copy [`TEMPLATE.md`](TEMPLATE.md).

- `title`: a short imperative summary.
- `status`: the folder name.
- `milestone`: the milestone in `ROADMAP.md` this ticket belongs to, by its exact name.
- `priority`: `P1` (blocks the milestone, or a live defect), `P2` (needed for the
  milestone), `P3` (worth doing, not required).
- `area`: the part of the project it touches. Use the areas listed in `docs/README.md`.
- `created`: `YYYY-MM-DD`.
- `raised-by`: `human` or `agent`.
- `owner`: `unassigned`, or who holds it while it is in progress.
- `branch`: the git branch of the work, set when the ticket is claimed.
- `rejections`: how many times a review or a merge has sent it back. Starts at `0`. At
  `max_rejections` in `.loop/config.toml` the ticket is parked for the human, and it
  returns to `0` when the human answers.
- `blocked-by`: optional. Filenames of tickets that must be done first, comma-separated.

## Body

- **Problem**: what is wrong or missing, and why it matters. Name the files and docs
  involved.
- **Acceptance criteria**: a checklist. Each item is something a reviewer can check.
- **Notes**: pointers to docs, decisions, research, related tickets.
- **Question**: only in `needs-input/`. The question, the options considered, and the
  option the agent would choose.
- **Answer**: written by the human, under `## Answer`. The loop moves an answered
  ticket back to `open/` by itself, except one with an `## Issue` (below).
- **Issue**: only in a ticket about one of the loop's tools. See "Issues for the tools".
- **Log**: dated entries. The closing entry names what changed and the evidence
  (command and result, commit hash).

## Order of work

1. Tickets of milestones that are already signed off: leftovers, and fixes the human
   asked for at the review. These come first so that they are never stranded.
2. Then the earliest milestone in `ROADMAP.md` that is not signed off.
3. Within a milestone, `P1` before `P2` before `P3`.
4. Within a priority, the oldest ticket first.

A ticket whose `blocked-by` names a ticket that is not in `done/` is skipped.

## A good ticket

- **Scoped.** One agent can finish it in one sitting. Bigger work is split into several
  tickets linked with `blocked-by`.
- **Self-contained.** It can be worked with only the ticket and the docs it points to.
- **Grounded.** It cites the doc or decision it follows from. It does not invent
  requirements.

Before filing, search this folder for an existing ticket on the same thing. If one
exists, add to its log and do not file a second one.

## Issues for the tools

A bug or an idea about one of the loop's own tools (L16) is reported to its makers as a
GitHub issue:

| Tool | Repository |
|---|---|
| The loop: its rules, briefs and skills | <https://github.com/doomedramen/the-loop> |
| `qrun`, the queue | <https://github.com/doomedramen/qrun> |

If this project is itself one of these repositories, file an ordinary ticket for that
tool.

1. Search `tickets/` and the repository's open and closed issues. If it is already
   there, stop.
2. File a ticket in `tickets/needs-input/` with the text under `## Issue`. If your brief
   lets you write no files, put the facts in your report, and the orchestrator files it.
   - The first line is `Repository:` with the address, the second `Title:`.
   - **A bug**: the tool's version, the system, the steps to see it, what happened and
     what you expected. Say so if you saw it only once.
   - **An idea**: begin the title with `Idea:`. Say what was hard, what would help, and
     what it would cost.
3. Under `## Question`, ask whether it may be posted, and say in one line why it is
   worth it.

**The issue is public, and it appears under the human's name.** Describe the problem
with a small made-up example. Leave out everything that belongs to this project or its
people: names, paths, addresses, code, logs, and values of settings. Search terms
follow the same rule.
