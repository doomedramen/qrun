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
- [ ] The same check fails on a known security hole in a dependency (`cargo deny check advisories`). An
      exception is written down with its reason. One is needed from the start: `chrono` is unmaintained
      (RUSTSEC-2026-0543), and pueue's own types are built on it.
- [ ] Every install instruction for `cargo install` says `--locked`, so that people get the versions that
      were tested.

## Notes

`cargo tree -i option-ext` shows the way in: `pueue-lib`, `shellexpand`, `dirs`,
`dirs-sys`. `cargo-about` and `cargo-deny` are the usual tools. For licences neither was tried.

For the last two criteria: `docs/research/2026-12-24-pueue-boundary.md`, part 4. `cargo-deny` ran there
without a config file.

## Log

- 2026-12-24: filed while proving the built-in daemon.
- 2026-12-24: criteria on security holes and `--locked` added by the research turn on the pueue boundary.
