# pueue's daemon runs inside our own binary: go

Date 2026-12-24. Ticket `2026-12-24-prove-built-in-daemon.md`. The question: does the
[decision](../decisions/2026-12-24-built-in-daemon.md) to compile pueue's daemon into
qrun work, and what does it cost? Verdict at the end.

Shown with a throwaway Cargo project outside the repository (`proof`), on an Apple M2
Pro, macOS (Darwin 27.2.0), Rust 1.99.1, `pueue` 4.0.5, which uses `pueue-lib` 0.32.0.
Other people's work was running (load average 6 to 18), so times are rough. Linux was
not tested. Everything below was run unless it says "from the source".

## The daemon in our own process

```rust
let mut s = pueue_lib::Settings::default();
s.shared.pueue_directory = Some(dir.into());
s.shared.runtime_directory = Some(dir.into());   // pueue.pid lies here
s.shared.unix_socket_path = Some(dir.join("s"));
s.shared.alias_file = Some(dir.join("no-aliases"));
s.save(&Some(cfg.clone()))?;                      // a config path that does not exist is an error
pueue::tracing::install_tracing(1)?;             // log lines go to stderr
let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
rt.block_on(pueue::daemon::run(Some(cfg), None, false))?;
```

- `proof daemon DIR` answered its first client 10 to 25 ms after the start.
- All its files were in DIR: `certs`, `log`, `pueue.pid`, `pueue.yml`, `s`,
  `shared_secret`, `state.json`, `task_logs`.
- The machine's daemon was undisturbed: `ps -o pid=,lstart= -p 42434` and
  `pueue status --json | jq -c '[.groups, (.tasks|length)]'` gave the same before and
  after: same process, both groups running, 79 tasks.

## The blocking client

`BlockingClient::new(ConnectionSettings::try_from(shared)?, &read_shared_secret(..)?, false)`,
then `send_request` and `receive_response` for each step:

| Step | Request | Answer |
|---|---|---|
| Group with a limit | `GroupRequest::Add { name, parallel_tasks: Some(1) }` | `Success`; a second time `Failure("Group \"g\" already exists")` |
| Change the limit | `ParallelRequest` | `Success` |
| Add a job | `AddRequest { command, path, envs, group, .. }` | `AddedTask` with the id. `pwd` was the given directory (with a space in it) and a value with a newline arrived intact. The job saw only the given variables, `PUEUE_GROUP`, `PUEUE_WORKER_ID` and what `sh` sets |
| Read the state | `Request::Status` | `Status` with all groups and tasks |
| Wait, exit code | `Status` every 100 ms | `exit 7` gave `Done { result: Failed(7) }` |
| Kill a running job | `KillRequest { tasks: TaskIds([id]), signal: None }` | `Killed` after 0.2 s; its background child was gone too |
| Remove a queued job | `Request::Remove([id])` | `Success` |

- `true` took 0.63 s from adding to seeing its end: the daemon looks for new and finished
  jobs every 300 ms.
- `Remove` of a running or unknown task answers `Failure`. Adding to a missing group
  answers `Failure`, and so does not create it.
- `Remove` of a finished task deletes its log file, so the output has to be copied first.
- A job that dies by a signal of its own (`kill -TERM $$`) is `Killed`, the same as one
  that was cancelled. The signal is not kept.
- A job whose directory is missing is `FailedToSpawn(text)`: no exit code.

## Output, byte for byte

The file is `pueue_lib::log::get_log_path(id, dir)`, `task_logs/ID.log`, read with
`std::fs::read`.

- `printf 'a\377\000\200b\r\n'; sleep 2; printf '\376end' >&2`: while the job ran, the
  file held `61 ff 00 80 62 0d 0a`; at the end exactly those bytes and `fe 65 6e 64`.
- `head -c 20000000 /dev/urandom | tee copy`: the log and `copy` were identical.

## Two daemons at the same moment

Two `proof daemon DIR` started together from a shell script, 300 rounds: 60 on a new
directory, 120 after SIGTERM of an earlier daemon, 120 after SIGKILL.

- Every round ended with one daemon alive, and it answered. The second one exits with an
  error.
- It fails at whichever step it reaches. In the 240 rounds on a used directory:
  168 "Pid file already exists", 64 "Failed to save state on startup", 7 "Failed to parse
  PID from file", 1 "There seems to be an active pueue daemon". On a new directory also
  "Failed to create certificates".
- **`pueue.pid` named the dead daemon in 50 of those 240 rounds.** Nothing then finds
  the live one through that file, and a third daemon passes the pid check.
- Two live daemons did not occur, but the source allows it (`socket/unix.rs`): a daemon
  that finds a socket which is bound and not yet listening removes it and binds its own.

So pueue does not keep itself single. qrun's lock file has to be held until the daemon
answers. Under launchd there is a second guard: of two simultaneous
`launchctl bootstrap` with one label, one exited 0 and the other 5, in 10 of 10 rounds,
with one daemon and the right `pueue.pid`.

## Stopped while one job runs and one is queued

Group `g` (limit 1) held a running and a queued job, group `onlyrun` a running one,
group `empty` none. `kill -TERM` or `kill -KILL`, then a new daemon on the directory.

| | SIGTERM | SIGKILL |
|---|---|---|
| Exit, files | exit 0; socket and `pueue.pid` removed | both left behind; the next daemon coped |
| Process of the running job | gone, with its children | **alive**, parent now process 1, ran to its end |
| Running job after the restart | `Done`, `Killed` | `Done`, `Killed`, though it is alive |
| Queued job after the restart | `Queued` | `Queued` |
| Group `g` | `Paused` | `Paused` |
| Groups with nothing queued | `Running` | `Running` |

`StartRequest { tasks: Group("g") }` resumes the group, and the queued job then ran.

## After SIGKILL, in detail

Asked for by the ticket on crashes, `2026-12-24-daemon-crash-overlap.md`. The daemon ran
under launchd (`Interactive`), and the job was `sleep 29 & sleep 25`.

1. **Process group.** `ps -o pid=,ppid=,pgid=` : the job's `sh` leads a process group of
   its own (1768 in 1768, the daemon in 1753), and both `sleep`s were in it. Its id is
   stored nowhere: `ggrep -rlw -- 1768 DIR` found no file, with the daemon's log at trace
   level. `state.json` has no field for it, and the client is not told it either.
2. **State.** `Done { result: Killed }`, with the time of the restart as its end. The
   queued job did not start, only because its group was paused. After `StartRequest` it
   ran at once, while `ps -g 1768` still showed all three processes: **two jobs
   overlapped**. A group with nothing queued is not paused, and a job added to one ran at
   once.
3. **launchd does not end the job.** After the SIGKILL `launchctl print` said
   `state = not running` and the job went on. It also outlived `launchctl kickstart` of a
   new daemon and `launchctl bootout` of that one. (`bootout` of a daemon that still knows
   its job does end the job, as SIGTERM does.)
4. **An inherited lock works.** The daemon opened a file, took an exclusive lock
   (`File::try_lock`), cleared close-on-exec
   (`libc::fcntl(fd, libc::F_SETFD, 0)`; Rust sets it on every file it opens), and called
   `pueue::daemon::run`. Job `sleep 5 & sleep 2`, daemon killed, then `try_lock` from
   another process once a second:

   | Seconds after SIGKILL | Processes of the job | Lock | Lock with close-on-exec kept |
   |---|---|---|---|
   | 0, 1 | 3 | held | free |
   | 2, 3, 4 | 1 (the background child) | held | free |
   | 5 | 0 | free | free |

   `lsof -a -g PGID jobs.lock` showed the file open in all 3 processes, and in none of
   the control. Limits: the live daemon holds the lock too, so it says nothing while a
   daemon runs. A daemon started in the meantime cannot get it. One file covers the jobs
   of all groups together. Not run: a process that closes the files it inherits, or that
   leaves the process group.

## Priority under launchd

A plist in the scratch directory (`Label`, `ProgramArguments`, `RunAtLoad`,
`StandardErrorPath`, `ProcessType`), `launchctl bootstrap gui/$(id -u) FILE`, and a job
that runs `ps -o pri= -p $$`. An ordinary shell had 31.

| Daemon | Job's priority |
|---|---|
| `ProcessType` `Interactive` | 31 |
| the same, bootstrapped by `taskpolicy -c utility launchctl ...` | 31 |
| no `ProcessType` | 20 |
| a plain process started by `taskpolicy -c utility` | 20 |

After the daemon ended, its label stayed loaded: `bootstrap` again fails with exit 5
while the label exists, `launchctl kickstart gui/UID/LABEL` starts it.

**launchd makes a quick restart wait.** `kickstart` about 2 s after the first start blocked for
9.0 s, after SIGTERM and after SIGKILL alike: launchd starts a job at most once in 10 s.
With `<key>ThrottleInterval</key><integer>1</integer>` it took 0.00 s, and so did
`bootout` followed by `bootstrap`.

## The cost

| | qrun today (3ef156f) | the proof |
|---|---|---|
| Crates compiled | 38 | 206 |
| Packages in `Cargo.lock` | 70 | 286 |
| Clean `cargo build --release` | 6.8 s | 36.1 s (238 s of CPU) |
| The same after touching `main.rs` | 0.55 s | 3.6 s |
| Release binary | 1.7 MB | 8.6 MB, 6.8 MB after `strip` |

Licences, from `cargo metadata --filter-platform aarch64-apple-darwin`: all permissive
but one. `option-ext` 0.2.0 is **MPL-2.0**. It comes with
`pueue-lib` > `shellexpand` > `dirs` > `dirs-sys`, and pueue needs it. MPL-2.0 is
copyleft for its own files only: qrun's licence is not affected, but whoever hands out a
binary has to say where the source of `option-ext` is.

## Verdict: go

Nothing stands in the way. The one serious fault, a job that outlives a killed daemon,
is in any pueue setup, is already a ticket, and can be detected with an inherited lock.
Nothing here contradicts `docs/architecture.md`, `docs/features/daemon.md` or the
decision, given the points below.

### For `2026-12-24-built-in-daemon.md`

- Hold the lock file from before the start until the daemon answers. Without that,
  `pueue.pid` can name a dead process.
- Set `alias_file`. Left unset, the daemon reads the user's own `pueue_aliases.yml`:
  with an alias for `echo` there (in a private `HOME`), `echo hello` printed
  `ALIASED hello`.
- Write the config file first, and make the directory 0700 yourself: pueue creates
  `state.json` and `task_logs` readable by everybody, and `state.json` holds the full
  environment of every task, secrets included.
- Start every group that is `Paused` after a restart.
- A stale `pueue.pid` whose number now belongs to any live process stops the daemon from
  starting (shown with a shell's pid). With the lock held and no daemon answering, the
  file can be removed.
- The daemon's errors span several lines, with source locations. A socket path that is
  too long gives "path must be shorter than SUN_LEN", but only after the other files,
  `pueue.pid` among them, are written: check the length before.
- `run` does not return after SIGTERM, it calls `std::process::exit`. It also installs
  the process's signal handler and a panic hook.
- Log lines carry colour codes even in a file.

### For `2026-12-24-typed-pueue-client.md`

- `AddRequest.envs` is `HashMap<String, String>`: a variable that is not UTF-8 cannot be
  sent.
- `Status` returns every task with its whole environment, so keep the number of kept
  tasks small.
- Copy the log before `Remove`. `FailedToSpawn` and `Killed` need an exit code of our own.
- The end of a job is seen up to 0.3 s late, before the client's own interval.
- From the source: the blocking client sets no timeout, so a daemon that hangs blocks it.

### For `2026-12-24-daemon-reduced-priority.md`

- `ProcessType` `Interactive` is enough, also when the caller is throttled.
- Set `ThrottleInterval` to 1, or use `bootout` and `bootstrap`. Otherwise a restart can
  take 10 s, which is the whole time a command may wait for the daemon.
- A label outlives its daemon. The proof waited after `bootout` until `launchctl print`
  failed before it bootstrapped again; without that wait was not tried.
