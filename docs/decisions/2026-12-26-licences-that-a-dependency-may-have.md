# A dependency may have one of six permissive licences, and `option-ext` the MPL-2.0

| Field | Value |
|---|---|
| Date | 2026-12-26 |
| Made by | agent |
| Ticket | 2026-12-24-ship-dependency-licences.md |
| Status | to review |

## Decision

1. A dependency has to be usable under one of these: **MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0**. Where a crate
   offers a choice, one of them is enough. Where it names several that all hold, each has to be on the list.
2. Two crates have an exception of their own, which holds for no other crate:
   - `option-ext`: **MPL-2.0**. Each binary comes with a line on where its source is.
   - `ar_archive_writer`: **Apache-2.0 WITH LLVM-exception**. Only a build script uses it, so it is in no binary.
3. The list is in `deny.toml`, and the CI checks it with `cargo-deny`. It covers the four targets that are handed out, with the
   crates of build scripts.
4. The file with the licence texts is made by a script of our own, `scripts/licences`, and not by `cargo-about`.
5. Notices that stand only in source files are passed on too, all that the script finds. It fails for one that is not in the list of
   those that somebody has read (`scripts/licence-texts/looked-at.txt`).
6. LLVM's libunwind, which Rust links into the musl binaries, is named with its texts, although its licence may not ask for it.

## Why

1. It is the shortest list that covers what is there: without any one of the six, `cargo-deny` 0.22.3 fails. All six ask only for their
   text and the copyright lines to go along. None puts a duty on qrun's own code, which stays MIT ([goals](../goals.md)).
2. The MPL-2.0 holds for the files of `option-ext` only, and qrun does not change them. It comes with `pueue-lib` (through `shellexpand`,
   `dirs` and `dirs-sys`), so qrun cannot leave it out. As an exception and not on the list, so that a second crate under it is noticed.
4. `cargo-about` 0.9.3 was tried. For a crate without a licence file it takes the general text of the licence and ends with exit 0, also
   with `--fail`. For `block2`, `objc2` and `objc2-encode` the result was `Copyright (c) <year> <copyright holders>`. A notice
   without its copyright line is a gap that nobody would see. The script fails there.
5. The `LICENSE` of `ring` says "the license info is at the top of the file", and its ISC licence asks for the copyright line in all copies. The
   list holds the lines of the notices by the name of the crate and not by its version, so that an update without a new notice needs no work.
6. The exception in LLVM's licence waives the notice for parts that "as a result of your compiling your source code" are "embedded into an Object form of
   such source code". libunwind is a finished library that is linked in, and parts of it may still be under the older NCSA licence, which
   asks for the notice with a binary. Naming it costs a page and ends the question.

## Alternatives considered

- MPL-2.0 on the list: every later crate under it would pass unseen.
- Leaving the crates of build scripts out of the check. It would save one exception, and a licence nobody has looked at could come in.
- `cargo-about` with a hand-written clarification for each crate without a file: it would still say nothing when the next one comes.

## Consequences

- A new dependency with another licence turns the CI red. It then needs a record that changes this one, a line in `deny.toml` and, if
  it is in the binary, the words of its text in `scripts/licences`.
- An update of a crate, or a new Rust, with a notice in its source that is not in the list makes `scripts/licences` fail. For a
  crate the CI shows it on the push. For Rust, whose version is fixed there, it shows when the CI is started by hand or a release is made.
- An update of one of the few crates that come without their text makes `scripts/licences` fail until somebody has looked at their
  repository.
- `objc2` and its sister crates are made from Apple's SDK, and their author writes that it is not clear what Apple's licence says about
  that. Every Mac program that uses them shares this. pueue brings them along (through `ctrlc` and `whoami`).
- Described in [architecture](../architecture.md#licences).
