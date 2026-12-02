# Command-line interface

> **Outline.** Each step in [phase 10](../dev/plan/phase-10.md) designs its own
> commands on its page. Step 10D8 designs the commands that manage the cache and
> the rules for all commands, and completes this page.

The commands work like Cargo's. The commands of the thesis, such as `add`,
`mark-as-module`, `search` and `package download`, are not part of this design.

## Commands

| Command | Designed in |
|---|---|
| `knapsac init` | [The configuration file](configuration-file.md) |
| `knapsac update` | [Versions and the lock file](versions-and-lock-file.md) |
| `knapsac build`, `knapsac run` | [Building and running](building-and-running.md) |
| Commands that manage the cache | This page |

## To design

- The list of commands in the first version, and a check that none is missing.
- Global options, output, errors and exit codes.
