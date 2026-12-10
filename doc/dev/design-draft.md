# Design draft

Text that goes into the design, the work instructions or the procedures later.
While another session runs a phase, a parallel session writes here instead of
in the pages that the running session may change. Move each section to its
destination once no other session is running, and remove it here.

## Submodules

For the [work instructions](claude.md), as a section *Submodules* after
*Tools*. From step 22D1.

- **`vendor/` holds three submodules**, which pin the commits that the checks
  use: `vendor/sac2c` (a tag of `sac2c`), `vendor/stdlib`
  ([SacBase/Stdlib](https://github.com/SacBase/Stdlib)) and
  `vendor/integrationtests`
  ([SacBase/IntegrationTests](https://github.com/SacBase/IntegrationTests)).
- **Changes to the standard library and IntegrationTests go into their branch
  `knapsac`**, in the upstream repository, so that others can try them before
  they are merged. Never commit in `vendor/sac2c`: changes to `sac2c` go
  upstream separately, and the submodule moves to a newer tag.
- **Commit in a submodule only on `knapsac`**, and stage files by path, as in
  KnapSaC itself. A step commits in the submodule first. KnapSaC's commit for
  the step then stages `vendor/<name>` by path, so that it points to the new
  commit.
- **I do every push, the submodule's first.** Push its branch `knapsac`, then
  KnapSaC with `git push --recurse-submodules=check`, which refuses when a
  commit that KnapSaC points to is not on the submodule's remote. With
  `git config push.recurseSubmodules check` in this repository, a plain
  `git push` checks this too.
- **Tests use the submodules without the network.** A build without
  `real-directories` refuses remotes that are not local (see
  [restricted file access](../design/file-access.md#git)). A test therefore
  makes a bare repository in its test directory, and pushes the commit that the
  submodule has checked out there as `refs/heads/knapsac`, so that it uses
  exactly the pinned commit, also one that is not pushed yet. In its copy of
  IntegrationTests, it replaces the `git` URL of the standard library with this
  repository, and keeps `branch = "knapsac"`. Like a user's build, this uses
  the central cache and a branch locked to a commit; a path dependency would
  skip both.
