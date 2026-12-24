---
title: Ship the licence notices of the crates compiled into qrun
status: open
milestone: 3. Released
priority: P2
area: release
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-built-in-daemon.md
---

## Problem

With pueue's daemon built in, a qrun binary holds about 200 crates of other people
(`docs/research/2026-12-24-built-in-daemon-proof.md`, "The cost"). Their licences ask for
their notices to go along with a binary. One, `option-ext` 0.2.0, is MPL-2.0: whoever
hands out a binary has to say where its source can be found. Nothing does that today.

## Acceptance criteria

- [ ] Every released binary comes with the licence texts of the crates in it, and with a
      line on where the source of each MPL-2.0 crate is.
- [ ] A release check fails when a dependency has a licence outside an agreed list. The
      list is recorded in `docs/decisions/`.

## Notes

`cargo tree -i option-ext` shows the way in: `pueue-lib`, `shellexpand`, `dirs`,
`dirs-sys`. `cargo-about` and `cargo-deny` are the usual tools; neither was tried.

## Log

- 2026-12-24: filed while proving the built-in daemon.
