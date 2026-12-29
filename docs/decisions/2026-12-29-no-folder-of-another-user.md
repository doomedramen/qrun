# qrun uses no folder of another user, and only its own user can hold the lock

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-other-users-can-get-into-the-queue.md |
| Status | to review |

## Decision

1. The cache folder (which is `QRUN_HOME`, if that is set) and the daemon's folder have to belong to the caller or to root. If one of them is there and does not,
   every command but `instructions` ends with one line that names the folder and its owner, exit 2, before it has touched anything in it. That holds for
   root too: a folder of an ordinary user is refused.
2. If the path is a link, the owner of the link counts as well as that of the folder it leads to.
3. This is asked at the start of a command, each time it takes the lock or connects to the daemon (a `run` can wait for hours), and by the daemon itself
   before it reads the queue file.
4. The line gives two ways out: run qrun as the owner, which uses the same queue, or let `QRUN_HOME` name a folder that does not exist yet. qrun makes that one, so it
   belongs to the caller, also inside the folder that was refused. It is a queue of its own.
5. There is no variable to switch this off.
6. `lock` is made with mode 0600. One that belongs to the caller and that others may open gets that mode, on the open file and without replacing it. A link or a file with
   a second name is left alone, because it could be any file of the caller.
7. The cache folder is made with mode 0700. One that is there keeps its mode, as decided for `logs/`.

## What is closed and what is not

| Case | |
|---|---|
| The folder, `daemon/` in it, or a link to either was made by another user first | closed |
| The folder is replaced by one of another user, or by their link, while a `run` waits or before the next command | closed: it is asked again |
| The folder is replaced in the moment between the question and the use | **open**. It takes a parent folder in which others may rename the caller's folders: `/tmp` without the sticky bit, or a folder that they own. pueue opens its files by path, so a folder that was checked and is held open would not help |
| `QRUN_HOME` is the caller's, but others may write to it (mode 0777) | partly: they cannot get into `daemon/`, which qrun makes with mode 0700, and one that they put there is refused. They can delete or replace `lock` and `logs/`, and so hold up commands or fake a saved result |
| `daemon/` itself is the caller's and others may write to it | **open**. qrun never makes it so |
| Somebody opened `lock` while it still had mode 0644 | **open** until that process ends: a mode does not close a file that is open |

The mode is not a reason to refuse. Folders with mode 0777 that belong to root or to the caller are common where there is only one user anyway, such as volumes of containers,
and they work today. [Using qrun](../using.md) says that `QRUN_HOME` belongs in a folder that only its user can write to.

## Who is refused although nobody attacks

Tried on 2026-12-29, the commands and results are in the log of the ticket:

- **Root in a container, in a folder of the host that belongs to an ordinary user** (Linux): refused. Until now it worked. Ways out: start the container with
  `docker run --user UID`, which also uses a daemon of the host's user in that folder, or a new folder, also one in the shared folder.
  If root has used the folder with an older qrun, `lock` and `daemon/` in it are root's, and only a new folder is left.
- **A user namespace in which the owner is not known** and shows up as `nobody` (65534), also if it is root: refused, because qrun cannot tell who it is. Way out: a new folder.
  Where nobody at all is known, the caller is `nobody` too, and nothing is refused.
- Not refused: a folder of the Mac in a container of OrbStack, which shows every file as the caller's; a folder of root with mode 0777; `sudo qrun` with `HOME` kept, which
  uses the folder of root; a volume of macOS that ignores owners, where every folder looks like the ordinary user's. There launchd refuses to start a daemon, with
  this check and without it ([ticket](../../tickets/open/2026-12-29-no-daemon-on-a-volume-that-ignores-owners.md)).

Not tried, for lack of such a system: Docker Desktop, whose shared folders are said to show files as the caller's too; NFS; root on a volume of macOS that ignores owners, which takes `sudo`.
On NFS with root squash a folder that root makes belongs to `nobody`, so there even a new one is refused, and the same goes for a home folder on NFS whose
owners are not translated. This is why the line says "on a local disk".

## Why

- The daemon runs what `state.json` says, and that file holds the environment of each job. Whoever owns the folder can run commands as the caller. A second queue or an
  error is less harm than that.
- Root for an ordinary user is no danger that a check could avert, and volumes of containers are often root's.
- Root in a folder of a user is the worst case of all: that user would become root. qrun cannot see from inside a container that nobody means harm.
- No version was released, so nobody has to change anything later.

## Alternatives considered

- **Refuse only in `/tmp` and the like.** Any folder that somebody else owns is the same, and which folders are shared differs between systems.
- **Check each parent folder up to `/`, as `sshd` does.** It would close the moment between question and use, but it refuses group folders, external disks and
  containers in which a parent has mode 0777, and all of these work today.
- **Refuse a folder that others may write to.** The same.
- **A variable that switches the check off.** One more name for something that a new folder does as well, and an agent would set it to get on.
- **Only a warning.** The jobs in the foreign queue file would run all the same.
- **Make `lock` anew with mode 0600.** An older qrun that holds the old one and a new command would both queue.

## Consequences

- One more question of the file system for each connection, some microseconds.
- Whoever adds a folder that the daemon trusts adds it to `src/owner.rs`. `logs/` is not in it: qrun runs nothing from there.
- Updated: [daemon](../features/daemon.md) ("Starting", "Errors"), [Using qrun](../using.md) ("Settings"), [Installing and running](../installing.md),
  [architecture](../architecture.md), [log](../features/log.md).
