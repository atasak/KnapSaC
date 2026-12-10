# Phase 21: guiding dependency choices

This phase lets KnapSaC guide the developer to dependency versions that work,
by asking questions where it now fails. It needs a design change first, because
the [lock file page](../../design/versions-and-lock-file.md) makes every
dependency problem an error that tells the developer what to change. It comes
after [phase 18](phase-18.md), because most answers change `KnapSaC.toml`.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

**Failures that become questions:** go through every dependency error in the
[lock file page](../../design/versions-and-lock-file.md#conflicts), and decide
for each one whether it becomes a question or stays an error. Candidates:

- *No version fits* and *no known version fits* could offer the versions that
  would work, with the change to the requirement that each one needs.
- *Another source* could ask which source the project declares.
- *A moved or missing tag* could ask whether to accept the new commit, instead
  of suggesting `knapsac update <name>`.
- *A module in two packages* probably stays an error, because only a
  maintainer can fix it.
- *A module that `sac2c` finds itself* cannot stay an error when the installed
  module and the package's are the same library, such as an installed
  standard library and the `stdlib` package of [phase 22](phase-22.md): no
  maintainer can fix that. Decide what KnapSaC does then, such as offer the
  installed one, or let the package's module take its place, and how it knows
  that they are the same library. Phase 22's tests use a second `sac2crc`
  without the standard library until then.

**When KnapSaC asks:** only with a terminal, as
[`knapsac init`](../../design/configuration-file.md#a-directory-that-is-not-empty)
does. Without a terminal, and with `--locked`, the errors stay as they are, so
CI never waits for an answer. An answer is the developer's consent, as the
[rationale](../../design/rationale.md) requires. Decide at which step of which
command each question is asked.

**Writing the answer:** most answers change `KnapSaC.toml`, such as a
requirement or a source. This uses phase 18's design change that KnapSaC may
change `KnapSaC.toml`, and keeps its comments and layout in the same way.

**Failures before building:** every failure that `KnapSaC.toml` and
`KnapSaC.lock` can show is found when the versions are chosen, before anything
is compiled. Decide which failures cannot be found then, such as network
failures, compile errors and the checks that depend on the machine, and say so
in the design.

**New versions on the system:** KnapSaC can offer a version that is installed
on the system instead of the one in use, not only newer versions from Git or
the index. Locally installed means versions that are already in the
[central cache](../../design/central-cache.md), and modules that `sac2c` finds
through `sac2crc` (see
[a module that `sac2c` finds itself](../../design/versions-and-lock-file.md#a-module-that-sac2c-finds-itself)).
Decide when KnapSaC offers them, such as on every build or only with
`knapsac update`. Clones elsewhere on disk would need a list of local packages,
which is left for later.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
