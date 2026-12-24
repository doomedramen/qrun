# For macOS a queued job is part of `qrun`, not of the terminal, so `qrun` needs the permission for Documents

Date 2026-12-24. Topic: the ticket `2026-12-24-macos-protected-folders`. The question: can a queued job use
Documents, Desktop and Downloads on macOS?

## Answer

Only once the user has allowed `qrun` itself to. What the terminal or the agent's app may do does not count for
a job. Until then a job that reads there very likely waits for the user to answer a dialog, or fails with
"Operation not permitted". The docs have to say so.

**No job was run in a protected folder**, because that can open a dialog on the user's screen.

## Settled by Apple

- macOS wants the user's consent before a program reads files in Desktop, Documents, Downloads, iCloud Drive or
  another cloud folder, or on a removable or network volume. Creating a new file needs none. While the dialog is
  open, the thread that asked is blocked ([WWDC 2019, session 701](https://developer.apple.com/videos/play/wwdc2019/701/)).
- What launchd starts falls under these protections too (`man launchd.plist`, "Caveats").
- The user changes the answer in System Settings, Privacy & Security, Files & Folders
  ([Mac User Guide](https://support.apple.com/guide/mac-help/control-access-to-files-and-folders-on-mac-mchld5a35146/mac)).
- An ad hoc signature identifies one build only, so macOS cannot tell that the next build is the same program, and
  asks again. Apple's example is the microphone
  ([TN3127](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements)).

Said by Apple's support engineers in the developer forum, which is less than documentation:

- The system looks for the "responsible code" of a process. For a command in Terminal that is Terminal; launchd is
  never it. How it searches is undocumented and may change
  ([thread 756510](https://developer.apple.com/forums/thread/756510)).
- The dialog appears only in a graphical login session. Elsewhere, what is not yet allowed is denied
  ([thread 678819](https://developer.apple.com/forums/thread/678819); read only as extracts in search results,
  the page itself refused with 429).
- Full Disk Access has never worked well for a bare executable, one that is not in an app bundle. In macOS 26.1
  the settings did not even list it ([thread 806187](https://developer.apple.com/forums/thread/806187)).

## Seen here

macOS 27.2.1, a copy of the release build in the main checkout, with a `QRUN_HOME` of its own. A small C program
asked the system which process it holds responsible (`responsibility_get_pid_responsible_for_pid`, which Apple
does not document), for itself and for each of its parents.

| How it was started | Responsible for it |
|---|---|
| directly, from the agent's shell | the agent's program |
| `qrun run -- ../resp` | `qrun`, the daemon |
| `qrun run -- sh -c '../resp; true'` | `qrun`, the daemon, for the shell too |

`codesign -d -r-` on two builds of `qrun` (`target/release/qrun` and `qrun-previous`): both are signed ad hoc, by
the linker, and each names only its own hash as its identity.

## Only likely

- That the dialog names `qrun`, and that the job and all that wait behind it in its group stand still until
  somebody answers. It follows from the two parts above.
- That a job of a daemon started over SSH, with nobody logged in graphically, fails at once.
- That a new build is asked about again for folders as it is for the microphone.
- That users of the forum who saw no dialog at all for a launchd job, only "Operation not permitted"
  ([thread 118508](https://developer.apple.com/forums/thread/118508)), would see the same with qrun.

Only a run on a Mac where a dialog disturbs nobody would settle these: a virtual machine, or a macOS runner of the
CI, whose image may have permissions of its own set. None was made.

## What it means for qrun

- `docs/features/daemon.md` and the README need a few sentences. They are written out as a criterion in
  `tickets/open/2026-12-24-linux-daemon-outlives-its-caller.md`, which edits the same section.
- Allowing `qrun` allows every job of every caller, also of a sandboxed agent that may call `qrun`.
- Nothing in the code can get the terminal's permission back, because the daemon has to be started by launchd
  ([finding](2026-12-24-queued-job-priority.md)).
- A release signed with a Developer ID would keep its permission across upgrades. This is an idea for the
  human in `docs/knowledge.md`.
