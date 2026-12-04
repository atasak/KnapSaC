//! `knapsac update` (see "`knapsac update`" in
//! `doc/design/versions-and-lock-file.md`), which chooses versions again and
//! changes the lock file.

use std::path::Path;

use crate::cache::Cache;
use crate::git::Git;
use crate::index::PackageIndex;
use crate::manifest::identifiers::PackageName;
use crate::output::Output;
use crate::project::{ProjectLock, read_project};
use crate::resolution::locking::update_versions;

/// `knapsac update [<name>...] [--dry-run]` in the project in
/// `project_dir`, with the central cache at `cache_root` and the package
/// index `index`, which is only read if versions are chosen for a package
/// from it.
///
/// It takes the project lock, also with `dry_run`, before it reads
/// `KnapSaC.toml` and opens the cache, and then chooses the versions again
/// with [`update_versions`], which prints each change and writes
/// `KnapSaC.lock` unless `dry_run`.
///
/// ```
/// use knapsac::commands::update::update;
/// use knapsac::testing::{TestDir, no_index, no_output};
///
/// let dir = TestDir::new();
/// dir.file("KnapSaC.toml", "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n");
/// update(dir.path(), &[], false, &dir.path().join("cache"), &no_index(), &no_output()).unwrap();
/// assert!(dir.path().join("KnapSaC.lock").is_file());
/// ```
pub fn update(
    project_dir: &Path,
    names: &[PackageName],
    dry_run: bool,
    cache_root: &Path,
    index: &PackageIndex,
    output: &Output,
) -> Result<(), crate::Error> {
    let project_lock = ProjectLock::take(project_dir, output)?;
    let project = read_project(project_dir)?;
    let cache = Cache::open(cache_root, output)?;
    let git = Git::new(output);
    update_versions(
        &project_lock,
        &project,
        names,
        dry_run,
        &git,
        &cache,
        index,
        output,
    )?;
    Ok(())
}
