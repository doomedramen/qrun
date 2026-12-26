---
title: Ship the licence notices of the crates compiled into qrun
status: in-progress
milestone: 3. Released
priority: P1
area: release
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-ship-dependency-licences
rejections: 0
---

## Problem

With pueue's daemon built in, a qrun binary holds about 200 crates of other people
(`docs/research/2026-12-24-built-in-daemon-proof.md`, "The cost"). Their licences ask for
their notices to go along with a binary. One, `option-ext` 0.2.0, is MPL-2.0: whoever
hands out a binary has to say where its source can be found. Nothing does that today.

## Acceptance criteria

- [ ] One command makes a file with the licence texts of the crates in a binary, and with a line on where the source of each MPL-2.0
      crate is. The release workflow will put it into each archive (`2026-12-24-release-binaries.md`).
- [ ] A check in CI fails when a dependency has a licence outside an agreed list. The
      list is recorded in `docs/decisions/`.
- [ ] A check fails on a known security hole in a dependency (`cargo deny check advisories`), before a release and not on each push: a
      new notice would turn `main` red without a change here. An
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
- 2026-12-26: checked while preparing milestone 3: P1, because no binary may be handed out without the notices, and `2026-12-24-release-binaries.md`
  waits for it. `2026-12-24-built-in-daemon.md` is done. The file is made here and packed there.
