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
- Groups do not hold each other up: a limit counts only the jobs of its own group, so two groups with limit 1 run a job
  each at the same time. Jobs that must not disturb each other belong in the same group, one with a limit of 1.
- A missing group is created, with its limit, on first use.
- The jobs of a group start in the order in which they were queued. (One that `cancel` was taking back when it died can
  fall behind: [cancel](cancel.md), "Details".)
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
  `qrun: bad config: group NAME needs an integer limit >= 1`, exit 125. `NAME` is cut to 60 characters, as everywhere.
- A file that is not valid TOML: `qrun: bad config: line N: REASON`, exit 125. `REASON`
  is the TOML parser's, put on one line, or `not valid TOML` when the parser gives none.
- A `groups` value that is not a table: `qrun: bad config: groups must be a table`,
  exit 125.
- A config file that exists but cannot be read (no permission, not UTF-8, a directory):
  `qrun: bad config: cannot read PATH: REASON`, exit 125. `REASON` is the system's.
- The static Linux build cannot look up the home folder in which the file lies: one line with the reason, exit 125
  ([daemon](daemon.md), "Errors").
- A bad config of any kind is found before anything is queued. On a new machine it leaves the daemon's directory behind, empty, and no daemon is
  started. If a sandbox forbids to create that directory, that is the error instead, exit 125.
- Any other name in the file is ignored without a word, so with `[group]` in place of `[groups]` every group has limit 1
  ([decision](../decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)).
- A missing config file is not an error: every group has limit 1. An empty `QRUN_CONFIG` counts as not set.

## Works when

The tests are in `tests/integration.rs`, or in the file named before them.

"Config", in `src/config.rs`: `parses_groups`, `default_places_and_those_of_qrun_home`,
`another_home_is_the_same_queue`, `an_empty_qrun_config_counts_as_not_set`.

The group and its limit: `a_group_without_a_name_is_never_used`, `a_group_that_is_not_in_the_config_gets_limit_1`,
`the_config_sets_the_limit_of_an_existing_group` (also lowered, on a dedupe attach, and that nothing is printed),
`the_queued_note_says_how_many_are_ahead`, `every_command_sets_the_limit_before_queued_jobs_go_on` (also a new group
with a limit of 2), `a_limit_is_set_before_a_paused_group_goes_on`,
`a_limit_that_cannot_be_set_is_one_line_and_queues_nothing`,
`ten_runs_at_once_start_one_daemon_and_never_overlap`.

Two groups with limit 1 run a job each at the same time: `of_two_jobs_that_wait_for_each_others_group_the_second_is_refused`
(the first job cannot end before the second one runs).

The order: `jobs_start_in_the_order_in_which_they_were_queued`.

A bad config: `config_bad_limit_is_one_line`, `config_syntax_error_is_one_line`,
`config_groups_not_a_table_is_one_line`, `config_that_cannot_be_read_is_one_line`,
`a_bad_config_stops_only_the_commands_that_queue`, `missing_config_is_not_an_error`. In `src/config.rs`:
`rejects_bad_limit`, `a_limit_has_32_bits`, `errors_are_one_line`, `syntax_error_always_has_a_reason`,
`rejects_groups_that_is_not_a_table`, `only_a_missing_file_is_no_config`. Not tested: that another name is ignored. By hand on macOS, with
`[group]` and `gpu = 3` the second job in `gpu` was `1 ahead`, and with `[groups]` it was not.
