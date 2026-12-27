# The install script carries its version and checksums, and refuses what it cannot replace safely

| Field | Value |
|---|---|
| Date | 2026-12-27 |
| Made by | agent |
| Ticket | 2026-12-26-install-script.md |
| Status | to review |

## Decision

1. The release workflow writes the version and the four checksums into `install.sh`. It downloads from `releases/download/vVERSION`, not from `latest`.
2. `QRUN_INSTALL_FROM` names another address, or a folder, for the archive. The checksum in the script counts there too.
3. If `qrun` in the folder is a link, the script installs nothing and says so.
4. It starts the new `qrun` once, with `--version`, before it replaces the old one.
5. A folder that is not on `PATH`, or another `qrun` that comes first, is said at the end, with exit 0.

## Why

Priorities 1 and 4 in [goals](../goals.md), correctness and ease of install.

- 1: a release that comes out between two downloads cannot mix two versions, and there is one file less to fetch.
- 2: everything can be tried before it is public. A mirror cannot give out another program.
- 3: somebody made that link, for example a tool that manages the folder. Replacing it would go behind its back, and the program it points to would stay old.
- 4: a program that this system does not run (a folder without the right to execute, a macOS that is too old) is found while the old one is still there.
- 5: `qrun` is installed then. An error would make an agent install again.

## Alternatives considered

- To fetch the `.sha256` that lies beside the archive: whoever could replace the archive there could replace that as well.
- To install through the link: overwrites a file in a folder that nobody named.
- To add the folder to `PATH`: ruled out by the [decision on the release](2026-12-26-how-the-first-release-is-made.md), 3.

## Consequences

`QRUN_INSTALL_DIR` and `QRUN_INSTALL_FROM` are public once the first release is. Updated: [architecture](../architecture.md#the-install-script).
