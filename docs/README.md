# Docs

These documents say what the project is and what it must do. They are living: they
change whenever the project does (L2), and they are kept complete enough that an agent
with nothing but these files can work a ticket without asking. Where code and docs
disagree, the docs are right (L1).

## Map

| Doc | Holds |
|---|---|
| [`goals.md`](goals.md) | What the project is for, who uses it, and the priority order. |
| [`knowledge.md`](knowledge.md) | What is in scope and out of scope, and every feature, piece of functionality, idea and rejected option, each with a short explanation. |
| [`open-questions.md`](open-questions.md) | Questions still to put to the human while the project is being specified. Empty once the spec is signed off. |
| `assets/` | Sketches, diagrams and mockups that explain an agreed item, linked from the doc they belong to. |
| [`using.md`](using.md), [`agents.md`](agents.md), [`installing.md`](installing.md) | For people who use qrun: what the [README](../README.md) leaves out. |
| [`architecture.md`](architecture.md) | The parts, how they fit, the stack, and the constraints. |
| [`releasing.md`](releasing.md) | The steps of a release: who does what, with which command, and what to do when one fails. |
| `features/<name>.md` | One file per feature: behaviour, inputs and outputs, states, errors, acceptance. |
| [`decisions/`](decisions/README.md) | Decisions, who made them, and the decision procedure. |
| [`checks.md`](checks.md) | Which check runs when, and why there. |
| [`research/`](research/README.md) | The research agenda (what research turns look at) and the findings. Background, not requirements. |

## Areas

The values a ticket's `area` field may take. Add an area here before using it.

- `cli`: arguments and printed output.
- `queue`: the pueue client, queueing, dedupe, groups.
- `daemon`: the built-in daemon: running, launching and stopping it.
- `logs`: saved logs and results, pruning.
- `tests`: test code and test tooling.
- `docs`: the docs and the README.
- `release`: CI, packaging, install.

## Writing a doc

- Write what is true or required now, in the present tense. History belongs in
  decisions and tickets.
- One fact lives in one place. Link to it from elsewhere; do not copy it. The README and its three pages for users are one place, and the
  docs for whoever builds qrun another ([decision](decisions/2026-12-28-the-readme-has-three-pages-behind-it.md)): change both together.
- The README is also the page on crates.io: no relative links in it.
- A feature doc is complete when an implementer could build the feature from it and a
  reviewer could check the result against it.
- A feature doc ends with "Works when": for each section of the doc, the names of the tests that
  show what it states. A statement that no test can show (a logout, for example) is listed there
  as not tested, with the reason and where it was shown by hand.
  A test is in `tests/integration.rs`, or in the file that is named before it in the same paragraph.
  `tests/docs.rs` fails if a test named there does not exist or does not run (`#[ignore]`, or in a comment), or a
  feature doc does not end with the section. It takes every word of lower-case letters with a `_` between backticks there for a test.
- Mark anything not yet decided as `OPEN:` with a link to its `needs-input` ticket.
  Mark anything inferred from existing code and not yet confirmed by the human as
  `INFERRED:`.
