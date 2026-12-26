---
title: Find out why the test of a daemon that ends itself is red on GitHub's Mac
status: in-progress
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-mac-test-of-the-ending-daemon-red-on-github
rejections: 0
---

## Problem

The last two finished runs of the CI on `main` are red on macOS, both in
`no_job_is_lost_or_run_twice_when_the_daemon_ends_itself` (`tests/integration.rs`). Linux is green in both. "CI is green" is a
"Done when" of milestone 2.

- Run 51943816030 (8994bd0): `1 hits, 13 daemons`. The test wants 4 hits and 8 daemons. 219 passed, 1 failed.
- Run 51952484408 (fe3c68e): in four of the eight workers `still running after 120s: wait N`. The jobs only `echo` a line into a
  file. 221 passed, 2 failed.

It is not known whether the test or the program is at fault. For the program: a `wait` that does not end, or a job that does not
start, would be a lost job (`docs/goals.md`, "Must never happen"). For the test: GitHub's Mac may just be slow. The rounds have a
deadline of 6 seconds, but in the green runs before (51927575890, 51938456319) the test took more than 60 seconds there as well.
So something takes very long even when it passes. Not looked into: launchd may hold back a service that is started again soon after
its end, and this test ends daemons all the time.

The other test that failed in run 51952484408 is `a_result_that_could_not_even_be_noted_is_unknown`: its `remove_dir_all` of `jobs/`
got `Directory not empty`. A likely reason, by reading only: the daemon wrote a file there at that moment. Then the test is at fault.

## Acceptance criteria

- [ ] The log says what takes the time in the first test on GitHub's Mac, with evidence, and whether the program or the test is at
      fault.
- [ ] If it is the program, it is repaired, with a test that failed before. If it is the test, it still fails for a daemon that ends
      under its jobs, and does not depend on how fast the machine is.
- [ ] The second test no longer fails when something writes into `jobs/` while the folder is removed.
- [ ] A run of the CI on `main` after the merge is green in all four jobs. The log names it.

## Notes

- `gh run view 51952484408 --log-failed`.
- The runs 51811827123 and 51882396313 are red for another reason: `The job was not acquired by Runner`. They ran no test on macOS.

## Log

- 2026-12-26: filed while the review pack of milestone 2 was built.
