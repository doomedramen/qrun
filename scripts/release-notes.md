qrun is a queue for heavy commands on one machine, made for AI coding agents. However many agents ask, it runs one benchmark or test suite at a time, so
they do not slow each other down. An agent puts `qrun run --` in front of the command, and gets back the end of the output and the command's own exit code.

## Install

```sh
curl -LsSf https://github.com/doomedramen/qrun/releases/download/v@VERSION@/install.sh | sh
```

This puts one program, `qrun` @VERSION@, into `~/.local/bin`. With Rust 1.89 or newer you can build it yourself instead:

```sh
cargo install --locked qrun@@VERSION@
```

Then try it with `qrun run -- echo hello`. The [README](https://github.com/doomedramen/qrun/blob/v@VERSION@/README.md) says what to tell your agents.

## What it runs on

macOS (Apple silicon and Intel) and Linux (x86-64 and ARM, any distribution, also in containers). Windows is not supported.

The files below are for the install command and for other tools. Each archive has a `.sha256` file with its checksum.
