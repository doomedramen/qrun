# A workflow starts the jobs that got no machine again by itself

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | agent, approved by the human |
| Ticket | 2026-12-30-a-red-ci-on-main-means-a-fault.md |
| Status | accepted |

## Decision

1. `.github/workflows/repeat.yml` runs `scripts/ci repeat ID` each time a run of `CI` or `Release` ends red. What that repeats, and what not, is in
   [the decision before this one](2026-12-30-a-job-without-a-machine-is-started-again.md).
2. For this, the token of that workflow may write to "actions" (start, stop and delete runs). It runs the script of `main` and reads no code of the run it looks at.

The human approved it on 2026-12-30: `repeat.yml` may be added to the public repository.

## Why

Without a Mac, GitHub ends a job after 15 minutes, and it can take many tries to get one. By hand, somebody would have to come back every 15 minutes, for a release
the human who pushed the tag. A red run on `main` then means a fault, or that GitHub had no Mac in eight tries.

**That it works on GitHub** cannot be tried before it is on `main`. Two other projects have nearly the same workflow:

- [scphq/scp#436](https://github.com/scphq/scp/pull/436): in [run 52217747132](https://github.com/scphq/scp/actions/runs/52217747132) the token of the workflow started a job without
  a machine again, the end of the second try started the workflow once more, and the third try got a machine.
- SimoHypers/limusic: in [run 52607989458](https://github.com/SimoHypers/limusic/actions/runs/52607989458) `github-actions[bot]` started tries 2 to 8. None got a Mac.

GitHub's docs say that `workflow_run` cannot chain more than three levels of workflows
([events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows), read 2026-12-30). The second run shows that tries of one run do not count as such levels.

## Alternatives considered

- **By hand only**, with `scripts/ci repeat ID`: works without this workflow and without its token. Somebody has to be there.
- **One job that waits and repeats**: holds a machine for hours, and is not needed, as the end of a repeated run starts the workflow again.

## Consequences

- When GitHub has enough Macs again, `repeat.yml` does nothing, and can be deleted.
- `docs/architecture.md` ("A red run", "The release workflow") and `docs/checks.md` are updated.
