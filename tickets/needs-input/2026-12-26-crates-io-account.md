---
title: Have a crates.io account ready for the first publish
status: needs-input
milestone: 3. Released
priority: P1
area: release
created: 2026-12-26
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`cargo install qrun` works for others only once the crate is published, and only you can do that, from your own account. No agent makes
an account, sees a token or publishes.

## Question

Do you have a crates.io account with a confirmed e-mail address? If not, it takes five minutes:

1. Open https://crates.io and log in with GitHub.
2. Open https://crates.io/settings/profile, enter an e-mail address and click the link in the mail.

Answer with "ready". You need no token yet: the steps for the release day will say when. To leave crates.io out for now, answer
"skip"; people then install with the script only, and this milestone's "Done when" has to change.

## Answer

## Notes

- `docs/decisions/2026-12-26-how-the-first-release-is-made.md`, 6.
- What is asked for on the release day is prepared by `2026-12-26-publish-the-first-release.md`.

## Log

- 2026-12-26: filed while preparing milestone 3.
