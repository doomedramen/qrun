# A job on macOS can be made responsible for itself, and it keeps its process id

Date 2026-12-26. Topic: the ticket `2026-12-26-study-permission-for-the-jobs-own-program`. The question: can a permission such as
screen recording go to the program that a job runs, and not to `qrun`?

## Answer

Yes. One call to a function that Apple does not document, made as the last step before a job's command starts, takes `qrun` out of
the question. macOS then holds the job's own program responsible. In the trials exit code, output, `cancel`, the end
of a finished job's processes and the records after a crash stayed as they are, because the process id stays the same.

The price is in who is asked about, not in the code. "The program" is the first one that is not Apple's: a tool you built, but also
`Python`, `cargo` or a version manager of node. And jobs that read in Documents today by the permission of `qrun` lose it. So the
recommendation is a flag for the job that needs it, with all other jobs as they are
([the question](../../tickets/needs-input/2026-12-26-a-flag-for-the-jobs-own-permission.md)).

**No trial asked for a permission.** Every trial only asked the system which process it holds responsible, which opens nothing. That the dialog then
names this process is likely, not seen: see "Only likely".

## The function

`responsibility_spawnattrs_setdisclaim(attrs, 1)` marks the attributes of a `posix_spawn`: the new process is not the
responsibility of the one that starts it. With Apple's flag `POSIX_SPAWN_SETEXEC` (`man posix_spawnattr_setflags`) `posix_spawn`
starts no new process but replaces the caller, like `exec`.

- **Versions**: from macOS 10.14, by the declarations in iTerm2 and Qt Creator. Tried here on 27.2.1 only. It is in the list of
  symbols of the SDK (`usr/lib/libSystem.B.tbd`) but in no header that was looked at (`spawn.h`, `sys/spawn.h`).
- **Where it is missing**: LLDB and Homebrew look it up while they run and go on without it; Homebrew prints a warning. The job would then be as today.

| Who uses it | Where | For what |
|---|---|---|
| LLDB | [`PosixSpawnResponsible.h`][lldb], called in `Host.mm` | the program being debugged, in a graphical session |
| Chromium | [`launch_mac.cc`][chromium] | an option; [`launch.h`][chromium-h] advises it for children that run code of others |
| Electron | [`utilityProcess`][electron], option `disclaim` | the same, off by default |
| Homebrew | [`utils/disclaim.rb`][brew] | its build sandbox. With `SETEXEC`, to keep the process id |
| Qt Creator | [`disclaim.mm`][qt], [blog][qt-blog] | programs it starts. A small helper with `SETEXEC` |
| .NET for macOS | [`spawner.c`][dotnet] | the same kind of helper |
| iTerm2 | [`iTermPosixTTYReplacements.c`][iterm] | the shells in its windows, as an option, with `SETEXEC` |

Of the other terminals and editors no use was found: not in the file that starts the shell in Ghostty (`src/Command.zig`), WezTerm
(`pty/src/unix.rs`) and kitty (`kitty/child.c`), nor in Zed's `terminal.rs`. For VS Code, node-pty and Alacritty only the first hits of a code search for "disclaim" were looked at: none was a use.

[lldb]: https://github.com/llvm/llvm-project/blob/main/lldb/source/Host/macosx/objcxx/PosixSpawnResponsible.h
[chromium]: https://github.com/chromium/chromium/blob/main/base/process/launch_mac.cc
[chromium-h]: https://github.com/chromium/chromium/blob/main/base/process/launch.h
[electron]: https://github.com/electron/electron/blob/main/docs/api/utility-process.md
[brew]: https://github.com/Homebrew/brew/blob/main/Library/Homebrew/utils/disclaim.rb
[qt]: https://github.com/qt-creator/qt-creator/blob/master/src/tools/disclaim/disclaim.mm
[qt-blog]: https://www.qt.io/blog/the-curious-case-of-the-responsible-process
[dotnet]: https://github.com/dotnet/macios/blob/main/tools/spawner/spawner.c
[iterm]: https://github.com/gnachman/iTerm2/blob/master/sources/System/iTermPosixTTYReplacements.c

## What counts as the program

Seen here, with the helper below in front of `/bin/sh -c`, and a program `resp` that prints who is responsible for it. The first six rows were seen in jobs of
a private daemon, the others from a shell. Without the helper it was `qrun`, for a plain command and for one in `sh -c`.

| The job | Responsible |
|---|---|
| `./resp` | `resp` |
| a script with `#!/bin/sh` that starts `resp` | `resp` |
| `cd DIR && ./resp` | `resp` |
| `make` (Apple's) that starts `resp` | `resp` |
| `cargo run`, `cargo test` | the built program, `cargo` |
| Apple's `sleep`: alone, after `cd DIR &&` | `sleep`, the shell (`/bin/bash`) |
| `sh -c 'sh -c ./resp'`, a pipe, `&`, `env`, Apple's `perl` | `resp` |
| a program of ours that starts `resp`, also with a shell between | the program of ours, for all below it |
| Homebrew's `python3` that starts `resp` | `Python` |

So neither the shell nor another tool of Apple stands in for what it starts, as far as it was tried. The first program that is not Apple's
does, for itself and for all it starts. This rule is read off the table; Apple does not document it. Two consequences:

- For a script in Python the permission goes to `Python`: to every script that this Python runs and that is its own responsibility.
  With node through Volta it was `volta-shim`.
- For a tool of Apple after `cd DIR &&`, such as `screencapture`, it would go to the shell. That is nearly as broad as `qrun` is today. As the only
  command of the job, the tool counts itself.

## Where it could go

| | A helper of qrun, before the command | In pueue |
|---|---|---|
| How | `qrun` calls the function and replaces itself with `/bin/sh -c CMD` | pueue 4.0.5 starts a task in `spawn_process` with Rust's `Command`, which gives no access to these attributes and leaves no hook |
| Code (estimated) | about 40 lines, 30 for a flag, and tests | a patch of about the same size, in a pueue of our own until its author takes it |
| Tried | yes, with the helper in C | no |

Seen with the helper in the place of the last line of `shell_command` (`exec HELPER /bin/sh -c CMD`), each beside the same job without it:

| | With the helper |
|---|---|
| process id, group, start time | the same as before the replacement; the job still leads its group |
| exit code, output | `exit 7` gives 7, stdout and stderr in the log; a job killed by a signal gives 137, as without |
| `cancel` | ends the job and its background process; what was detached with `set -m` goes on, as without |
| end of a finished job | its background `sleep` is ended |
| daemon killed with SIGKILL while the job ran | the next command ends the job's processes and reports exit 137, as without |

To mind when it is built (not tried):

- Rust ignores `SIGPIPE` in its own programs. The helper has to set it back (`POSIX_SPAWN_SETSIGDEF`), or every job inherits it.
- For all jobs, the helper is the file of `qrun` itself, which can be replaced or gone while a daemon runs. The start of a job has to survive that.

The helper of the trials:

```c
#include <spawn.h>
#include <stdio.h>
#include <string.h>
#include <dlfcn.h>
extern char **environ;
int main(int c, char **v) {
  posix_spawnattr_t a;
  posix_spawnattr_init(&a);
  posix_spawnattr_setflags(&a, POSIX_SPAWN_SETEXEC);
  int (*f)(posix_spawnattr_t *, int) = dlsym(RTLD_DEFAULT, "responsibility_spawnattrs_setdisclaim");
  if (f) f(&a, 1);
  int e = posix_spawnp(0, v[1], 0, &a, v + 1, environ);
  fprintf(stderr, "disclaim: %s: %s\n", v[1], strerror(e));
  return 127;
}
```

`resp` prints `responsibility_get_pid_responsible_for_pid(getpid())` and the path of that process (`proc_pidpath`).

## `open -W` with an app bundle

Not tried, because an app that does not start can open a dialog. It very likely avoids the problem: an app that runs on this Mac is held responsible for itself, and Qt's blog says the same of what `open` starts.
What is lost:

- **`cancel`**: a running app is a child of launchd, not of the job. `cancel` would end `open`, and the app would go on, beside the next job.
- **Exit code**: `man open` promises only that `-W` waits for the end of the app, not that it passes on its exit code.
- **Output**: only with `--stdout FILE` and `--stderr FILE`.
- The program has to be an app bundle.

## What jobs would lose

- A job that reads in Documents by a permission of `qrun`, or by Full Disk Access for `qrun`, would no longer have it. Each program would need its own.
  A dialog that nobody answers very likely holds up the group. This is the reason against doing it for all jobs.
- Programs that are rebuilt: two builds of one C program differ in their identity (`codesign -d -r-`: each names only its own hash). By
  [TN3127](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements) macOS cannot tell that they are
  the same program. So a tool that is started directly or with `cargo run` is very likely asked about after every build. With `cargo test`, `cargo` counts,
  which changes only with the toolchain. A program signed with a lasting certificate does not have this problem.
- `cargo` and Homebrew's Python are signed this way too, so an upgrade of them very likely asks again.

## Only likely

- That the dialog and the settings name the responsible process. Chromium's `launch.h` says so for requests under the privacy protections in general, and the
  human saw the dialog for `qrun` with a job. No dialog was opened here with the helper.
- That accessibility and input monitoring follow the same rule as screen recording.
- That a program without an app bundle shows up in the settings. In macOS 26.1 it did not, for screen recording, by
  [a user's report](https://developer.apple.com/forums/thread/807323); it could be added by hand. Not checked on 27.

One try by the human settles the first: one job that records the screen, with the flag, once it exists.

## What it means for qrun

- The question to the human: a flag, all jobs, or nothing. Recommended is the flag. It helps exactly the case that was raised, and no job that works today can break by it.
- Until then the README and `docs/features/daemon.md` say who is asked about, and to run such a program outside the queue.
