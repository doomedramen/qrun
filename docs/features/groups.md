# groups

A group is a pueue group: a queue with a limit on how many of its tasks run at once.

## Config

`~/.config/qrun/config.toml` (or `QRUN_CONFIG`), where `~` is the user's own home folder whatever `HOME`
says ([where data lives](../architecture.md#where-data-lives)), because the limits belong to the queue:

```toml
[groups]
gpu = 1
cpu = 2
```

## Rules

- The default group is `heavy`, limit 1. `QRUN_GROUP` or `-g` picks another. An empty `QRUN_GROUP` counts
  as not set; `-g ''` is an error, exit 125 ([run](run.md), "Errors").
- A group not in the file has a limit of 1.
- A missing group is created, with its limit, on first use.
- The config wins. Each time a command queues a task, qrun makes the pueue group's
  limit equal to the limit above (the file's value, or 1), also when the group already
  exists. An edit to the file takes effect on the next `run` or `submit`.
  (Human, 2026-12-24.)
- Detail of "the config wins" ([decision](../decisions/2026-12-24-milestone-1-details.md)):
  - it applies on a dedupe attach too, and to every group including `heavy` and
    groups not in the file (limit 1), even if the group had another limit;
  - lowering a limit never kills or pauses running tasks; it holds for later starts;
  - jobs that a stopped daemon left queued go on under the limit of the config, whichever
    command starts the daemon again: each group's limit is set before it is resumed. If the
    config file is bad, `status`, `wait`, `log` and `cancel` work all the same, say nothing
    about it, and the limit is 1 until the next `run` or `submit`
    ([decision](../decisions/2026-12-24-limit-before-resume.md));
  - nothing is printed when a limit is set or changed;
  - if the limit cannot be set, the command fails with one line and exit 125 before
    anything is queued;
  - two callers with different config files: the last one to queue wins.
- A limit must fit in 32 bits; a larger number is a bad limit. A number beyond 64 bits is
  not valid TOML, and is reported as such
  ([decision](../decisions/2026-12-24-limit-beyond-64-bits.md)).
- A limit must be an integer of 1 or more. Otherwise:
  `qrun: bad config: group NAME needs an integer limit >= 1`, exit 125.
- A file that is not valid TOML: `qrun: bad config: line N: REASON`, exit 125. `REASON`
  is the TOML parser's, put on one line, or `not valid TOML` when the parser gives none.
- A `groups` value that is not a table: `qrun: bad config: groups must be a table`,
  exit 125.
- A config file that exists but cannot be read (no permission, not UTF-8, a directory):
  `qrun: bad config: cannot read PATH: REASON`, exit 125. `REASON` is the system's.
- A bad config of any kind is found before anything is queued.
- A missing config file is not an error: every group has limit 1. An empty `QRUN_CONFIG` counts as not set.
