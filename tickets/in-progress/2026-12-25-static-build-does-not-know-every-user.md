- 2026-12-27: the changes of the review, after a rebase onto d3b3abd (one conflict, in `docs/architecture.md`, both sides kept).
  1. Lines of `/etc/passwd` that begin with `#`, `+` or `-` are no entries, as with glibc; cases in `the_answer_of_getent_is_read`.
  2. An empty `HOME` counts as unset in the static build and leads past musl, and the queue is looked up before `HOME`. No test: only root can make the
     socket of `nscd` (`docs/features/daemon.md`, "Not tested").
  3. The ticket on a dead directory server is P2.
  - By hand with the static debug build of f93c45b in `ubuntu:24.04`: with a commented line of a missing folder before the entry of user 5002, two `HOME`s gave
    one queue, in `/home/erin`. With an `nscd` that never answers and `HOME` empty or unset, `log 0` ended with exit 2 after 5 s, and
    `status` with `QRUN_HOME`, also with `QRUN_CONFIG`, with exit 2 after 20 to 21 s.
  - Checks at f93c45b: clippy clean on macOS and for the static target on Linux, `cargo fmt --check` clean. `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS: exit 0, 376 tests
    (task 924). `timeout 600 cargo test --locked --no-fail-fast --target aarch64-unknown-linux-musl` in the Linux machine: exit 0, 376 tests (task 928).
