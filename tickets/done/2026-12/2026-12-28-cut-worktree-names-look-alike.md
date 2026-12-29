---
title: Cut long worktree names in `status` so that they stay apart
status: done
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-28
raised-by: agent
owner: loop-implementer
branch: 2026-12-28-cut-worktree-names-look-alike
rejections: 0
---

## Problem

`fmt::cell_path` (`src/fmt.rs`) cuts worktree names so that some look alike or read like a riddle. Found in the review of
`2026-12-27-status-names-the-project.md`. Pairs that look alike:

- `add-payment-page/cart` and `fix-payment-page/cart` in 80 columns.
- `api-service/login` and `web-service/login` in 80 columns with the mark `(nobody waits)`.
- `ann/api/login` and `ann/web/login`, when `bob/api/login` and `bob/web/login` are in the table too, in 80 columns with the mark.

Where very few columns are left, the cell reads `…i`, which says nothing.

## Acceptance criteria

- [x] The first folder is cut in the middle (`add…page/…`), so that the pairs above differ.
- [x] All folders before a shared last name are kept if they fit (`ann/api/…`).
- [x] Where fewer than 4 columns are left, only `…` is shown.
- [x] `docs/features/status.md` and the decision `docs/decisions/2026-12-27-how-status-names-the-project.md` say so, with named tests.

## Log

- 2026-12-28: filed by the merger, from the review.
- 2026-12-29 (implementer): done. `fmt::cell_path` keeps what tells worktrees apart. The rule: first the path below the worktree goes, then its last
  folder if others are shown before it, because another worktree has the same one. A name that is still too long keeps its first three columns and
  its end. Where less than 4 columns are left for the rest, only `…` stands there.
  - Different from the criteria: the cut in the middle is not only for the first folder, but for whatever is still too long, also a worktree with
    one folder. That is one rule and not two, and `add-payment-page` and `fix-payment-page` without `cart` looked alike too.
    The start always has three columns and the end the rest, because many names begin with a date. The price is that such a name loses three
    columns of its end: `202…roject` for `…e-project`.
  - "The first folder is cut in the middle (`add…page/…`)" holds in 10 columns; in 16 there is room for more of the end, `add…yment-page/…`.
  - Names that differ only in the middle still look alike in a narrow window (`add-old-api-page`, `add-new-api-page`). It is in both docs.
  - Changed: `src/fmt.rs`, `docs/features/status.md`, the decision, and the expected rows in `tests/integration.rs`.
  - Without the change (the old `cell_path` put back) these fail: `a_path_below_a_folder_gives_way_before_the_folder`,
    `a_folder_with_a_shared_name_gives_way_before_those_that_tell_it_from_another`, `a_name_that_is_still_too_long_loses_its_middle`,
    `worktrees_with_the_same_folder_name_differ_in_the_table`, `the_table_shows_the_command_and_the_mark_in_80_columns`.
  - Tried in a terminal with a daemon of its own and made-up names. 80 columns, before:

      ID GROUP STATE   WAITED    RAN PROJECT DIR              COMMAND
       0 heavy running   0.2s   3.7s shop    fix-login        sleep 900
       1 heavy queued    3.6s      - shop    fix-login/…/core cargo test
       2 heavy queued    3.4s      - shop    …mes-the-project cargo bench
       3 heavy queued    3.0s      - shop    …-payment-page/… cargo test cart
       4 heavy queued    2.7s      - shop    …-payment-page/… cargo test cart
       5 heavy queued    2.4s      - shop    api-service/pay  cargo test pay
       6 heavy queued    2.1s      - shop    web-service/…src cargo test pay
       7 heavy queued    1.9s      - shop    ann/api/login    cargo test login
       8 heavy queued    1.5s      - shop    ann/web/login    cargo test login
       9 heavy queued    1.1s      - shop    bob/api/login    cargo test login
      10 heavy queued    0.8s      - shop    bob/web/login    cargo test login

  80 columns, after:

      ID GROUP STATE   WAITED    RAN PROJECT DIR              COMMAND
       0 heavy running   0.2s   3.9s shop    fix-login        sleep 900
       1 heavy queued    3.9s      - shop    fix-login/…/core cargo test
       2 heavy queued    3.6s      - shop    202…-the-project cargo bench
       3 heavy queued    3.2s      - shop    add…yment-page/… cargo test cart
       4 heavy queued    2.9s      - shop    fix…yment-page/… cargo test cart
       5 heavy queued    2.6s      - shop    api-service/pay  cargo test pay
       6 heavy queued    2.3s      - shop    web-service/…src cargo test pay
       7 heavy queued    2.1s      - shop    ann/api/login    cargo test login
       8 heavy queued    1.7s      - shop    ann/web/login    cargo test login
       9 heavy queued    1.3s      - shop    bob/api/login    cargo test login
      10 heavy queued    1.0s      - shop    bob/web/login    cargo test login

  80 columns with a mark, before:

      ID GROUP STATE   WAITED    RAN PROJECT DIR        COMMAND
       0 heavy running   0.2s   5.8s shop    fix-login  sleep 900
       1 heavy queued    5.8s      - shop    …x-login/… cargo test
       2 heavy queued    5.5s      - shop    …e-project cargo bench
       3 heavy queued    5.2s      - shop    …nt-page/… cargo test cart
       4 heavy queued    4.9s      - shop    …nt-page/… cargo test cart
       5 heavy queued    4.5s      - shop    …service/… cargo test pay
       6 heavy queued    4.3s      - shop    …service/… cargo test pay
       7 heavy queued    4.0s      - shop    ann/…login cargo test login
       8 heavy queued    3.6s      - shop    ann/…login cargo test login
       9 heavy queued    3.3s      - shop    bob/…login cargo test login
      10 heavy queued    2.9s      - shop    bob/…login (nobody waits) cargo test login

  80 columns with a mark, after:

      ID GROUP STATE   WAITED    RAN PROJECT DIR        COMMAND
       0 heavy running   0.2s   6.2s shop    fix-login  sleep 900
       1 heavy queued    6.2s      - shop    fix…ogin/… cargo test
       2 heavy queued    5.9s      - shop    202…roject cargo bench
       3 heavy queued    5.5s      - shop    add…page/… cargo test cart
       4 heavy queued    5.3s      - shop    fix…page/… cargo test cart
       5 heavy queued    4.9s      - shop    api…vice/… cargo test pay
       6 heavy queued    4.6s      - shop    web…vice/… cargo test pay
       7 heavy queued    4.4s      - shop    ann/api/…  cargo test login
       8 heavy queued    4.0s      - shop    ann/web/…  cargo test login
       9 heavy queued    3.7s      - shop    bob/api/…  cargo test login
      10 heavy queued    3.3s      - shop    bob/web/…  (nobody waits) cargo test login

  120 columns with a mark, before:

      ID GROUP STATE   WAITED    RAN PROJECT DIR                                 COMMAND
       0 heavy running   0.2s   6.5s shop    fix-login                           sleep 900
       1 heavy queued    6.4s      - shop    fix-login/crates/core               cargo test
       2 heavy queued    6.2s      - shop    2026-12-27-status-names-the-project cargo bench
       3 heavy queued    5.8s      - shop    add-payment-page/cart               cargo test cart
       4 heavy queued    5.5s      - shop    fix-payment-page/cart               cargo test cart
       5 heavy queued    5.2s      - shop    api-service/pay                     cargo test pay
       6 heavy queued    4.9s      - shop    web-service/pay/src                 cargo test pay
       7 heavy queued    4.7s      - shop    ann/api/login                       cargo test login
       8 heavy queued    4.3s      - shop    ann/web/login                       cargo test login
       9 heavy queued    3.9s      - shop    bob/api/login                       cargo test login
      10 heavy queued    3.6s      - shop    bob/web/login                       (nobody waits) cargo test login

  120 columns with a mark, after (nothing is cut, so only the times differ):

      ID GROUP STATE   WAITED    RAN PROJECT DIR                                 COMMAND
       0 heavy running   0.2s   6.8s shop    fix-login                           sleep 900
       1 heavy queued    6.7s      - shop    fix-login/crates/core               cargo test
       2 heavy queued    6.5s      - shop    2026-12-27-status-names-the-project cargo bench
       3 heavy queued    6.1s      - shop    add-payment-page/cart               cargo test cart
       4 heavy queued    5.8s      - shop    fix-payment-page/cart               cargo test cart
       5 heavy queued    5.5s      - shop    api-service/pay                     cargo test pay
       6 heavy queued    5.2s      - shop    web-service/pay/src                 cargo test pay
       7 heavy queued    5.0s      - shop    ann/api/login                       cargo test login
       8 heavy queued    4.6s      - shop    ann/web/login                       cargo test login
       9 heavy queued    4.2s      - shop    bob/api/login                       cargo test login
      10 heavy queued    3.9s      - shop    bob/web/login                       (nobody waits) cargo test login

  - Evidence at c915fbe, on macOS: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`, exit 0 (task 1360, integration 268 passed, no failure).
    Outside the queue, each exit 0: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`. Not run on Linux: the change
    only handles text.
- 2026-12-29: review: approve with changes, to make before the merge. Names that begin with a date were worse than on `main`:
  `2026-12-29-add-login` and `2026-12-29-fix-login` were both `202…-login` in 10 columns.
- 2026-12-29 (implementer): done, with the patch of the reviewer. New rule: a leading `YYYY-MM-DD-` goes before anything else of a name is cut. If the
  rest fits, the name only loses its start, as on `main` (`…add-login`, `…12-29-add-login`); otherwise the rest loses its middle (`add…t-page`).
  The "price" above is gone with it.
  - Different from the patch: a rest that fits exactly also loses a letter (`…dd-a-login` in 11 columns). It would have stood there whole, and
    nothing would have said that a date is missing. The test for a date is written shorter.
  - Limit: two names with the same text and different dates can still look alike. It is in the decision.
  - Pairs that look alike among the 121 names of tickets of this project, counted with a script that follows the three rules:

    | Columns | `main` | c915fbe | now |
    |---|---|---|---|
    | 8 | 39 | 53 | 3 |
    | 10 | 12 | 43 | 3 |
    | 14 | 5 | 11 | 1 |
    | 16 | 4 | 6 | 1 |

  - Evidence on macOS, each exit 0: `cargo test --lib -- fmt::` (7 passed), `cargo test --test integration -- the_table worktrees_with a_job_outside`
    (9 passed), `cargo test --test docs` (5 passed), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`. The full suite was not run
    again after this change; the merger runs it on both systems.
- 2026-12-29: closed by the merger. Merged: long worktree names are cut so that they stay apart. Review: approve with changes, the changes made. Evidence on the stack (c6b675c): `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; Mac task 1368 (group `qrun-mac`) and Linux task 1369 (group `qrun-linux`, clippy first), `cargo test`, both exit 0.
