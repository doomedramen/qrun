# The built-in daemon

qrun runs jobs through a daemon of its own, which is pueue's daemon compiled into the
`qrun` binary. Nobody has to install, start or configure anything.
([Decision](../decisions/2026-12-24-built-in-daemon.md).)

## Starting

- Every command that needs the queue (`run`, `submit`, `wait`, `status`, `log`,
  `cancel`) starts the daemon if it is not running, waits until it answers, and goes
  on. Nothing is printed about it. `status --watch` is the exception: it only looks whether one runs
  ([status](status.md), "Watching").
- A user has one daemon, and with it one queue, whatever `HOME` says: qrun takes the home folder from the
  user database. A command with another `HOME`, as in a test script or for an agent with a home of its
  own, waits in the same line as all others.
  ([Decision](../decisions/2026-12-24-the-user-names-the-queue.md).)
  - `HOME` counts only for a user whose entry in the user database names no usable folder: there is no entry, the
    folder does not exist (as in some containers), or it is neither theirs nor writable for them (as for many
    system accounts, with `/` or `/dev`).
  - The static Linux build finds the same users as every other program: one who is not in `/etc/passwd`, but in a directory service such as
    LDAP or SSSD, it looks up with the system's `getent`. Where that hangs (it gets 5 seconds) or fails, the command ends with one line, exit 125 (see "Errors"). It
    does not go by `HOME`, because that could be a second queue. No `getent`, or a user that it does not know: no entry, as above.
    ([Decision](../decisions/2026-12-27-the-static-build-asks-getent.md).)
  - While a directory service is off or its server refuses, its users look like users without an entry. On Linux a command then looks for a
    daemon of the user that was started when the entry was there, and uses its queue. Nothing is printed.
    ([Decision](../decisions/2026-12-27-a-daemon-remembers-the-users-home.md).) **`HOME` counts, and can lead to a second queue,** if no such daemon runs, if the command cannot see
    its process (another container, some sandboxes), if an older qrun started it, and on macOS.
  - Another user is another queue, also root with the `HOME` of a user kept, as under some `sudo` settings: jobs
    of the two can overlap. Where `HOME` is the home folder of another user, every command but `instructions` says so in one line on stderr:
    `qrun: HOME is /home/me, the home of another user, but this is the queue in /root: jobs of the two can overlap`.
    With `QRUN_HOME` set it says nothing. `qrun run -- sudo CMD` waits in the user's own line, if `sudo` asks for no password.
  - `QRUN_HOME` is the way to a queue of one's own: there is one more daemon for each `QRUN_HOME`.
  - The cache folder (`QRUN_HOME`, if set) and the daemon's have to belong to the user or to root, and so does a link to one of them. Every other owner
    could run commands as the user, by the queue file. So a command touches nothing there and ends with one line, exit 125 (see "Errors"). That holds for root
    too, also in a container that shares a folder with an ordinary user of the host.
    ([Decision](../decisions/2026-12-29-no-folder-of-another-user.md), also with what is not closed.)
  - Where the user's own folder cannot be written to, as in a sandbox that opens only its own `HOME`, or the
    folder may not be entered: one line, exit 125 (see "Errors"). qrun does not turn to another folder by itself. If it may
    not be entered, `QRUN_HOME` alone is not enough: the config file lies there too, so `QRUN_CONFIG` has to name another.
  - More cases are `cannot lock ...` or `cannot connect to ...`, exit 125, and `QRUN_HOME` avoids each, as the line says: qrun under `fakeroot`, which goes to `/root`,
    a user in a container without a home folder, as under `docker run -u 1234`, and a second account whose home folder in the user database is a shared, world-writable one such as `/tmp`, also with a `HOME` of its own.
- Commands started at the same moment end up with one daemon, never two. The daemon holds a lock for as long as it lives, and a new
  one does nothing before it has that lock
  ([decision](../decisions/2026-12-24-daemon-lifetime-lock.md)).
- The daemon keeps nothing of the command that started it: not its terminal, directory,
  open files, environment, priority, umask, resource limits or ignored signals. One
  exception: as a detached process on Linux (see "How it is launched") it cannot give itself
  back priority (`nice`) or a hard resource limit that the command had given up, and it keeps
  the command's limits on open files, stack and core files.
- `qrun daemon`, which `--help` does not list, is the daemon itself, in the foreground.
  If another one is running it gives up after 5 seconds: one line that says in which file the process id of
  that one is, exit 125.
- It ends by itself once it has held no unfinished task for 10 minutes. Until then it runs
  until it is stopped, the user logs out of macOS, or the machine shuts down. It is not a login
  item: the next command starts it again ("After an upgrade" says why it ends). On macOS it ends sooner if it runs outside the
  login session of a user who is logged in ("The login session on macOS").
- On Linux with systemd a logout ends it too: about 10 seconds after the user's last session has closed, also one
  over SSH, systemd ends the user manager and with it the daemon. A running job is killed (exit 137), queued ones go
  on with the next command. After `loginctl enable-linger` the daemon and its jobs go on after the logout. A
  detached daemon in a container without systemd goes on in any case.
- It is stopped with SIGTERM. Its process id is in `pueue.pid` in its directory. If it runs in another container that
  shares the directory, the number counts only there: here it is another process, or none. So a line that is written where
  nobody knows who will read it names the file, and says that the number counts where the daemon was started.
- On macOS the system asks the user before a program reads in Documents, Desktop, Downloads or iCloud
  Drive, or on a removable or network volume. For a job, `qrun` counts as that program, not the terminal
  or the app that the command came from. So a job can fail there, or wait for the user's answer and hold
  up its group, although the same command works in the shell.
  ([Finding](../research/2026-12-24-macos-protected-folders.md).)
- The same holds for screen recording, and very likely for input monitoring and accessibility: the system asks about `qrun`, and
  once the user allows it, every job of every caller has the permission. Who does not want that denies it and runs the program outside the
  queue; then the program or app that it is started from counts. A flag with which a job is counted as its own program is decided, but not built
  ([decision](../decisions/2026-12-31-a-job-asks-macos-in-its-own-name-by-a-flag.md)).

## How it is launched

- macOS: by launchd, with `ProcessType` `Interactive`. A daemon launched without that
  is throttled, and so is every job in it: 7 to 13 times less CPU than a shell under
  load ([finding](../research/2026-12-24-queued-job-priority.md)). If launchd refuses,
  as it does to a caller inside a sandbox, qrun does not fall back to a plain process: it
  prints one line and exits 125 (see "Errors").
  - The domain is `gui/<uid>`, or `user/<uid>` where the user is not logged in graphically, as
    over SSH (see [below](#the-login-session-on-macos)).
  - The label is `dev.qrun.daemon.` and a hash of the path of the daemon's directory, so
    each `QRUN_HOME` has its own. The definition is `launchd.plist` in that directory.
    Nothing is written to `~/Library/LaunchAgents`.
  - The definition stays loaded after the daemon has ended. The next command starts it from
    there, which launchd allows inside a sandbox too. If it was made by another path of the
    binary, launchd is first asked, under the label with `.trial` added, whether it takes the new
    definition from this caller, and only then the old one is replaced. Inside a sandbox launchd
    refuses, and the old one can still be started.
- Linux: as a transient systemd user unit when a systemd user manager answers.
  Otherwise, as in most containers, as a detached background process, which goes on after the
  `docker exec` that started it has ended.
  ([Decision](../decisions/2026-12-24-systemd-unit-leaves-processes-alone.md).)
  - `XDG_RUNTIME_DIR` leads to the user manager. In a system service with `User=`, in cron and under `sudo -u` it is not
    set. Then qrun looks for the manager in `/run/user/UID`, if that folder belongs to the user, the user has lingering
    enabled (`loginctl enable-linger`), the manager sees the same files as the command (it is in the same mount namespace),
    and no sandbox as described below is around the command. A variable that is set
    stays as it is, also an empty one. A job gets the variable only if its caller had it.
    ([Decision](../decisions/2026-12-29-a-user-manager-nobody-named-counts-only-with-linger.md).)
  - A daemon in the user manager has the user's own groups, and none of the service's extra groups, limits or protections.
  - Without lingering such a command starts a detached daemon, also while the user is logged in: the user manager would
    end with the user's last session. **When a system service ends, systemd kills a detached daemon that was started in it,
    and every job in it, also those of other commands.** The daemon also keeps the service's limits, such as those on
    memory and tasks. The command that starts such a daemon prints one line on stderr: `qrun: the daemon runs inside
    ci.service, and is killed with its jobs when that service ends; after "sudo loginctl enable-linger 1000" the
    next daemon is kept out of that`. If lingering is enabled already, the line ends with `the systemd user manager of this user, which
    would keep it out of that, does not answer`, or `cannot be reached with this XDG_RUNTIME_DIR` if the variable is set to
    something else than `/run/user/UID`. Commands that find the daemon running do not repeat it. Nothing is said in a service that
    leaves its processes alone (`KillMode=process`, as `cron.service` has on Debian and Ubuntu).
  - A service can have files of its own, as with `PrivateTmp=yes`. A job from there might not find its folder under the user
    manager, so the daemon is a detached process in the service, also with lingering. So it is too if qrun cannot tell. The line then
    ends with `a daemon outside it may not see the files that only this service has, such as a /tmp of its own; if no job needs
    those, set XDG_RUNTIME_DIR=/run/user/1000 in the service`, and without lingering also `and run "sudo loginctl enable-linger
    1000"`. With both, the daemon is started by the user manager, and the jobs outlive the service.
  - One daemon serves all callers, and jobs see the files that it sees. If it runs already, outside a service that has a `/tmp` of its own,
    a job from a folder in that `/tmp` is not queued (see [Containers and sandboxes that share a queue](#containers-and-sandboxes-that-share-a-queue)).
  - A user manager that hangs is given up after 10 seconds, and the daemon is a detached process. If the system's own systemd
    does not answer either, the start can take 20 seconds, and the line about the service is missing.
  - The detached daemon is no descendant of the command that started it, also not of a blocked `run` or `wait` that
    starts it again. Some agent harnesses stop a command together with all its descendants, and the daemon and all jobs go
    on then.
    - Only while the daemon starts, before it answers, is it below that command, with `qrun detach-daemon` between them,
      which `--help` does not list. No job runs before that process has ended. If the command is stopped in that moment,
      the next one starts the daemon again.
    - A daemon that ends while it starts is reported at once, also if it has logged no reason.
    - ([Decision](../decisions/2026-12-25-a-parent-for-a-daemon-that-starts.md).)
  - Where qrun uses systemd, it needs systemd 243 or newer.
  - Some sandboxes kill everything in them when their command ends, also a detached daemon and its jobs. Those that Claude
    Code and Codex put around each command on Linux are of this kind. A systemd user manager does not answer in them, also
    on a host that has one. A daemon that already runs outside is used. If none runs:
    - Where qrun is certain that the daemon would be killed when this command ends, it starts none: one line, exit 125
      (see "Errors"). That is so when qrun itself is the command that bubblewrap (`bwrap`) runs with the options
      `--die-with-parent` and `--unshare-pid` (or `--unshare-all`), or when it is process 1 and the kernel kills it when
      its parent ends.
    - Where such a `bwrap` is further up, qrun cannot tell a whole session in one sandbox, in which all works, from a shell
      around this one command. It starts the daemon, and prints one line on stderr: `qrun: the daemon runs inside
      this sandbox, and is killed with its jobs when the sandbox ends; if that is when this command ends, qrun has to be
      allowed to run outside the sandbox (ask the user if you cannot do that)`. Commands that find the daemon running do
      not repeat it.
    - An ordinary container, a CI job, WSL or a login over SSH has no such sign, and the daemon is started without a word,
      unless the CI job runs in a system service (see above).
      But when process 1 of a container ends, everything in it is killed. So a `submit` that is itself process 1
      (`docker run IMAGE qrun submit ...`, also through a shell that replaces itself with the command, as `bash -c` does with
      a single one, and `sh -c 'exec qrun submit ...'`) starts none: one line, exit 125, that
      tells to use `qrun run`. `run` works there, because its job has ended when it does, and so do the
      other commands. With a shell, an init program or a harness as process 1 nothing is refused or said.
    - Not recognised, so that **`submit` prints an id and the job is lost**: Codex with a `/proc` of its own, if qrun is
      not the whole command (`cd DIR; qrun submit`, `2>&1`, a pipe or `timeout`); bubblewrap with its options in a file
      (`--args`); a sandbox made without bubblewrap. It takes a sandbox that can write to qrun's folder. Let qrun run
      outside it. Also a container whose process 1 ends with the `submit` that it started, as with
      `docker run --init IMAGE qrun submit ...`, and with `docker run IMAGE sh -c 'qrun submit ...'` on Debian and Ubuntu,
      whose `sh` (dash) stays process 1. Use `qrun run` there. And a daemon that already runs in another sandbox or container and
      can be reached from here: it is used without a word, and when that sandbox ends, the job is killed (exit 137). The same
      goes for a daemon that already runs in a system service.
    - ([Decision](../decisions/2026-12-25-no-daemon-where-the-sandbox-kills-it.md).)
  - `qrun daemon` itself is not to be process 1 of a container. Nobody has to start it by hand, but if it is, a job that
    leaves something running gets `result unknown (exit 125)` in place of its own result. With an init program as process 1
    (`docker run --init`) it has its own.
  - systemd does not end what the jobs have started when the daemon ends. What ends then is the
    same on every system (see "What a job leaves running" and "After a crash").
  - When the *kernel* ends a job because memory is short, the daemon and the other jobs go on.
  - What ends the whole control group of the unit ends the daemon and the running jobs of all groups, because they are all in that one. `systemd-oomd`, part of the
    desktops of Ubuntu and Fedora, works like that, and acts before the kernel does. Each of these jobs is then `killed (exit 137)`, and the line
    gives no reason. Queued jobs stay queued and run once the next command, or a `run` or `wait` that still waits, has started the daemon again.
    ([Finding](../research/2026-12-30-what-the-daemon-holds-for-everybody.md), part 3.)
- Nothing is launched when the system does not permit the command to use the daemon's socket or secret, as in
  most sandboxes: a daemon may well be running, and another one would not help (see "Errors"). A socket that
  nobody listens on, or none at all, is a daemon that does not run, and it is started.
- A start never stops or replaces a daemon that runs, whichever `qrun` binary started it. If one still runs
  that cannot be reached, because its directory was deleted or moved, or the files in it were deleted, qrun starts no
  second one beside it: it waits 10 seconds for its end, then exits 125 with one line: `process 123 still runs as the
  daemon, but cannot be reached: its files may be gone, or it is slow to start (try again; if that does not help, kill 123
  ends it and its jobs, and the next command starts a new one)`. A daemon that has not taken its lock yet looks the
  same. To try again is enough for that one, and does no harm beside the other.
  - **The folder was moved** (the daemon's own, or the whole `QRUN_HOME`): the daemon goes on in it, with its queue. No command makes the
    folder again at the old path, so it can be moved back at any time, also during those 10 seconds, and all goes on. The line
    is then: `process 123 still runs as the daemon, but its folder was moved to /new/daemon: move it back, or set QRUN_HOME=/new to use its queue
    there; kill 123 ends it and its jobs that run, the queue stays in that folder, and the next command starts a new daemon here with a queue
    of its own`. `QRUN_HOME` is named only if it is set and the folder still has the name `daemon`. (See "Where the daemon works".)
  - The line has the number and the `kill` only if qrun knows that process as this daemon. One in another container that
    shares the directory has another number there, and here that number is somebody else's. The line is then: `a daemon still runs,
    but cannot be reached: its files may be gone, or it is slow to start (try again; if that does not help, it has to be ended
    where it was started, perhaps in another container: its process is not known here)`.
  ([Decision](../decisions/2026-12-24-launch-details.md).)
  - On macOS launchd knows that process. On Linux, with systemd and without, qrun looks for it in `/proc`: a process of
    the same user that is a `qrun daemon`, was started for this directory, and sees the same folder there.
  - **On Linux it is not found, and a second daemon starts**, where the command cannot see the process or may not look
    at it: from another container or a sandbox with process ids of its own, from a sandbox with a user namespace of its own,
    or if the daemon has privileges that the command lacks. Also if the program was renamed to something
    other than `qrun` or `qrun-...`.
  - ([Decision](../decisions/2026-12-25-a-lost-daemon-is-found-in-proc.md).)

## Where the daemon works

- The daemon stays in the folder that it was started in: that is its working directory, and it names every file from there. Whatever
  becomes of the path, it reads and writes its queue, its logs and its records in that folder and in no other. So no job runs twice and no queue is lost when
  - the folder is moved, and a person makes a new one at the old path or puts another queue there;
  - `QRUN_HOME`, or a link in it, or the home folder is a link that is turned to another folder. Each folder then has its own queue and its own daemon.
    The jobs of the first one go on, and are found again with a `QRUN_HOME` that leads to its folder.
- After a move the queue can be used where it is now, with a `QRUN_HOME` that leads there. The daemon ends itself there when it is idle.
- A `run` or `wait` that goes on while `QRUN_HOME` is moved away waits until it is back. It makes no folder for its log at the old path.
  If a link is turned under a `run`, it ends with `task ID is gone (cancelled or already removed?)`, exit 125, but its job goes on in the first
  folder: do not run it again, use `wait` with a `QRUN_HOME` that leads there.
- What the daemon says of a file, as in `daemon.log` or in the line about a queue file that cannot be read, has its path without links. A command names
  it by the path that it was given.
- Jobs know nothing of this folder: each runs in the directory of its caller.
- A daemon of a qrun from before 2026-12-30 looks up the path each time. Until it has ended, the queue of another folder is lost if a link is
  turned to that one while the old daemon has jobs (seen on macOS), and it saves its queue into a folder that somebody makes by hand at its old path.
- A disk that is taken away by force (macOS): the daemon ends when it cannot save its queue. A job that ends meanwhile is then `killed (exit 137)`, whatever its own
  result was, and a queued one runs once the disk is back and a command is used. If the daemon had nothing to save, it lives on without its files, and the line
  above names the `kill`. A command that is used while the disk is away starts a daemon in the folder under the mount point, and that
  one is in the way when the disk is back: the line names it too.

([Decision](../decisions/2026-12-30-a-daemon-stays-in-its-own-folder.md).)

## Jobs

- A job runs in the directory and with the environment of the `run` or `submit` that
  queued it, never with those of the command that happened to start the daemon.
- The queue file, `state.json` in the daemon's directory, holds the whole environment of each job as plain text, tokens included: the daemon needs it to start the job, also after a
  restart. It goes with the task: when the result is collected, when the job is cancelled, or by [pruning](log.md#pruning), 7 days after
  its end at the earliest. The directory has mode 0700 and the file the usual one, so other users cannot read it, but root and a backup can. The saved
  logs do not hold the environment. `daemon.log` does not either, but it has the command line of each job that was started, and is not pruned.
  [Using qrun](../using.md#secrets) says so to the user.
- On macOS a queued job has the same priority as a process in an ordinary shell.
- On macOS a job's limit on open files (`ulimit -n`) is `kern.maxfilesperproc`, the most the
  system lets one process open, and not launchd's default of 256. On Linux it is what
  systemd gives a user unit, or what the command that started a detached daemon had.

## The processes of a job

When a job is cancelled or killed, all of its processes are ended (SIGKILL), and none is alive when the next
job takes its place. These are

- the process group of the job;
- what a process of the job has started, also in a process group of its own, as long as the one that started it
  lives. `timeout` below a shell and cargo-nextest make such groups;
- every process group that a process of the job leads.

What has a session of its own (`setsid`) has detached itself and is never ended, nor is anything it starts.
Nor are a job that this one has queued, a job that runs beside it, or the daemon of another `QRUN_HOME`
that it has started.

On Linux, `su USER -c CMD` and `runuser USER -c CMD` give CMD a session of its own. So CMD goes on beside the next job when
the job is cancelled or the daemon ends. `runuser -u USER -- CMD`, `sudo -u USER CMD` and `setpriv --reuid=USER CMD` do not, and
are ended with the job if qrun runs as root. For anybody else, what runs as another user cannot be ended.

Not found is a process that has left the job's groups and whose parent has ended, as a program does that makes itself
a daemon. ([Decision](../decisions/2026-12-24-which-processes-belong-to-a-job.md).)

Nor is work that a server does for the job, such as a container: see
[below](#work-that-a-server-does-for-a-job).

A group whose processes start the next one and end, over and over, is ended as well, however short they live.
([How, on macOS](../decisions/2026-12-29-a-process-on-macos-is-stopped-once-no-call-is-under-way.md).)

While it is ended, nothing of the job goes on, and its first process ends last, or on macOS together with what is left
of its process group. ([Decision](../decisions/2026-12-25-a-job-is-ended-from-the-outside-in.md).)

### Where `/proc` hides processes

Shared and hardened Linux machines mount `/proc` with `hidepid=1`, `2` or `ptraceable`, so that a user sees only their own processes. There a job
is ended as everywhere else, by `cancel` and after a crash. ([Decision](../decisions/2026-12-29-a-boot-is-also-known-by-its-pid-namespace.md).)

- It makes no difference if of two processes of a user only one may see all (the `gid=` of the mount, for example).
- In a container one case is left: the daemon was killed, the first process of its job has ended since, something of the job lives on, and no process
  of the user is older than the job. Then qrun cannot tell whether the container was started again. It ends nothing, and no job starts before
  that is gone, with the line of "After a crash".
- Hidden is what the job has started as another user (`sudo`), a setuid program, also one that the user may end, and a process of the same user with
  another primary group (`newgrp`). In the job's process group it is treated like any program: ended if the user may end it. Outside of it, below
  `timeout` in a shell or alone in a group of its own (`set -m; PROG &`):
  - After `cancel` it goes on beside the next job, and nothing names it. `timeout` and what it has started are ended if the user may end them; a
    setuid program that leads its own group is not, although it would be without `hidepid`.
  - After a crash no job starts before it is gone: one line, exit 125, as in "After a crash". It names the process group, with
    `sudo pgrep -lf -g N` and `sudo kill -s KILL -- -N`. Without `sudo`, `kill` ends only a part of the group and does not say so, and the next job then starts
    beside the rest. Until the group is gone, what qrun can stop of the job stays stopped. This too is so for a setuid program that would be ended without `hidepid`.
    It needs Linux 5.3 and a kernel that names the children of a process (`/proc/PID/task/PID/children`, as those of Debian and Ubuntu do), and the process
    that has started the hidden one must live. Nor may a filter of the container refuse `pidfd_open` (seccomp).
    Otherwise nothing names it, and the next job starts beside it.
- The daemon of an older qrun ends the process group of its job only. It goes away by itself (see [After an upgrade](#after-an-upgrade)).

A command in a PID namespace of its own that sees the `/proc` from outside (`unshare --pid --fork` without `--mount-proc`) cannot use the
numbers of the processes there. After the crash of a daemon that ran outside:

- It ends nothing, and no job starts before the job is gone: one line, exit 125, which says to run `qrun status` outside of the namespace. That ends the
  job as after any crash.
- With `hidepid`, `/proc` can hide all that runs outside, so the line comes also if the job is gone. `qrun status` outside helps then too.

The other cases with two PID namespaces are [below](#containers-and-sandboxes-that-share-a-queue).

Where `/proc` is not mounted, no daemon starts: one line, exit 125. Where only the boot id is hidden (`/proc/sys/kernel/random/boot_id`), and
with it both marks of the start of the system, `cancel` ends the process group of a job only, and after a crash no job starts before that
group is gone.

### Containers and sandboxes that share a queue

On Linux, containers can share a `QRUN_HOME` in a volume, and a sandbox can reach the daemon outside of it. One daemon serves them all, and every job runs where
that daemon runs, with its files and its process ids. ([Decision](../decisions/2026-12-30-containers-share-a-queue-only-with-the-same-folder.md).)

- **`run` and `submit` need the same folder on both sides**, at the same path: a volume or a folder of the host that both have. Otherwise nothing is queued, also if the same
  command is in the queue already: one line, exit 125: `qrun: not queued: the daemon runs outside of this container or sandbox, or in another one, where /work is not this folder: run this from a
  folder that both have at the same path, or set another QRUN_HOME (its jobs can overlap those of this queue)`.
- Two containers that share only the folder have programs of their own. The job is queued, and one more line on stderr says so: `qrun: the daemon runs outside of this container or
  sandbox, or in another one: the job sees this folder, but the programs and other files there`.
- Nothing is said in a sandbox that shows the folder and the `/usr` (or `/nix/store`) of the host, nor after `docker exec` into the container of the daemon. In `/` itself only the second counts.
- What counts is the folder that the daemon has at that path now. If the folder was replaced on the host since (`mv p p-old; mkdir p`), a new container has another one than the daemon.
- **If the next daemon runs elsewhere**, a queued job whose folder is another one there does not run: `qrun: task 1 cannot start in /work: the daemon that ran when this was queued has ended, and the
  one that runs now is in another container or sandbox, or outside of one, where this is another folder; run the command again`, exit 125. A container or a machine that was started again goes
  on with its queued jobs, one that was replaced with those whose folder is in a volume. The exceptions are under "Queued jobs that are given up" below.
- `wait`, `status`, `log` and `cancel` work from everywhere. `cancel` ends all of [the job's processes](#the-processes-of-a-job): where it cannot find them itself, the daemon does it.
- **After a crash** of the daemon, a command from another PID namespace cannot end the job. No job starts before it is gone: one line, exit 125, `a job of a
  daemon that died may still run in another PID namespace, such as that of another container; no job starts before it is gone: run qrun status where that daemon ran, which ends the
  job, or end that container`.
- A container that was started again, or replaced by a new one on the same volume, goes on at once: the jobs of the old one ended with it.
- What a job has detached (`setsid`) can bring the line about the crash too, if it still has the output of the job and a job was running at the crash. What the line says helps then as well.

Queued jobs that are given up, with the line above, although their folder may be the same one. All of them need a new daemon: as long as the old one lives, its jobs run.

- **A container whose `/` is `fuse-overlayfs`** (some rootless Podman and Docker) was started again: it loses the jobs whose folder is in its own `/`. Nothing there says that it is the same container.
  Those from a volume run.
- The new daemon is in another container, or in a new one that replaced the old, or one of the two ran outside of containers, and
  - the disk of the folder has another name since the machine was started again (`/dev/sdb`, now `/dev/sdc`): it can as well be a copy;
  - or the folder was renamed on a file system with snapshots, such as btrfs.
- The folder is on a network or FUSE mount whose source has no `/` (such as sshfs `host:`), and that was mounted again before the next daemon started.
- On a machine without containers: the disk got another name while the machine ran (unplugged, and plugged in again), the folder now lies elsewhere in a btrfs file system, as after a start from another
  snapshot, or somebody gave its ZFS dataset or its file server another name. After a restart that only gives a disk another name all jobs run, also with btrfs.

Not covered:

- Only the folder is compared, not what the command names. A link in it that leads out of it, or a path outside such as `/etc/x` or `../x`, is that of the daemon's container: `run -- cat link/name` can print
  the file of the other one, `ok (exit 0)`. At most the line about other programs is a hint.
- What is mounted inside the shared folder, such as a volume at `/work/node_modules`, is that of the daemon's container for every job, without a word.
- For the next daemon, a sandbox inside a container that shows the `/` of the container is that container. If it has a `/tmp` of its own, a job queued from there can run in the `/tmp` of the container.
- A job is noticed after a crash from another PID namespace by its stdout and stderr. One that has given up both in all of its processes (`exec PROGRAM >FILE 2>&1` as the whole job) is not, and
  the next job starts beside it.
- A daemon that was itself started in a PID namespace with the `/proc` from outside cannot find its own jobs. `cancel` ends the process group of the job only. After a crash no job
  starts beside the old one: one line, exit 125, which says to end what the job runs, or the PID namespace.
- With the daemon of an older qrun nothing of this section holds, and jobs can overlap or run with the files of the other container. It ends by itself (see [After an upgrade](#after-an-upgrade)).
- An older `qrun` command beside a new daemon does not ask for the folder, so its jobs can run with the files of the other container. Jobs that an older qrun has queued do not say which folder they
  were queued from, so the next daemon runs them wherever it is. Use the same version in all containers.
- Two disks with the same content, one a copy of the other, that swap their names when the machine is started again: a queued job can run in the copy.
- Containers whose `/` is not an overlay and that have a boot id of their own (systemd-nspawn, LXC) look like one machine that was started again: a job queued from a folder in memory, such as `/tmp/x`,
  or from a copy of a disk can run in the folder of the other container at that path.

### Work that a server does for a job

The processes of a container are started by Docker's own daemon, not by the job. The job is only the client, `docker run` or
`docker exec`. When the job is cancelled or killed, or qrun's daemon crashes, the client is ended and the container goes
on, beside the next job, and for ever if it hangs. qrun cannot end it and does not mention it. `--init` does not change that. The
same is to be expected of any other server that works for a job.

- The way out: name the container, `qrun run -- docker run --rm --name NAME ...`, and end it with `docker kill NAME`. Once the
  container runs, do that instead of the `cancel`: `docker run` ends with its container (`failed (exit 137)`), so the next job
  does not start beside it. After a `cancel` or a crash it ends what was left.
  - A job that is still queued has no container yet and needs the `cancel`: `docker kill` says `No such container`, and the
    job runs later.
  - Without `--rm` the ended container keeps its name, and the same command fails with `Conflict` (exit 125).
- A job that ends by itself is no problem: `docker run` without `-d` ends after its container.
- `timeout 600 docker run ...` sends SIGTERM, which Docker passes on to the first process of the container. That one ignores
  it unless it handles it. Then the job holds its place until the container ends by itself, and is `failed (exit 124)`.
  - `timeout 600 docker run --init ...` ends the container in time, unless the program in it ignores SIGTERM on purpose.
  - `timeout -k 10 600 docker run ...` ends such a job, but only the client: the container goes on beside the next job.

([Finding](../research/2026-12-27-where-two-jobs-still-overlap.md), part 1.)

## What a job leaves running

A job is over when its first process ends. A server or a watcher that it started and left running would
disturb the next job, so it is ended with the job.
(Human, 2026-12-24, [decision](../decisions/2026-12-24-review-pack-recommendations.md);
[details](../decisions/2026-12-24-how-a-finished-job-is-cleaned-up.md).)

- As soon as the first process has ended, whatever its exit code, what is left of the
  [processes of the job](#the-processes-of-a-job) is killed (SIGKILL), as `cancel` does: its process group, and
  what that has started. This also happens when no other job waits.
- The next job that takes the place of this one in its group does not start before they are gone. A job that runs
  beside it is not touched.
  - Gone means that a process holds nothing any more, such as a port or a lock. On macOS, one that is ending runs nothing
    more but holds these for some milliseconds longer, and the next job waits for that too, also after a crash. One
    that is still ending after 3 seconds holds nothing up.
    ([Decision](../decisions/2026-12-26-a-process-that-is-ending-is-waited-for.md).)
- The result of the job is that of its first process. Nothing is printed about what was ended.
- A process that has left the process group, and whose parent has ended, is not ended and holds nothing up, also
  when the daemon ends, however it ends. A job that starts something
  on purpose that outlives it detaches it this way: with `setsid -w sh -c 'CMD &'` on Linux, or with
  `set -m; CMD &` in a script for `sh` on macOS. `nohup` or `&` alone is not enough.
  - On Linux, `setsid CMD &` works only if the job goes on for a moment. If it ends before `setsid` has made the
    session, `CMD` is killed with it.
  - If the job is cancelled or killed while the shell that ran `set -m; CMD &` lives, `CMD` is ended with it:
    it looks just like what `timeout` does. `set -m; (CMD &)` detaches it from that, too.
- What cannot be ended within 3 seconds, such as a program that runs as another user, is left alone and
  holds nothing up. One line in the daemon's log names its process group. The other processes of the job are ended all the
  same. The line is written only if it is still there up to half a second later: the last signal may have been sent just then.
  If the last signal was sent just as the 3 seconds were over, a process in the job's process group that is still ending is
  waited for in this half second too, and not named. One that was already seen ending when they were over is not waited for
  any longer. After that the next job starts in any case. On macOS, a process outside the group that is still ending at the
  end of the half second is named.
  In all this time the daemon starts no job in any group and answers no command. The 3 seconds are the limit for all jobs
  that end together, not for each one: each gets its share, and those that were late get what the others did not need.
  Only when the queue cannot be saved do the 3 seconds count again for each of these jobs. The daemon ends then anyway.
  ([Decision](../decisions/2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md),
  [the time that is left](../decisions/2026-12-26-late-jobs-get-the-time-that-is-left.md).)
- None of this waits for a program that has nothing to do with the job, such as one that macOS is slow to start.
  ([Decision](../decisions/2026-12-29-the-list-of-processes-on-macos-waits-for-none-of-them.md).)
- ([How](../decisions/2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md).)

## Sandboxed agents

The daemon runs outside the sandbox of the agent that calls qrun, and so do its jobs.
That keeps one agent's sandbox from trapping another agent's job.

By default the sandboxes of Claude Code and Codex keep qrun from its daemon, also when the
daemon runs ([finding](../research/2026-12-24-agent-sandboxes.md)). To use qrun there, the
user lets the command `qrun` itself run outside the sandbox. The README gives the setting
for each harness, and [Agents and sandboxes](../agents.md) says what it opens: `qrun run -- ANYTHING` then runs anything with
the user's full access.

Where that is not done, a command ends at once with a line that says so (see "Errors"). `status` needs only the
socket, so it works where a sandbox closes just the files.

A sandboxed agent that can reach the daemon's socket can do the same. In Codex with
network access on, nobody has to allow that ([Agents and sandboxes](../agents.md) says so). The daemon's directory
has mode 0700, which keeps out other users, but not an agent that runs as the same user. qrun does not refuse such a caller
([decision](../decisions/2026-12-31-sandboxed-callers-are-not-refused.md)).

## When the daemon goes away

- The queue is kept on disk. The next command starts the daemon again, jobs that were
  queued stay queued and run in order, and no group is left paused. qrun itself never
  pauses a group, so any command that finds a paused one resumes it.
- A command that is under way at that moment starts the daemon again and carries on.
- A job that was running when the daemon was stopped (SIGTERM) is killed with it, with all of
  [its processes](#the-processes-of-a-job), and is reported as killed (exit 137).
- A `run` or `wait` that is blocked at that moment starts the daemon again and goes on
  waiting.

## When the queue cannot be saved

The daemon saves its queue at every change. If it cannot, because the disk is full, for example:

- **`run` and `submit` queue nothing**: one line that begins with `qrun: not queued:` or `qrun: cannot
  write`, exit 125. The job never runs, also not later. If it had started before it could be taken back,
  also if it has ended by then, it counts as queued like any other. If the command cannot tell, which takes a
  daemon that is lost or a pause of seconds at that moment, the line begins with `qrun: the job may have run, or
  may run later` instead, exit 125 ([decision](../decisions/2026-12-25-not-queued-only-when-certain.md)).
  - So it does when the daemon ends after it was given the job and no other can be started, which is likely while
    the queue still cannot be saved. And when the daemon is lost before it has answered, the next one does not have
    the job, and the job cannot be queued again either
    ([decision](../decisions/2026-12-25-doubt-about-a-job-is-kept.md)).
  - If the command dies while it takes the job back, it has reported nothing, and the job may be left in the
    queue. It then starts after at most 10 seconds more than its turn. The same command attaches to it only if
    the daemon has saved it, or can save it now. Otherwise the job may be lost with the daemon: no id, but the line
    `qrun: the job may have run, or may run later`, exit 125, and nothing is queued.
- **`cancel` of a queued job does not cancel it**: one line, exit 125, and the job stays queued
  ([cancel](cancel.md), "Details").
- **When a job starts or ends at that moment, the daemon ends**, and with it every other running job. That
  is what pueue does. Until the queue can be saved again, every command that needs the daemon ends with
  one line, exit 125. After a job was given to the daemon, that is the line `the job may have run, or may run later` above. If the disk is full,
  the line ends with `if the output of a job filled the disk, delete it in PATH: qrun wait ID still gives the result`. `PATH` is `task_logs` in the daemon's directory.
- **Once it can be saved again, the next command goes on**, with nothing to repair. Jobs that were queued
  are still there and run.
- **A job that had ended keeps its own result**, and the jobs that ended with the daemon are reported as
  killed (exit 137). For this the daemon notes the results that it could not save, and keeps 64 KB of the
  disk for that.
- **The reason in these lines names the folder**, also in those of `cancel`: `the daemon cannot write to PATH (is the disk full?)`. It is a
  question, because the daemon does not say why it could not write. Any other reason is given in pueue's own words.
- **A result that could not be noted either is unknown**: `qrun: task 12 result unknown (exit 125), ...`.
  A job may then have done all of its work. It is never reported as killed or as failed.
- **A log or a result that cannot be saved** when a job is collected, also because `logs/` cannot be written to, hides
  no result: `run` and `wait` print their report as always and end with the job's own exit code. One line on stderr comes first:

  ```
  qrun: task 12 has run and ended (exit 0), but its log is not saved: cannot write PATH: No space left on device (os error 28); do not run it again for that: the output is in FILE, and qrun wait 12 saves it once that is possible, for example once there is room; if the output itself filled the disk, delete that file
  ```

  - The task stays in the daemon, and `FILE`, usually the daemon's own file, is the one that the result line names too.
    Each `wait` prints the same until the log can be saved. Like any finished task that nobody has collected, it is removed after
    7 days ([log](log.md), "Pruning").
  - Once `FILE` is deleted its room is free, the output is lost, and `qrun wait 12` still gives the result. qrun does not
    do that by itself. Emptying it instead (`: >FILE`) does not always free the room of a full APFS disk. While something that the
    job has detached still has the file open, the room stays taken.
  - `log` and `cancel` print only this line, exit 125.
  - A job that did not run has no output, so its line is shorter: `qrun: task 12 has ended without a run (exit 125), but that is not
    saved: ...`.
- **Collecting needs no room for a second copy** of the output where `logs/` is on the same file system as the daemon's folder: see
  [log](log.md), "Saved files".

([Decision](../decisions/2026-12-24-results-the-queue-file-lacks.md), [another](../decisions/2026-12-29-a-log-that-cannot-be-saved-hides-no-result.md) on the log.)

## After a crash

When the daemon dies without stopping its jobs (`kill -9`, out of memory, a bug), the job
it was running is ended as well, at the latest when the next command starts the daemon
again. It is reported as killed (exit 137): its own exit code can no longer be known. No
queued job starts before the processes of that job are gone, so jobs never overlap.
Queued jobs are kept, as above.

- If the daemon ended by itself without stopping its jobs (a bug), and the job had ended too before the next
  command, its result is unknown (exit 125, see "When the queue cannot be saved").
- A job that had started never runs a second time, also when the daemon died before it could
  save that it had started the job.
- All of [its processes](#the-processes-of-a-job) are ended, the same ones that `cancel` ends. One case cannot
  be promised: if the job's own process group has ended between the crash and the next command, what it
  had started in another group is not found any more, and goes on.
- A container that the job had started goes on, beside the next job. End it with `docker kill NAME`
  ([more](#work-that-a-server-does-for-a-job)).
- What a job that had already ended left running was ended with it. If the daemon died just before it did
  that, the next daemon does it, as for the job that was running. If the dead daemon had begun with it, the job
  keeps its own result. What had left its process group, or could not be ended, is not touched and holds nothing up.
- A process that has nothing to do with qrun is never ended, also when it has been given a
  process id that an old job had.
- The job is reported as killed also when the first start after the crash ends it and then fails.
- If the processes of the job cannot be ended within 3 seconds, no job starts: one line, exit 125 (see
  "Errors"). The next command tries again. The same holds if qrun cannot tell whether the processes are
  those of the job: it does not end them then. The line names the process group and says what to do: look
  at it with `pgrep -lf -g N`, then end it with `kill -s KILL -- -N`, with `sudo` if needed. Where Linux
  has no `pgrep` (a small container), `grep -w "^NSpgid:.N" /proc/[0-9]*/status` names the processes of
  group N, and `/proc/PID/cmdline` says what each one runs. For a process that the job has started in
  another group, the line names that process: `ps -p N`, then `kill -s KILL N` (its group where
  [`/proc` hides it](#where-proc-hides-processes)). Until it is gone, every command that
  needs the queue prints the line, and what the process was found through stays stopped, with all of the job's own
  process group.
- A job that runs a setuid program which the user may end (`top` on macOS) is ended like any other. One that
  runs a program as another user (`sudo`) is a case for that line: the rest of the job is ended, and that program is not.
  ([Decision](../decisions/2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md).)
- Several jobs that were running have the 3 seconds together, shared in the same way. So one that takes long, hangs while
  it ends, or cannot be ended does not use up the time of the others, and these are ended in the same try. What finished jobs
  have left can take 3 seconds more.
  ([Decision](../decisions/2026-12-26-late-jobs-get-the-time-that-is-left.md).)
- A job sees nothing of what qrun does for this. A job that cannot be recorded, because the
  daemon's directory is full or its `jobs/` was deleted, does not run: it is `not started`, exit 125, and
  the line with the reason gives the shell's own error and says what to do: if the directory was deleted, stop the daemon
  with `kill` (its process id is in `pueue.pid`; if it was started in another container, the number counts only there). If
  the disk has no room for that reason either, or the command is an older qrun, it is `failed (exit 125)`.

([Decision](../decisions/2026-12-24-end-jobs-of-a-dead-daemon.md),
[setuid programs](../decisions/2026-12-24-setuid-programs-and-the-kept-queue-file.md).)

## The login session on macOS

A job can use the login session of the user, such as the keychain and dialogs, only if the daemon runs in it, in the domain `gui/UID`. While the user is not
logged in graphically there is no such domain, and the daemon is started in `user/UID`. That is so for somebody who works over SSH only, and for a moment at each logout
and login. There `launchctl managername` prints `Background` in a job, not `Aqua`, and a `git push` that needs the keychain fails with `-25308`.

If the user is logged in and the daemon is outside, it gets inside without losing a job
([decision](../decisions/2026-12-30-a-daemon-outside-the-login-session-ends-sooner.md)):

- It ends by itself 10 to 20 seconds after its last unfinished task, and the next command starts it inside. Ids, results and what a job has started in a session or group of its
  own stay. While a job runs or waits, it stays where it is.
- Until then each `run` and `submit` queues its job and prints one line on stderr. `status` and the other commands do not. The daemon of an older qrun stays for
  its 10 minutes, and the line says that.

  ```text
  qrun: jobs cannot use your login session (the keychain, dialogs), because the daemon was started outside it; once no job has run or waited for 20 seconds, the next qrun command outside a sandbox starts it inside
  ```

- If launchd does not take the daemon inside, because the caller is in a sandbox or the session is only just beginning, it is started outside again, if the
  definition was made by the same path of qrun; otherwise the command ends with exit 125 until one outside a sandbox has run.
- Where the user is not logged in graphically, nothing is printed, and the daemon stays for 10 minutes as everywhere.

What counts is the user of the daemon, not the caller or who is at the screen:

- A command over SSH, while the same user is logged in at the Mac, uses the same daemon, inside. Its jobs can use the keychain, which the SSH session itself
  cannot, and a dialog appears on the screen of the Mac.
- While another user is on the screen (fast user switching), the session of the first one goes on, so its daemon stays inside. A dialog waits there.
- Screen sharing shows the session at the screen, or one of its own for another user, who then has a daemon inside that.
- A keychain that is locked stays locked for a job too.

## After an upgrade

The user has nothing to do. A daemon that an older qrun started finishes the jobs it holds,
also new ones that newer commands give it, and ends by itself when it is idle. The next command
starts the new one. ([Decision](../decisions/2026-12-24-daemon-ends-itself-when-idle.md).)

- No command stops, signals or replaces a daemon that lives, whatever its version and whether
  or not it holds jobs. The jobs may be those of other agents.
- A daemon whose directory was deleted does not end by itself, because it can no longer
  be asked what it holds. It finishes its jobs and stays until it is ended by hand. Until then every command that
  needs the daemon ends with exit 125 and names it (see "How it is launched"). One whose directory was moved ends when it is idle, like any other; one
  of a qrun from before 2026-12-30 does not.
- What the daemon does (how a job is started, for example) is as in the older version until
  the new one runs. So an older daemon that is stopped may end only the process group of its job.
- What a finished job left running under a daemon of an older qrun, which did not end it yet, is ended when the new
  daemon starts.
- If the running daemon holds another version of pueue that this qrun cannot talk to: one line
  that says so, and that it ends 10 minutes after its last job, exit 125. Its queue is not touched.
- A `run` or `wait` from before the upgrade goes on as ever. If the daemon goes away during that time, it starts the next one from
  the file that is now at the path that it was started from itself:
  - On Linux that is the file itself, not a link that led to it: if an upgrade turns the link to another file, the old file is started if it is
    still there, and if not, the command ends as for "Nothing" below.
  - A newer or older qrun: that one runs as the daemon, and the command goes on waiting.
  - A qrun whose daemon it cannot talk to: the line of the point above, exit 125. A queued job stays in the queue, and goes on with the next command
    of the qrun that is installed now. Until such a command comes, nothing in the queue starts.
  - Nothing, a folder, or a file that cannot be run: one line, exit 125, and a queued job stays in the queue: `qrun: the daemon is not
    available: cannot start PATH: No such file or directory (os error 2); it was replaced or removed since this command began, log ...`.
  - Another program: on Linux the file is asked for its `--version` first, if it is not the one that the command itself runs. If the answer does
    not begin with `qrun `, or takes more than 5 seconds, it is not started as the daemon: `PATH does not answer as qrun; it was replaced or
    removed since this command began`, exit 125, and a queued job stays in the queue.
  - macOS does neither of the last two: it has launchd start whatever is at the path, and the line comes after 10 seconds and does not name
    the path: `no answer in 10s: cannot connect to ...`, exit 125. A queued job stays in the queue there too.
- A queue file (`state.json`) that the daemon cannot read, because it is damaged or in another format, is
  kept as `state.json.unreadable-YYYYMMDD-HHMMSS.UUUUUUZ` in the same directory, and never deleted. The
  daemon starts with an empty queue, and the command that started it prints one line on stderr: `qrun: the
  queue could not be read and is empty now; the old file is kept as PATH`. Later commands print nothing
  about it.
  - The kept file holds the environment of the jobs in it, tokens included ("Jobs"). Nothing in qrun reads it again, so it can be deleted by
    hand once nobody needs it.
  - Jobs that a dead daemon left running are ended as after any crash. The ids go on, so no new job gets
    the id of one in the kept file.
  - If the daemon renames the file and then fails, that line comes before the one with the error.
  - If the command that started the daemon was ended before it could print the line, nobody else prints it. When
    the queue is empty and should not be, look for `state.json.unreadable-*` in the daemon's directory
    (`~/.local/state/qrun`, or `daemon/` in `QRUN_HOME`). `qrun wait ID` for a job of that queue names the
    files too.
  - A missing queue file is an empty queue, and nothing is printed.
  ([Decision](../decisions/2026-12-24-setuid-programs-and-the-kept-queue-file.md).)

## Errors

- The daemon cannot be started or reached: one line with the reason and the path of the
  daemon's log, if there is one, exit 125.
  - A `run` or `wait` that has seen its task adds that the job may go on or has ended ([run](run.md), "Errors").
  - `wait` and `log` need no daemon for a job that was collected before: they print its saved result as ever, whatever
    the reason. For a task that was cancelled before it ran they give the error: it may still be in the queue.
- The daemon is alive but does not answer (frozen): a command gives up on an answer after 5
  seconds, tries again for 10 more, and then ends as above, after about 20 seconds in all. On macOS it is after 10 when so many
  commands have asked (more than 100) that the system refuses the next connection. Linux lets a command wait for a free place
  among those connections (from about 1000 on); it gives up on that after 5 seconds too, and then the same applies.
  It never starts a second daemon beside one that is alive, and never deletes or empties that one's log.
  Every try leaves a warning in the log, so the pauses between them grow to a second: less than 10 KB for
  one command.
  ([Decision](../decisions/2026-12-24-client-time-limit-and-lock.md).)
- The daemon is alive but its socket or `shared_secret` is gone, because its directory or the files in it were deleted or
  moved, or `shared_secret` is empty: as above, after 10 seconds, and the line names the process and the `kill` that ends it,
  if it is known (see "How it is launched"). Without `shared_secret` the daemon cannot ask itself whether it is idle either, so it
  does not end by itself.
- `shared_secret` holds what a command has to know to be let in: 512 letters and digits, which only the user may read. A
  daemon that starts and finds it empty or shorter, as a full disk or a power cut can leave it, has a new one made. Nothing is
  printed about it. A whole one is kept, and so is a link or a file of somebody else. If it cannot be written, nothing
  is left of it, and the command ends with the reason, exit 125:
  `cannot make the daemon's secret: ... No space left on device (os error 28)`. If the disk is so full that `daemon.log`
  cannot take the reason either, as at a first start, the line does not have it: a detached daemon
  `ended at once (exit status: 125)`, and on macOS there is `no answer in 10s: cannot connect to ...`.
  ([Decision](../decisions/2026-12-29-a-secret-that-is-cut-short-is-replaced.md).)
- The daemon answers with an error: one line with its reason, exit 125.
- A sandbox keeps the command from the daemon's socket or from qrun's files, or launchd refuses to start the
  daemon because of it: one line, exit 125, at once and before anything is queued.
  `qrun: a sandbox blocks qrun: cannot connect to PATH: Operation not permitted (os error 1); do not run the job
  without qrun; qrun has to be allowed to run outside the sandbox (ask the user if you cannot do that)`.
  Where launchd refuses, or where on Linux the sandbox would kill the daemon with the command, the line begins with
  `qrun: the daemon is not available:` and ends with the path of the daemon's log, if there is one.
  - `wait` says it before it waits, if the job is still in the queue.
  - It does not tell anyone to start something in a terminal: that does not help while the sandbox is in the way.
  - Where the reason is the owner or the mode of a file, as in a folder of somebody else, the line has that reason,
    `cannot lock PATH: Permission denied (os error 13)`, and does not mention a sandbox. It ends with what to do:
    `give this user access, or set QRUN_HOME to a folder where it can write: that is a queue of its own`. If the config file may not be read either,
    as with the `HOME` of somebody else, `, and QRUN_CONFIG to a file in it` stands before the colon. That file need not exist.
  - On macOS launchd also refuses a daemon whose directory is on a disk that ignores who owns a file, as disk images and external disks are often mounted. (From one with HFS+ it takes the daemon.)
    The line then says `because the disk that holds PATH ignores who owns a file; set QRUN_HOME to a folder on the startup disk`, also in a sandbox.
  - A folder of another user is refused before anything in it is touched, whatever its mode (see "Starting"):
    `qrun: cannot use /q: it belongs to user 1000, not to you (user 0), and its owner could run commands as you; run qrun as that user, or set
    QRUN_HOME to a folder on a local disk that does not exist yet: qrun makes it, with a queue of its own`. For the user `nobody`, which can stand for an owner
    that the container or the network disk does not know, the line leaves out `run qrun as that user`. `wait` and `log` give no saved result then. `instructions` works.
  - On Linux a sandbox often makes the files read-only, but so do some containers, and qrun cannot always tell. The line
    then has the reason and `if this command runs in a sandbox, qrun has to be allowed ...`.
  - ([Decision](../decisions/2026-12-24-how-qrun-tells-a-sandbox.md).)
- The static Linux build cannot look up the user's home folder: one line, exit 125, before anything is queued, such as
  `qrun: cannot look up the home folder of user 5001: the user database did not answer within 5 seconds`. With `QRUN_HOME` set, only
  `run` and `submit` can end so, and with `QRUN_CONFIG` set too no command does. If `HOME` is empty or unset as well, a
  command that has to start the daemon can take 20 seconds and end with exit 125.
- The path of the socket is too long for the system (about 100 characters; it lies in
  `QRUN_HOME`): one line, exit 125.

## Works when

The tests are in `tests/integration.rs`, or in the file named before them. A test runs on macOS and on Linux, unless one of the
two stands behind it. The CI runs those of Linux with and without a systemd user manager.

"Starting", the daemon and its command: `every_command_starts_the_daemon`, `ten_runs_at_once_start_one_daemon_and_never_overlap`,
`a_second_daemon_gives_up` (after 5 seconds, and it has not touched the job of the first one),
`a_leftover_pid_file_does_not_stop_the_daemon`, `daemon_is_hidden_from_help` (also `detach-daemon`),
`the_daemon_runs_in_the_foreground` (also SIGTERM and `pueue.pid`), `qrun_home_holds_everything`, `the_pueue_program_is_not_used`. In
`src/daemon.rs`: `every_path_of_the_daemon_is_in_its_directory`.

"Starting", whose queue it is: `each_home_has_its_own_daemon`,
`a_command_with_the_home_of_another_user_says_that_jobs_can_overlap`,
`a_closed_home_folder_is_a_daemon_that_cannot_be_reached`,
`a_user_whom_the_database_forgot_keeps_the_queue` (Linux, where the user may make a user and a mount namespace). In `src/config.rs`: `another_home_is_the_same_queue`,
`the_user_database_is_read`, `home_counts_only_without_a_folder_in_the_user_database`,
`home_counts_where_the_folder_is_neither_owned_nor_writable`, `root_with_the_home_of_a_user_is_told_of_the_other_queue`,
`default_places_and_those_of_qrun_home`, `the_answer_of_getent_is_read`, `getent_gets_nothing_of_the_caller`,
`a_getent_that_hangs_is_ended`. These run in every build, although only the static one asks `getent`.
In `src/lost.rs`: `a_home_counts_only_if_the_user_database_named_it`.

"Starting", what it has of the command: `a_job_sees_nothing_of_the_command_that_started_the_daemon`,
`the_daemon_keeps_no_file_of_the_caller_open`, `a_job_has_usual_limits_whatever_started_the_daemon`,
`a_job_has_full_priority_whatever_started_the_daemon` (macOS), `each_home_has_its_own_daemon` (the session and the directory:
Linux). In `src/launch.rs`: `a_detached_process_has_the_usual_umask_and_signals`.

"Starting", a directory that is there: `a_daemon_directory_that_cannot_be_listed_keeps_nobody_from_the_queue`,
`a_folder_of_another_user_is_not_used` (where `/var` has such a folder, or as root). In `src/owner.rs`: `only_the_user_and_root_may_own_a_folder`,
`a_folder_or_a_link_of_another_user_is_found`, `the_refusal_is_one_line_with_the_folder_its_owner_and_a_way_out`.

"Starting", the lock of the commands is out of reach for others: `a_new_qrun_home_and_the_lock_are_for_this_user_only`,
`a_lock_that_is_held_gets_its_mode_and_stays_held`. In `src/daemon.rs`: `a_lock_is_for_this_user_only_and_stays_the_same_file`. In
`src/status_last.rs`: `a_cache_folder_that_is_missing_is_made_for_this_user_only`.

"Starting", its end: `an_idle_daemon_ends_itself_and_keeps_the_results` (also not long before the limit),
`an_unfinished_task_keeps_the_daemon_alive` (also that the usual limit is not one of seconds),
`a_daemon_that_ends_itself_keeps_the_commands_out` (with each of the two locks), `no_job_is_lost_or_run_twice_when_the_daemon_ends_itself`,
`a_slow_wait_does_not_start_one_daemon_after_the_other`.

"How it is launched", macOS only: `a_job_has_full_priority_whatever_started_the_daemon`,
`a_sandboxed_command_starts_only_a_daemon_that_launchd_knows`, `each_home_has_its_own_daemon` (also that nothing is in
`~/Library/LaunchAgents`), `only_a_daemon_that_has_ended_is_replaced`, `a_refused_definition_leaves_the_old_one_usable`,
`a_disk_that_ignores_owners_is_named`. In
`src/launch.rs`, on both: `macos_always_uses_launchd_and_linux_systemd_if_it_answers`,
`the_user_domain_is_used_without_a_graphical_login`, `each_directory_has_its_own_label_that_never_changes`,
`the_definition_escapes_paths_and_asks_for_full_priority`.

"The login session on macOS", with a daemon that is put into `user/UID` on purpose, and only where the user is logged in graphically:
`a_daemon_outside_the_login_session_makes_room_for_one_inside` (also that it stays while it has a job, and keeps ids, results and what has left its job),
`a_daemon_outside_the_login_session_stays_a_while_after_a_long_job`,
`a_sandboxed_command_starts_the_daemon_outside_the_login_session_again`, `the_session_of_an_older_daemon_is_known_too`. In `src/daemon.rs`:
`a_note_on_the_session_counts_only_for_its_daemon`, `only_a_daemon_outside_a_session_that_is_there_moves`, `the_line_on_the_session_says_how_long_the_daemon_stays`. In `src/launch.rs`:
`what_is_unloaded_always_names_a_job`, `only_a_job_of_qrun_is_unloaded`.

"How it is launched", Linux only: `each_home_has_its_own_daemon` (a unit of its own, or a session),
`a_harness_that_ends_a_command_with_all_its_descendants_ends_no_job`,
`a_command_that_is_ended_while_the_daemon_starts_is_no_matter_for_the_next_one`,
`a_detached_daemon_that_ends_without_a_word_is_noticed_at_once`, `no_daemon_is_started_in_a_sandbox_that_would_kill_it`,
`a_session_in_a_sandbox_starts_a_daemon_and_says_that_it_ends_with_it`,
`a_submit_that_would_take_the_daemon_with_it_is_refused`, `a_service_that_starts_the_daemon_ends_no_job` (with a unit of the
user's in the place of a system service, and only where the user has lingering enabled; also that the job does not get
`XDG_RUNTIME_DIR`), `a_job_whose_folder_only_its_caller_sees_runs_there` (a mount namespace in the place of `PrivateTmp=yes`,
under the same condition). On both: `what_has_left_its_job_outlives_the_daemon`. In `src/launch.rs`, on
both: `systemd_gets_a_transient_user_unit` (also the options for `KillMode` and for a lack of memory),
`the_end_of_a_detached_daemon_is_told_from_the_end_of_its_parent`, `no_daemon_is_started_where_the_sandbox_would_kill_it`,
`the_folder_of_the_user_manager_is_found_only_if_nobody_names_one_and_it_is_the_users`,
`a_program_that_hangs_is_asked_no_longer_than_until_the_end`, `a_mount_namespace_is_known_by_the_mount_at_its_root`,
`the_cure_for_a_daemon_in_a_service_is_one_that_works`, `a_system_service_is_known_by_the_control_group`,
`not_every_service_kills_what_it_leaves`. In
`src/sandbox.rs`, on both: `what_the_command_of_bubblewrap_leaves_is_killed`,
`a_session_in_bubblewrap_may_go_on_after_the_command`, `an_ordinary_container_kills_nothing`,
`a_command_that_is_the_first_process_takes_all_with_it`; Linux only: `linux_shows_the_processes_above`.

"How it is launched", a daemon that cannot be reached: `a_blocked_socket_is_no_daemon_that_does_not_run`,
`a_socket_in_a_closed_folder_is_no_sandbox`, `the_daemon_to_end_by_hand_is_named` (only its socket is gone),
`a_running_daemon_is_never_stopped` (macOS), `a_daemon_whose_directory_is_gone_gets_no_second_one` (Linux),
`a_lost_daemon_of_another_container_is_in_nobodys_way` (Linux), `a_number_from_another_container_is_not_named` (Linux). In `src/lost.rs`: `only_the_daemon_itself_is_taken_for_one`,
`a_variable_is_found_by_its_whole_name`.

"Where the daemon works": `a_moved_queue_has_one_daemon_and_runs_its_jobs_once`, `a_queue_that_is_moved_back_goes_on`,
`a_link_that_is_turned_leaves_each_queue_its_own_daemon`. In `src/jobs.rs`: `a_job_records_itself_also_where_the_directory_was_moved_to`. In
`src/lost.rs`: `a_daemon_is_that_of_the_directory_it_was_started_for_whatever_a_link_says`.

"Jobs": `a_job_sees_nothing_of_the_command_that_started_the_daemon`, `caller_environment_reaches_the_job`,
`a_job_has_full_priority_whatever_started_the_daemon` (macOS), `a_job_has_usual_limits_whatever_started_the_daemon`.

"The processes of a job", each for `cancel` and for a daemon that ends by SIGTERM and by SIGKILL:
`a_job_is_ended_with_what_has_a_process_group_of_its_own`, `a_job_does_not_go_on_while_it_is_ended`,
`a_job_whose_processes_start_the_next_one_and_end_is_ended`,
`the_leader_of_a_session_or_group_can_have_ended_before_the_job_is_ended`,
`what_is_not_part_of_a_job_is_not_ended_with_it`. For `cancel` alone:
`what_has_left_the_group_of_a_job_is_ended_before_the_rest`. In `src/tree.rs`:
`a_job_is_its_group_and_what_that_has_started`, `what_does_not_come_from_the_job_is_not_part_of_it`,
`a_chain_of_processes_is_ended_though_each_one_found_is_gone`, and for macOS
`a_chain_of_processes_is_ended_though_no_look_shows_one_of_them`, `a_process_that_counts_as_stopped_starts_nothing_more`.

"Where `/proc` hides processes": `a_job_is_ended_as_a_whole_where_the_first_process_is_hidden` and
`a_command_in_a_pid_namespace_of_its_own_does_not_take_a_job_for_gone` (Linux, where the user may make the namespaces). In `src/jobs.rs`: `a_hidden_boot_is_known_by_its_pid_namespace`, `nothing_is_known_of_a_daemon_whose_boot_is_not`,
`an_older_qrun_reads_the_name_of_the_directory`, `a_proc_from_outside_that_hides_processes_proves_nothing`,
`a_job_of_another_pid_namespace_is_told_from_somebody_else`, `who_cannot_see_a_job_from_inside_a_pid_namespace_is_sent_outside`, and on Linux
`the_pid_namespace_can_be_read`,
`only_a_process_that_is_older_than_a_job_shows_that_nothing_was_restarted` and
`a_hidden_process_outside_the_group_of_the_job_is_named_by_its_group`. A real `hidepid`, and a container that is started again, were tried by hand:
the tests have no other user.

"Containers and sandboxes that share a queue" (Linux, where the user may make the namespaces, which stand for containers): `a_job_never_runs_with_the_files_of_another_container`,
`a_queued_job_never_runs_with_the_files_of_another_container` (also a container that is started again), `a_folder_that_was_replaced_is_not_that_of_the_daemon`,
`a_job_is_cancelled_as_a_whole_from_another_pid_namespace`, `no_job_starts_beside_that_of_a_dead_daemon_in_another_container`,
`a_job_that_nobody_can_find_in_proc_holds_the_queue`. In `src/place.rs`: `a_folder_of_another_container_is_known_although_its_numbers_are_the_same`,
`a_container_that_was_started_again_has_the_same_folders`, `a_machine_that_was_started_again_has_the_same_folders`, `a_sandbox_shares_with_the_host_what_it_shows_of_it`,
`a_job_sees_the_folder_and_the_system_of_its_daemon`, `a_job_brings_its_folder_along`, `a_daemon_answers_who_asks_it`, `a_mount_hides_what_was_mounted_below_it`, `what_cannot_be_read_changes_nothing`,
`a_lock_on_an_output_says_that_something_of_a_job_lives`. In `src/jobs.rs`: `a_job_of_another_pid_namespace_counts_by_its_lock_alone`. Not tested: the line about other programs, a container that
is replaced, and a job that has given up its output. By hand with Docker in the ticket `2026-12-29-containers-that-share-a-queue-overlap.md`.

"What a job leaves running": `what_a_finished_job_leaves_is_ended_with_it`,
`the_next_job_starts_once_nothing_is_left_of_the_one_before_it`,
`the_next_job_does_not_start_while_the_one_before_it_is_cleaned_up`, `the_job_beside_a_finished_one_is_not_touched`,
`a_job_can_leave_something_running_on_purpose`, `what_is_not_part_of_a_job_is_not_ended_with_it` (`set -m; (CMD &)`),
`a_job_is_ended_with_what_has_a_process_group_of_its_own` (`set -m; CMD &` in a job that is cancelled). In `src/jobs.rs`:
`a_process_that_is_ending_is_waited_for` (macOS), `what_cannot_be_ended_of_a_finished_job_is_given_up`,
`the_job_of_a_process_that_cannot_be_ended_is_ended`, `jobs_that_end_together_share_the_time`,
`what_hangs_while_it_ends_is_waited_for_in_all_of_the_time`,
`what_was_ended_at_the_last_moment_is_not_said_to_stay`, `the_next_daemon_looks_again_too`,
`what_is_ending_at_the_last_moment_is_waited_for`,
`what_a_job_has_left_is_ended_while_another_program_is_slow_to_start` (macOS),
`a_job_that_is_slow_to_start_a_program_is_ended_in_time` (macOS),
`the_log_names_what_a_finished_job_has_left_running`. In `src/tree.rs`, macOS only:
`a_list_of_processes_that_was_cut_short_is_not_used`, `a_call_that_does_not_come_back_is_not_waited_for`.

"Sandboxed agents": `a_job_is_outside_the_sandbox_that_started_the_daemon` (macOS),
`a_blocked_socket_is_no_daemon_that_does_not_run`, `files_closed_by_a_sandbox_are_said_before_a_job_is_queued` (macOS; also that
`status` works), `a_new_daemon_directory_is_private_and_an_existing_one_is_not_changed`.

"When the daemon goes away": `the_queue_goes_on_after_the_daemon_was_stopped`,
`every_command_sets_the_limit_before_queued_jobs_go_on`, `commands_do_not_fail_while_the_daemon_stops`,
`a_blocked_run_survives_a_stopped_daemon` (also a `wait`), and the tests of "The processes of a job".

"When the queue cannot be saved": `a_job_that_was_refused_never_runs`,
`a_job_that_started_although_it_was_refused_counts_as_queued`, `a_job_that_started_before_its_removal_counts_as_queued`,
`a_job_that_ended_before_its_removal_counts_as_queued`, `a_job_whose_removal_is_refused_counts_as_queued`,
`a_removal_without_an_answer_is_not_taken_for_refused`, `a_refused_job_that_is_lost_with_the_daemon_may_have_run`,
`a_refused_job_may_have_run_if_no_daemon_can_be_started`,
`a_job_that_was_lost_with_the_daemon_is_not_called_not_queued`, `a_job_whose_group_cannot_be_saved_is_not_queued`,
`only_a_job_that_is_saved_is_attached_to`,
`a_command_that_dies_while_it_takes_a_job_back_leaves_none_that_never_starts`,
`a_cancel_that_the_queue_cannot_save_leaves_the_task_queued`,
`a_job_that_ended_while_the_queue_could_not_be_saved_keeps_its_result`,
`a_result_that_could_not_even_be_noted_is_unknown`, `a_log_or_result_that_cannot_be_saved_leaves_the_task_in_the_daemon`,
`a_folder_for_logs_that_cannot_be_written_to_hides_no_result`, `an_output_that_was_deleted_leaves_the_result`,
`a_cancel_that_cannot_save_the_log_names_the_jobs_left`,
`a_task_that_comes_back_after_it_was_collected_keeps_its_log`. In `src/jobs.rs`:
`a_job_that_the_queue_calls_running_gets_the_result_that_is_known`. In `src/results.rs`:
`only_results_that_are_not_saved_are_noted`. In `src/pueue.rs`: `only_a_queue_file_that_cannot_be_written_is_no_bug`,
`a_daemon_that_finds_the_disk_full_says_what_to_delete`.

"After a crash", the jobs: `a_job_is_ended_before_the_next_one_starts_after_a_crash`,
`the_next_command_ends_what_a_crash_left`, `a_job_is_ended_after_a_panic_of_the_daemon`,
`a_job_that_had_started_does_not_run_again_after_a_crash`, `a_job_is_killed_also_when_the_start_after_the_crash_fails`,
`what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon`, `a_process_of_somebody_else_is_never_ended`,
`a_group_that_may_be_a_job_is_named_with_what_to_do`,
`a_setuid_program_that_we_may_end_does_not_hold_up_the_next_daemon` (macOS), and the tests of "The processes of a job". In
`src/jobs.rs`: `only_a_job_that_may_still_run_holds_up_the_next_daemon`,
`a_process_that_cannot_be_ended_is_named_in_every_try`,
`a_process_that_cannot_be_ended_is_found_by_a_leader_that_has_ended`,
`the_job_of_a_process_that_cannot_be_ended_is_ended`, `a_job_that_hangs_leaves_the_others_their_time`,
`a_job_that_cannot_be_ended_leaves_the_others_their_time`,
`a_job_that_the_queue_calls_running_gets_the_result_that_is_known` (an unknown result),
`only_the_processes_of_the_job_count_as_the_job`, `a_group_that_cannot_be_read_is_not_the_job`,
`no_record_names_a_group_that_must_not_be_ended`.

"After a crash", how a job is recorded: `a_job_does_not_notice_that_it_is_recorded`,
`a_job_does_not_run_when_the_records_were_deleted`. In `src/jobs.rs`: `a_job_that_cannot_record_itself_does_not_run`,
`a_job_that_could_not_be_recorded_is_known_by_its_output`.

"After an upgrade": `a_command_uses_the_daemon_of_another_build_and_leaves_it_alone`,
`only_a_daemon_that_has_ended_is_replaced` (macOS), `an_idle_daemon_ends_itself_and_keeps_the_results`,
`a_daemon_whose_directory_was_moved_does_not_end_under_its_job`,
`what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon`, `a_daemon_with_an_unknown_version_is_told_nothing`,
`a_queue_file_that_cannot_be_read_is_kept_and_named_once`, `a_kept_queue_file_is_named_although_the_daemon_fails`,
`a_missing_queue_file_is_not_an_error`, and on Linux `a_wait_from_before_an_upgrade_starts_the_new_program` and
`a_wait_whose_program_is_gone_says_so`. In `src/pueue.rs`: `only_a_daemon_with_a_known_version_is_spoken_to`,
`a_connection_blocks_and_is_not_inherited`. In `src/jobs.rs`:
`only_a_queue_file_that_cannot_be_read_is_renamed`.

"Errors": `a_daemon_that_cannot_be_started_is_one_line`, `a_daemon_that_fails_gives_its_reason`,
`a_collected_job_needs_no_daemon` (Linux), `a_blocked_socket_is_no_daemon_that_does_not_run` (macOS: also a collected job),
`a_frozen_daemon_does_not_block_for_ever`, `a_frozen_daemon_that_refuses_connections_is_not_called_lost` (macOS),
`a_frozen_daemon_with_a_full_queue_does_not_block_for_ever` (Linux),
`a_command_leaves_the_log_of_a_living_daemon_alone`, `a_daemon_without_its_secret_is_named`,
`a_daemon_replaces_only_a_secret_that_is_cut_short`, `a_secret_that_cannot_be_written_whole_is_not_left_behind`,
`a_new_daemon_starts_a_large_log_afresh`, `the_daemon_to_end_by_hand_is_named`,
`an_error_answer_from_the_daemon_is_one_line`, `files_closed_by_a_sandbox_are_said_before_a_job_is_queued` (macOS),
`a_file_that_is_closed_to_everybody_is_no_sandbox` (macOS), `a_socket_in_a_closed_folder_is_no_sandbox`,
`a_lock_of_somebody_else_in_a_sticky_folder_is_no_sandbox` (Linux, and only as root, so not in the CI),
`a_socket_path_that_is_too_long_is_one_line`. In `src/sandbox.rs`: `a_dead_daemon_is_no_sandbox`,
`macos_says_whether_there_is_a_sandbox`, `on_linux_a_sandbox_is_what_access_does_not_explain`,
`a_folder_that_is_closed_by_its_mode_is_no_sandbox`; macOS only: `this_macos_can_be_asked`.

Not tested:

- A wait from before an upgrade to a qrun whose daemon it cannot talk to: it takes a second build with another pueue. By hand in the ticket
  `2026-12-27-a-wait-that-outlives-an-upgrade-on-linux.md`.
- That the daemon ends after 10 minutes and not after 5: a test would have to wait that long. The tests give it another limit.
- A logout from Linux with systemd, with and without `enable-linger`: it takes a user who logs in and out. By hand in
  [this ticket](../../tickets/done/2026-12/2026-12-24-linux-daemon-outlives-its-caller.md). A logout from macOS, a shutdown
  and a restart of the machine: they would end the tests too, and were not tried.
- "The login session on macOS": not tried at all are a real logout and login with a daemon, a login over SSH (only a caller in a job outside the session, by hand), fast user
  switching, screen sharing, and a Mac where the user is not logged in graphically. What is said about them follows from the domains of launchd. That a job inside reads the
  keychain was not tried either, only that it is in the session (`Aqua`).
- A system service, with and without lingering and with a `/tmp` of its own, cron, `sudo -u`, the line that names the service, and a user manager that
  hangs: it takes root. By hand in the ticket `2026-12-29-daemon-of-a-system-service-dies-with-it.md`.
- Another user and `sudo`: the tests have one user and no password. By hand in a container, with root under a `sudo` that keeps
  `HOME` and with `qrun run -- sudo CMD`, in
  [this ticket](../../tickets/done/2026-12/2026-12-24-another-home-is-another-queue.md). What cannot be ended because it runs as
  another user is played by a process that takes no signal. `fakeroot` and a shared home folder are only in the
  [decision](../decisions/2026-12-24-the-user-names-the-queue.md).
- That another user can neither put a queue file under a command nor hold its lock, and a folder that is replaced while a `run` waits: it takes two users. By hand in
  a container, with root in the folder of a user and with user namespaces, in the ticket `2026-12-29-other-users-can-get-into-the-queue.md`.
- A disk that is taken away under a daemon, a home folder that is a link, a daemon from before 2026-12-30 whose folder is moved, and another queue in the place
  of a folder that was moved. By hand in the ticket `2026-12-29-daemon-writes-into-a-folder-that-took-its-place.md`.
- A user of a directory service in the static build, with a `getent` that hangs, fails or is missing: it takes such a user, and root to replace
  `getent`. The same goes for an `nscd` that never answers, whose socket only root can make, also with an empty `HOME`. By hand in a container in the ticket `2026-12-25-static-build-does-not-know-every-user.md`.
- A real directory service that is off, or whose server refuses: it takes root and such a service. By hand in a container, in both builds, in the ticket
  `2026-12-27-a-dead-directory-server-looks-like-an-unknown-user.md`.
- What macOS asks before a program reads in Documents, records the screen and the like: only the user can answer it. By hand,
  without a dialog, in two findings: [folders](../research/2026-12-24-macos-protected-folders.md),
  [the job's own program](../research/2026-12-26-permission-for-the-jobs-own-program.md).
- The sandboxes of Claude Code and Codex themselves: they are not on every machine. The tests block the same calls, and give a
  process the name and the options of bubblewrap. By hand with bubblewrap in
  [this ticket](../../tickets/done/2026-12/2026-12-24-linux-daemon-outlives-its-caller.md) and
  [this one](../../tickets/done/2026-12/2026-12-24-say-when-a-sandbox-blocks-qrun.md). On macOS in the
  [finding](../research/2026-12-24-agent-sandboxes.md).
- That the queue file and a kept `state.json.unreadable-*` hold the environment, and the logs do not: pueue's own format, a warning and not a promise. By hand
  in the ticket `2026-12-30-a-jobs-environment-is-written-to-disk.md`.
- Containers: `docker exec`, `--init`, `qrun daemon` as process 1, and Debian's `sh`. The tests need no Docker. By hand in
  [this ticket](../../tickets/done/2026-12/2026-12-24-suite-passes-on-linux.md) and
  [this one](../../tickets/done/2026-12/2026-12-25-submit-as-the-first-process-of-a-container.md). The latter also has the cases
  under "Not recognised", which are limits and not promises.
- That a container goes on after a `cancel` or a crash, and what ends it: the tests need no Docker. By hand in the
  [finding](../research/2026-12-27-where-two-jobs-still-overlap.md), part 1, and in
  [this ticket](../../tickets/done/2026-12/2026-12-27-say-that-a-container-outlives-a-cancel.md).
- That the kernel ends a job for lack of memory and the others go on: a test would press the whole machine. By hand in
  [this ticket](../../tickets/done/2026-12/2026-12-24-suite-passes-on-linux.md); a test looks at the option for systemd.
- That the end of the whole control group ends the daemon and all running jobs, and that queued ones go on: by hand on Ubuntu 24.04, by writing to `cgroup.kill`, in the
  [finding](../research/2026-12-30-what-the-daemon-holds-for-everybody.md), part 3. Not tried with `systemd-oomd` itself.
- That a group has its limit *before* its queued jobs go on: `every_command_sets_the_limit_before_queued_jobs_go_on` shows that it
  has the limit then. If it came just after, a job too many would start only if the daemon looked in the moment between.
- That the 3 seconds count again for each finished job when the queue cannot be saved: a limit, not a promise.
- That systemd 243 is enough: only 255 was at hand.
- Cases in which a lost daemon is not found on Linux, and `setsid CMD &` in a job that ends too early: limits, not promises.
- A disk that is really full: the tests block a file. By hand, as an image of 24 MB with APFS and with HFS+, in
  [this ticket](../../tickets/done/2026-12/2026-12-24-queue-file-cannot-be-saved.md), and as one of 20 MB with APFS and a tmpfs on Linux in
  [this one](../../tickets/done/2026-12/2026-12-29-a-full-disk-hides-the-result-of-a-job.md).
- The line for a job that did not run and whose result cannot be saved. By reading only.
- A daemon or a command of an older qrun: the tests have only this one, at another path. Two versions were tried by hand in
  [this ticket](../../tickets/done/2026-12/2026-12-24-end-what-a-finished-job-leaves.md).
