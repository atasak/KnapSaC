//! `knapsac clean` (see "`knapsac clean`" in
//! `doc/design/command-line-interface.md`), which removes everything in the
//! project's `target/` except `target/build.lock`.

use std::path::Path;

use super::cache::format_size;
use crate::file_access::{self, FileAccessError};
use crate::output::Output;
use crate::project::{ProjectError, ProjectLock};

/// The files that [`clean`] removed: their number, and their size in bytes.
/// Directories are not counted, and symbolic links count as files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Removed {
    /// The number of files.
    pub files: u64,
    /// Their size in bytes.
    pub bytes: u64,
}

/// `knapsac clean`: removes everything in the `target/` of the project in
/// `project_dir`, except `target/build.lock`, and prints
/// `Removed <n> files, <size>`. It holds the
/// [project lock](ProjectLock) while it removes, and so first waits for a
/// command that builds the project. The lock file stays.
///
/// Without `target/`, nothing is created or removed. The central cache is
/// not used.
///
/// ```
/// use knapsac::commands::clean::{Removed, clean};
/// use knapsac::file_access;
/// use knapsac::testing::{TestDir, no_output};
///
/// let dir = TestDir::new();
/// let debug = dir.join("target").join("debug");
/// file_access::create_dir_all(&debug).unwrap();
/// file_access::write(&debug.join("matrix"), "12345").unwrap();
/// let removed = clean(dir.path(), &no_output()).unwrap();
/// assert_eq!(removed, Removed { files: 1, bytes: 5 });
/// assert!(dir.join("target").join("build.lock").is_file());
/// assert!(!debug.exists());
/// ```
pub fn clean(project_dir: &Path, output: &Output) -> Result<Removed, ProjectError> {
    let target = project_dir.join("target");
    let mut removed = Removed::default();
    // The project lock would create `target/`.
    if file_access::exists(&target)? {
        let _lock = ProjectLock::take(project_dir, output)?;
        let lock_file = target.join("build.lock");
        for path in file_access::read_dir(&target)? {
            if path != lock_file {
                remove(&path, &mut removed)?;
            }
        }
    }
    output.status(
        "Removed",
        format!(
            "{} {}, {}",
            removed.files,
            if removed.files == 1 { "file" } else { "files" },
            format_size(removed.bytes)
        ),
    );
    Ok(removed)
}

/// Removes a file, symbolic link or directory without following symbolic
/// links, and adds the files in it to `removed`. A directory first gets
/// write permission for the owner back, because a build script may have
/// left one without it in its output.
fn remove(path: &Path, removed: &mut Removed) -> Result<(), FileAccessError> {
    let metadata = file_access::symlink_metadata(path)?;
    if metadata.is_dir() {
        file_access::add_owner_write_permission(path)?;
        for child in file_access::read_dir(path)? {
            remove(&child, removed)?;
        }
        file_access::remove_dir(path)
    } else {
        file_access::remove_file(path)?;
        removed.files += 1;
        removed.bytes += metadata.len();
        Ok(())
    }
}
