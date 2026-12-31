# Installing and running

What the [README](../README.md) leaves out about installing qrun, and about the background process that runs the jobs, its daemon.

## A download with a browser on macOS

macOS marks what a browser downloads, and `qrun` is not signed with a paid Apple account, so macOS can refuse to open a `qrun` from an archive that you downloaded that way. In the unpacked folder,
`xattr -d com.apple.quarantine qrun` takes the mark away. The two ways to install in the README leave no such mark.

## The daemon

It is the daemon of [pueue](https://github.com/Nukesor/pueue), built into qrun and private to it: a pueue you use yourself is left alone. The first command that needs it
starts it.

- It ends by itself once it has had nothing to do for 10 minutes. The next qrun command starts it again.
- The `kill` command in the README, under "Systems, upgrading, removing", stops it at once, which kills the running jobs. Queued jobs are kept and go on with the next qrun command.
- If it cannot be started or does not answer, qrun prints one line with the reason and the path of the daemon's log, if there is one, and exits with code 125.

## Permissions on macOS

A job that reads in Documents, Desktop, Downloads or iCloud Drive, or on a removable or network volume, needs a permission for `qrun` itself; that of your
terminal does not count. A project in another folder needs none of this.

- If macOS asks about `qrun`, the job waits for your answer.
- If a job fails with `Operation not permitted`, allow `qrun` in System Settings, Privacy & Security, under Files & Folders, or under Full Disk Access if it is
  not listed there. Every job of qrun can then read there.
- macOS may ask again after an upgrade.

The same goes for a job that records the screen, and very likely for one that watches the keyboard or controls other apps: macOS asks about `qrun`, not about the
program that needs it, and a yes holds for every job of every agent. If you do not want that, answer no and run that program directly, outside the queue.

## The keychain and dialogs on macOS

A job can use your login session, such as the keychain (`git push` over HTTPS) and dialogs, if qrun's daemon was started while you were logged in at the Mac. If it was started
outside that session, over SSH or in the middle of a login, `qrun run` and `qrun submit` say so. It then ends by itself once no job has run or waited for 20 seconds, and the next qrun
command, outside an agent's sandbox, starts it inside. If your queue is never empty that long, the `kill` command in the README does it at once, but it kills the running jobs.

## Logging out

A logout ends the daemon and kills the running jobs, on macOS and on Linux with systemd. On Linux that is about 10 seconds after your last session has closed, so also
when you run `qrun submit` over SSH and disconnect. To let jobs go on after a logout there, run `loginctl enable-linger` once, or
`sudo loginctl enable-linger me` if that is refused.

## Linux and containers

The daemon is started by your systemd user manager if there is one, which needs systemd 243 or newer. Without one, as in most containers, it is an ordinary
background process.

On a Linux desktop that is short of memory, all running jobs can end at once with `killed (exit 137)`, also those that need little. The desktops of Ubuntu and Fedora have
`systemd-oomd`, which then ends whole groups of processes, and qrun's daemon and its jobs are one such group. `journalctl -u systemd-oomd` shows whether it did that. Queued jobs go on
with the next qrun command. The cure is a job that needs less memory, such as a build with fewer processes.

In a system service that runs as you (`User=me`: a timer, a CI runner, an agent runner), run `sudo loginctl enable-linger me` once.
It keeps your systemd user manager running from boot on, also while you are not logged in. The daemon then has your own groups, and none of the service's extra
groups, limits or protections.
Without it, or where no user manager runs, a daemon that is started in the service belongs to the service: it has the
service's limits, and when the service ends, systemd kills it with all jobs, also those that you queued from elsewhere. The command that starts such a daemon says so.

A service with files of its own, as with `PrivateTmp=yes`, needs one thing more: `Environment=XDG_RUNTIME_DIR=/run/user/UID` in the service, with the number that `id -u`
prints. Do that only if its jobs need none of those files, such as a folder in its `/tmp`: the daemon then runs outside the service and
does not see them. `ProtectHome=yes` and `ProtectHome=tmpfs` hide `/run/user` as well, so the variable alone does nothing there: use `ProtectHome=tmpfs` together with
`BindPaths=/run/user/UID`, or `qrun run`. If the jobs need the files of the service, use `qrun run`, so that the service does not end before its job.

When the first process of a container ends, everything in it is killed. So in `docker run IMAGE ...` use `qrun run`, not `qrun submit`.

Containers can share a queue by a `QRUN_HOME` in a volume that all of them have. Every job runs in the container that started the daemon, so mount the project at the same path in
all of them too. Otherwise the job is refused, exit 125. If the containers have different programs, qrun says that the job uses those of the other one.

Root in a container cannot use a `QRUN_HOME` that belongs to an ordinary user of the host: that user could run commands as root. The command ends with one line, exit 125. Either
start the container as that user (`docker run --user UID`), or let `QRUN_HOME` name a folder that does not exist yet, which may lie in the shared one.

## Upgrade

Install the new version in the same way as the old one, also while jobs run; nothing has to be stopped. Then replace
[the block for agents](agents.md#the-block-in-agentsmd) in your projects.

A daemon that the old version started finishes the jobs it holds, and those that the new version gives it. It ends when it is idle, as always, and the next command
starts the new one. No qrun command ever stops it, so no upgrade costs anybody a job.

To go back to an older version, install that one, also with jobs waiting. Put its number in the place of `VERSION`:
`curl -LsSf https://github.com/doomedramen/qrun/releases/download/vVERSION/install.sh | sh`, or `cargo install --locked qrun@VERSION`.

If you put the program in place by hand, use `mv` or `install`, not `cp`. On macOS, `cp` over a `qrun` whose daemon is running breaks the file: every `qrun`
command then ends at once with exit 137 and prints nothing. No job was killed, and stopping the daemon does not help. The cure, in the folder of `qrun`:
`cp qrun fresh && mv fresh qrun`.

A daemon from before qrun could do this does not end by itself: it runs, and works with the new version, until you stop it with that `kill` or the machine restarts. Stop it
while `qrun status` says `queue empty`.

## Remove

The [README](../README.md) has the commands. With `QRUN_HOME` or `QRUN_CONFIG` set, the files are there instead. On macOS, launchd keeps an entry
that begins with `dev.qrun.daemon.`. It starts nothing by itself and is gone after a restart.
