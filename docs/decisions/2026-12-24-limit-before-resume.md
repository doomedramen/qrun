# A paused group gets its limit from the config before it goes on, and 1 if the config is bad

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-daemon-crash-overlap.md |
| Status | to review |

## Decision

Whichever command resumes the groups that a stopped or dead daemon left paused, it first sets
each one's limit to that of the config file, or 1 if the group is not in it. If the config file
is bad, the limit is 1, nothing is printed about it, and `status`, `wait`, `log` and `cancel`
do their work. `run` and `submit` still refuse a bad config file.

## Why

Priority 1 in [goals](../goals.md), correctness. The limit in the queue file can be older than
the config, so two jobs could overlap past the limit. 1 can never be too many. When the file is
right again, the next `run` or `submit` in the group sets the limit it gives.

## Alternatives considered

- Fail with exit 125: a `wait` that is blocked when the daemon goes away would lose the job's
  result because of a file it does not need.
- Keep the limit the group had: it can be higher than what the user has since written.
- Leave the groups paused: queued jobs would wait without end, and nothing would say why.

## Consequences

- With a bad config file the queued jobs of a group with a higher limit run one at a time.
- Updated: [groups](../features/groups.md).
