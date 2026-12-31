# Security

**Report a hole in private, not in a public issue.** Log in to GitHub, open the "Security and quality" tab (once "Security") of [this repository](https://github.com/doomedramen/qrun/security) and choose "Report a vulnerability".
If you do not see that, open an [issue](https://github.com/doomedramen/qrun/issues) that says only that you have found a hole, without any detail, and wait for an answer.

Say which version of qrun and which system you have, and the steps to see it.

**On purpose, and no hole**: `qrun run` runs any command with all the rights of the user who calls it, outside the sandbox of an agent that can reach qrun.
[What the sandbox settings open](docs/agents.md#what-the-sandbox-settings-open) says how far that goes.

**A hole** is, for example, a way for another user of the machine, other than root, to run commands through your qrun or to read its logs.
