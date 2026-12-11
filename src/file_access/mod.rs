//! Restricted file access (see `doc/design/file-access.md`).
//!
//! Without the feature `real-directories`, KnapSaC only uses files inside the
//! *test directories*, a set that is global for the whole process. Every
//! operation on files goes through the functions of this module, which check
//! each path before the operation. A path outside is refused, never
//! redirected, so a refused operation changes nothing.
//!
//! [`find_program`] and [`list_dir`] are the only exceptions: they read what
//! the file system says about files outside the test directories, such as
//! the trees and the include directories of `sac2c`, and cannot write.
//!
//! The commands of [`git::git_command`] leave out the user's Git
//! configuration, and [`git::check_remote`] only accepts local remotes inside
//! a test directory.
//!
//! With the feature, there are no checks at all.

#[cfg(test)]
mod file_access_test;
pub mod git;
#[cfg(test)]
mod git_test;
mod guard;

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{env, fs};

#[cfg(not(feature = "real-directories"))]
use std::path::Component;
#[cfg(not(feature = "real-directories"))]
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The line that every call of the program prints first, without the feature.
#[cfg(not(feature = "real-directories"))]
pub const WARNING: &str = "warning: this KnapSaC is built without `real-directories` and only uses files in KNAPSAC_TEST_DIR; see doc/design/file-access.md in KnapSaC's repository";

/// An error of restricted file access, or of an operation on files that the
/// checks allowed.
#[derive(Debug, thiserror::Error)]
pub enum FileAccessError {
    /// The program was started without `KNAPSAC_TEST_DIR`.
    #[error(
        "KNAPSAC_TEST_DIR is not set, and this KnapSaC only works in a test directory; a build for real use needs the feature `real-directories`"
    )]
    NoTestDir,
    /// A directory cannot be added to the test directories.
    #[error("`{}` cannot be a test directory", path.display())]
    NotATestDir {
        /// The directory as it was given.
        path: PathBuf,
        /// Why it was not added.
        #[source]
        reason: NotATestDir,
    },
    /// A path is outside the test directories.
    #[error("`{}` is outside the test directories", path.display())]
    Outside {
        /// The path as it was given.
        path: PathBuf,
    },
    /// A Git remote is not a local path or `file://` URL.
    #[error(
        "the Git remote `{url}` is not local; only a path or a `file://` URL inside a test directory is used"
    )]
    RemoteNotLocal {
        /// The URL as it was given.
        url: String,
    },
    /// Git finds a repository whose root is outside the test directories.
    #[error("Git finds the repository `{}` for `{}`, outside the test directories", root.display(), path.display())]
    RepositoryOutside {
        /// The directory in which Git searched.
        path: PathBuf,
        /// The root that Git found.
        root: PathBuf,
    },
    /// An operation on a file failed.
    #[error("cannot {operation} `{}`", path.display())]
    Io {
        /// What KnapSaC tried to do, such as `read` or `create the directory`.
        operation: &'static str,
        /// The path as it was given.
        path: PathBuf,
        /// The error of the operation.
        #[source]
        source: io::Error,
    },
    /// Renaming a file or directory failed.
    #[error("cannot rename `{}` to `{}`", from.display(), to.display())]
    Rename {
        /// The path as it was given.
        from: PathBuf,
        /// The new path as it was given.
        to: PathBuf,
        /// The error of the operation.
        #[source]
        source: io::Error,
    },
}

/// Why a directory cannot be a test directory.
#[derive(Debug, thiserror::Error)]
pub enum NotATestDir {
    /// The path is relative.
    #[error("it is not an absolute path")]
    NotAbsolute,
    /// The directory cannot be found or resolved.
    #[error("it cannot be resolved")]
    Unresolved(#[source] io::Error),
    /// The path is not a directory.
    #[error("it is not a directory")]
    NotADirectory,
    /// The system's temporary directory cannot hold test directories,
    /// because real directories would then count as temporary.
    #[error(
        "the system's temporary directory `{}` is `/`, relative, or the home directory or one of its parents; check `TMPDIR`",
        temp_dir.display()
    )]
    UnsafeTempDir {
        /// The temporary directory, resolved if it is absolute.
        temp_dir: PathBuf,
    },
    /// The directory is not inside the system's temporary directory.
    #[error("it is not inside the system's temporary directory `{}`", temp_dir.display())]
    OutsideTempDir {
        /// The resolved temporary directory.
        temp_dir: PathBuf,
    },
    /// A Git repository contains the directory.
    #[error("the Git repository `{}` contains it", repository.display())]
    InRepository {
        /// The directory that contains `.git`.
        repository: PathBuf,
    },
}

/// The set of test directories, each resolved. A directory can be in it more
/// than once.
#[cfg(not(feature = "real-directories"))]
static TEST_DIRS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

#[cfg(not(feature = "real-directories"))]
fn test_dirs() -> MutexGuard<'static, Vec<PathBuf>> {
    // The set stays valid if a thread panicked while it held the lock.
    TEST_DIRS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Adds a directory to the set of test directories, and returns it resolved.
///
/// The directory must be an absolute path to an existing directory, inside the
/// system's temporary directory ([`std::env::temp_dir`], from `TMPDIR`), and
/// no Git repository may contain it. The temporary directory itself must be
/// absolute, and must not be `/`, the home directory or one of its parents.
#[cfg(not(feature = "real-directories"))]
pub fn add_test_dir(path: &Path) -> Result<PathBuf, FileAccessError> {
    let refuse = |reason| FileAccessError::NotATestDir {
        path: path.to_path_buf(),
        reason,
    };
    if !path.is_absolute() {
        return Err(refuse(NotATestDir::NotAbsolute));
    }
    let resolved = fs::canonicalize(path).map_err(|e| refuse(NotATestDir::Unresolved(e)))?;
    if !resolved.is_dir() {
        return Err(refuse(NotATestDir::NotADirectory));
    }
    let temp_dir = check_temp_dir(&env::temp_dir(), env::home_dir().as_deref()).map_err(refuse)?;
    if resolved == temp_dir || !resolved.starts_with(&temp_dir) {
        return Err(refuse(NotATestDir::OutsideTempDir { temp_dir }));
    }
    // `.git` is a directory in a repository, and a file in a worktree or a
    // submodule.
    if let Some(repository) = resolved
        .ancestors()
        .find(|dir| fs::symlink_metadata(dir.join(".git")).is_ok())
    {
        return Err(refuse(NotATestDir::InRepository {
            repository: repository.to_path_buf(),
        }));
    }
    test_dirs().push(resolved.clone());
    Ok(resolved)
}

/// Checks the system's temporary directory, and returns it resolved: it must
/// be absolute, and must not be `/`, the home directory `home` or one of its
/// parents. Otherwise a wrong `TMPDIR` would let real directories count as
/// temporary.
#[cfg(not(feature = "real-directories"))]
pub(crate) fn check_temp_dir(temp_dir: &Path, home: Option<&Path>) -> Result<PathBuf, NotATestDir> {
    if !temp_dir.is_absolute() {
        return Err(NotATestDir::UnsafeTempDir {
            temp_dir: temp_dir.to_path_buf(),
        });
    }
    let resolved = fs::canonicalize(temp_dir).unwrap_or_else(|_| temp_dir.to_path_buf());
    let home = home.map(|home| fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf()));
    if resolved.parent().is_none() || home.is_some_and(|home| home.starts_with(&resolved)) {
        return Err(NotATestDir::UnsafeTempDir { temp_dir: resolved });
    }
    Ok(resolved)
}

/// Removes a directory that [`add_test_dir`] returned from the set, once.
#[cfg(not(feature = "real-directories"))]
pub(crate) fn remove_test_dir(resolved: &Path) {
    let mut dirs = test_dirs();
    if let Some(index) = dirs.iter().position(|dir| dir == resolved) {
        dirs.remove(index);
    }
}

/// Whether a resolved directory is in the set of test directories.
#[cfg(test)]
pub(crate) fn is_test_dir(resolved: &Path) -> bool {
    test_dirs().iter().any(|dir| dir == resolved)
}

/// The error for more symbolic links in one path than the system follows,
/// which a loop of links gives: `ELOOP`, as the system gives it.
#[cfg(not(feature = "real-directories"))]
fn too_many_links() -> io::Error {
    #[cfg(unix)]
    return io::Error::from_raw_os_error(libc::ELOOP);
    #[cfg(not(unix))]
    return io::Error::other(TOO_MANY_LINKS);
}

/// The message of [`too_many_links`] where the system has no `ELOOP`.
#[cfg(not(unix))]
const TOO_MANY_LINKS: &str = "too many levels of symbolic links";

/// Whether `error` is about a loop of symbolic links, or more links in one
/// path than the system follows.
pub fn is_link_loop(error: &FileAccessError) -> bool {
    let FileAccessError::Io { source, .. } = error else {
        return false;
    };
    #[cfg(unix)]
    return source.raw_os_error() == Some(libc::ELOOP);
    #[cfg(not(unix))]
    return source.kind() == io::ErrorKind::Other && source.to_string() == TOO_MANY_LINKS;
}

/// Resolves `path` as the file system would: relative to the current
/// directory, with `..` and symbolic links followed. For a part that does not
/// exist yet, the nearest existing parent is resolved.
#[cfg(not(feature = "real-directories"))]
fn resolve(path: &Path) -> io::Result<PathBuf> {
    let mut links = 0;
    resolve_counting(path, &mut links)
}

#[cfg(not(feature = "real-directories"))]
fn resolve_counting(path: &Path, links: &mut u32) -> io::Result<PathBuf> {
    // The limit of Linux for symbolic links in one path.
    const MAX_LINKS: u32 = 40;
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()?.join(path)
    };
    // `resolved` never contains a symbolic link, so `..` can remove its last
    // part.
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => resolved.push(component),
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            Component::Normal(name) => {
                resolved.push(name);
                match fs::symlink_metadata(&resolved) {
                    Ok(metadata) if metadata.file_type().is_symlink() => {
                        *links += 1;
                        if *links > MAX_LINKS {
                            return Err(too_many_links());
                        }
                        let target = fs::read_link(&resolved)?;
                        resolved.pop();
                        resolved = resolve_counting(&resolved.join(target), links)?;
                    }
                    Ok(_) => {}
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                        ) => {}
                    Err(error) => return Err(error),
                }
            }
        }
    }
    Ok(resolved)
}

/// Checks that `path` is inside a test directory, and returns it resolved.
///
/// The operation itself uses the given path, so that it acts on a symbolic
/// link rather than on its target, as the operation would without the check.
fn checked(path: &Path) -> Result<PathBuf, FileAccessError> {
    #[cfg(not(feature = "real-directories"))]
    {
        let resolved = resolve(path).map_err(|source| FileAccessError::Io {
            operation: "resolve",
            path: path.to_path_buf(),
            source,
        })?;
        if test_dirs().iter().any(|dir| resolved.starts_with(dir)) {
            Ok(resolved)
        } else {
            Err(FileAccessError::Outside {
                path: path.to_path_buf(),
            })
        }
    }
    #[cfg(feature = "real-directories")]
    Ok(path.to_path_buf())
}

/// Checks that `path` is inside a test directory: `..` and symbolic links are
/// followed, and for a path that does not exist yet, its nearest existing
/// parent is resolved. With the feature, every path is accepted.
pub fn check_path(path: &Path) -> Result<(), FileAccessError> {
    checked(path).map(drop)
}

fn io_error(operation: &'static str, path: &Path) -> impl FnOnce(io::Error) -> FileAccessError {
    let path = path.to_path_buf();
    move |source| FileAccessError::Io {
        operation,
        path,
        source,
    }
}

/// Reads a file, like [`std::fs::read`], after the check.
pub fn read(path: &Path) -> Result<Vec<u8>, FileAccessError> {
    check_path(path)?;
    fs::read(path).map_err(io_error("read", path))
}

/// Reads a text file, like [`std::fs::read_to_string`], after the check.
pub fn read_to_string(path: &Path) -> Result<String, FileAccessError> {
    check_path(path)?;
    fs::read_to_string(path).map_err(io_error("read", path))
}

/// Writes a file, like [`std::fs::write`], after the check.
pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), FileAccessError> {
    check_path(path)?;
    fs::write(path, contents).map_err(io_error("write", path))
}

/// Writes a file, like [`std::fs::write`], after the check, and waits until
/// its contents are on the disk, so that a rename after it never gives a file
/// that is empty or partly written after a power failure.
pub fn write_synced(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), FileAccessError> {
    use std::io::Write;
    check_path(path)?;
    let mut file = fs::File::create(path).map_err(io_error("write", path))?;
    file.write_all(contents.as_ref())
        .map_err(io_error("write", path))?;
    file.sync_all().map_err(io_error("sync", path))
}

/// Creates a new file with `contents`, after the check. If something already
/// exists at `path`, also a symbolic link, it is left as it is, and the error
/// has the kind [`io::ErrorKind::AlreadyExists`]. If writing fails after the
/// file was created, the file is removed again.
pub fn create_new(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), FileAccessError> {
    use std::io::Write;
    check_path(path)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(io_error("create", path))?;
    file.write_all(contents.as_ref()).map_err(|source| {
        drop(file);
        // Only the new file is removed, which nobody else has seen yet.
        let _ = fs::remove_file(path);
        io_error("write", path)(source)
    })
}

/// Opens a lock file, after the check, and creates it if it is missing. Its
/// contents are left as they are. The caller locks it with
/// [`File::lock`](fs::File::lock) or [`File::lock_shared`](fs::File::lock_shared).
pub fn open_lock_file(path: &Path) -> Result<fs::File, FileAccessError> {
    check_path(path)?;
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(io_error("open the lock file", path))
}

/// A lock that is held on a file from [`open_lock_file`], until this is
/// dropped.
///
/// Dropping it unlocks the file before closing it. Closing alone is not
/// enough: a child process that is started while the file is open holds a
/// copy of it, with the lock, until it runs its program, and a program
/// that gets the file, for example as its standard input, holds it until
/// it ends.
///
/// ```
/// use knapsac::file_access::{HeldLock, open_lock_file};
/// use knapsac::testing::TestDir;
///
/// let dir = TestDir::new();
/// let path = dir.join("build.lock");
/// let file = open_lock_file(&path).unwrap();
/// file.lock().unwrap();
/// drop(HeldLock::new(file));
/// open_lock_file(&path).unwrap().try_lock().unwrap();
/// ```
#[derive(Debug)]
pub struct HeldLock(fs::File);

impl HeldLock {
    /// Holds the lock on `file`, which the caller has locked.
    pub fn new(file: fs::File) -> HeldLock {
        HeldLock(file)
    }
}

impl Drop for HeldLock {
    fn drop(&mut self) {
        // If this fails, closing the file below still releases the lock,
        // once no child process holds a copy of it.
        let _ = self.0.unlock();
    }
}

/// Sets the time of change of a file to now, after the check, and creates the
/// file, empty, if it is missing. Its contents are left as they are.
pub fn touch(path: &Path) -> Result<(), FileAccessError> {
    check_path(path)?;
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(io_error("open", path))?;
    file.set_modified(SystemTime::now())
        .map_err(io_error("set the time of change of", path))
}

/// Creates a directory, like [`std::fs::create_dir`], after the check.
pub fn create_dir(path: &Path) -> Result<(), FileAccessError> {
    check_path(path)?;
    fs::create_dir(path).map_err(io_error("create the directory", path))
}

/// Creates a directory and its missing parents, like
/// [`std::fs::create_dir_all`], after the check.
pub fn create_dir_all(path: &Path) -> Result<(), FileAccessError> {
    check_path(path)?;
    fs::create_dir_all(path).map_err(io_error("create the directory", path))
}

/// Removes a file or a symbolic link, like [`std::fs::remove_file`], after
/// the check.
pub fn remove_file(path: &Path) -> Result<(), FileAccessError> {
    check_path(path)?;
    fs::remove_file(path).map_err(io_error("remove", path))
}

/// Removes an empty directory, like [`std::fs::remove_dir`], after the check.
pub fn remove_dir(path: &Path) -> Result<(), FileAccessError> {
    check_path(path)?;
    fs::remove_dir(path).map_err(io_error("remove the directory", path))
}

/// Removes a directory with its contents, like [`std::fs::remove_dir_all`],
/// after the check. Symbolic links inside it are removed, not followed.
pub fn remove_dir_all(path: &Path) -> Result<(), FileAccessError> {
    check_path(path)?;
    fs::remove_dir_all(path).map_err(io_error("remove the directory", path))
}

/// Removes the write permission of a file or directory, for the owner, the
/// group and others, after the check. A symbolic link is left as it is: the
/// system does not use its own permissions, and changing them would change
/// those of its target.
pub fn remove_write_permission(path: &Path) -> Result<(), FileAccessError> {
    check_path(path)?;
    remove_write_permission_unchecked(path)
}

/// Removes the write permission of every file and directory in the directory
/// `dir`, at any depth, as [`remove_write_permission`] does, but not of `dir`
/// itself. Only `dir` is checked, as in [`remove_dir_all`], and symbolic
/// links inside it are neither followed nor changed.
pub fn remove_write_permission_inside(dir: &Path) -> Result<(), FileAccessError> {
    check_path(dir)?;
    walk_without_links(dir, &mut |path, file_type| {
        if file_type.is_symlink() {
            Ok(())
        } else {
            remove_write_permission_unchecked(path)
        }
    })
}

/// Gives the owner write permission on the directory `dir`, and on every
/// directory in it at any depth, so that it can be removed. Only `dir` is
/// checked, as in [`remove_dir_all`], and symbolic links inside it are
/// neither followed nor changed. Files keep their permissions.
pub fn add_owner_write_permission_to_dirs(dir: &Path) -> Result<(), FileAccessError> {
    check_path(dir)?;
    add_owner_write_permission_unchecked(dir)?;
    walk_without_links(dir, &mut |path, file_type| {
        if file_type.is_dir() {
            add_owner_write_permission_unchecked(path)
        } else {
            Ok(())
        }
    })
}

/// Gives the owner write permission on a directory, after the check, but not
/// on what is in it. A symbolic link is left as it is.
pub fn add_owner_write_permission(dir: &Path) -> Result<(), FileAccessError> {
    check_path(dir)?;
    add_owner_write_permission_unchecked(dir)
}

fn remove_write_permission_unchecked(path: &Path) -> Result<(), FileAccessError> {
    const OPERATION: &str = "remove the write permission of";
    let metadata = fs::symlink_metadata(path).map_err(io_error(OPERATION, path))?;
    if metadata.file_type().is_symlink() {
        return Ok(());
    }
    let mut permissions = metadata.permissions();
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions).map_err(io_error(OPERATION, path))
}

fn add_owner_write_permission_unchecked(path: &Path) -> Result<(), FileAccessError> {
    const OPERATION: &str = "give the owner write permission on";
    let metadata = fs::symlink_metadata(path).map_err(io_error(OPERATION, path))?;
    if metadata.file_type().is_symlink() {
        return Ok(());
    }
    let mut permissions = metadata.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(permissions.mode() | 0o200);
    }
    #[cfg(not(unix))]
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions).map_err(io_error(OPERATION, path))
}

/// Calls `visit` for each path in the directory `dir` at any depth, with its
/// type without following a symbolic link, and goes into each directory
/// after `visit` returns. Links are not followed.
fn walk_without_links(
    dir: &Path,
    visit: &mut impl FnMut(&Path, fs::FileType) -> Result<(), FileAccessError>,
) -> Result<(), FileAccessError> {
    let entries = fs::read_dir(dir).map_err(io_error("list the directory", dir))?;
    for entry in entries {
        let entry = entry.map_err(io_error("list the directory", dir))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(io_error("read the metadata of", &path))?;
        visit(&path, file_type)?;
        if file_type.is_dir() {
            walk_without_links(&path, visit)?;
        }
    }
    Ok(())
}

/// Renames a file or directory, like [`std::fs::rename`], after checking both
/// paths.
pub fn rename(from: &Path, to: &Path) -> Result<(), FileAccessError> {
    check_path(from)?;
    check_path(to)?;
    fs::rename(from, to).map_err(|source| FileAccessError::Rename {
        from: from.to_path_buf(),
        to: to.to_path_buf(),
        source,
    })
}

/// Copies the contents of a file to a new or existing file, like
/// [`std::fs::copy`], after checking both paths. A symbolic link at `from`
/// is followed, so the copy is a regular file.
pub fn copy(from: &Path, to: &Path) -> Result<(), FileAccessError> {
    check_path(from)?;
    check_path(to)?;
    fs::copy(from, to).map(drop).map_err(io_error("copy", from))
}

/// The entries of a directory, sorted, after the check.
pub fn read_dir(path: &Path) -> Result<Vec<PathBuf>, FileAccessError> {
    check_path(path)?;
    let mut entries = fs::read_dir(path)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<io::Result<Vec<_>>>()
        })
        .map_err(io_error("list the directory", path))?;
    entries.sort();
    Ok(entries)
}

/// The metadata of a file, like [`std::fs::metadata`], after the check.
pub fn metadata(path: &Path) -> Result<fs::Metadata, FileAccessError> {
    check_path(path)?;
    fs::metadata(path).map_err(io_error("read the metadata of", path))
}

/// The metadata of a file without following a symbolic link, like
/// [`std::fs::symlink_metadata`], after the check.
pub fn symlink_metadata(path: &Path) -> Result<fs::Metadata, FileAccessError> {
    check_path(path)?;
    fs::symlink_metadata(path).map_err(io_error("read the metadata of", path))
}

/// The path that a symbolic link points to, like [`std::fs::read_link`],
/// after the check.
pub fn read_link(path: &Path) -> Result<PathBuf, FileAccessError> {
    check_path(path)?;
    fs::read_link(path).map_err(io_error("read the symbolic link", path))
}

/// The absolute path without `.`, `..` or symbolic links, like
/// [`std::fs::canonicalize`], after the check.
pub fn canonicalize(path: &Path) -> Result<PathBuf, FileAccessError> {
    check_path(path)?;
    fs::canonicalize(path).map_err(io_error("resolve", path))
}

/// Whether a file exists, like [`std::fs::exists`], after the check.
pub fn exists(path: &Path) -> Result<bool, FileAccessError> {
    check_path(path)?;
    fs::exists(path).map_err(io_error("check whether there is", path))
}

/// Finds a program that can be run, also outside the test directories.
///
/// For a name without `/`, this looks in each directory of `search_path`,
/// which has the form of `PATH`. For a path, it checks that the path is such a
/// program. It reads only what the file system says about the file, not its
/// contents.
pub fn find_program(name: &OsStr, search_path: &OsStr) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    if name.as_encoded_bytes().contains(&b'/') {
        let path = PathBuf::from(name);
        return is_program(&path).then_some(path);
    }
    env::split_paths(search_path)
        // An empty part would mean the current directory.
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(name))
        .find(|candidate| is_program(candidate))
}

fn is_program(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    metadata.is_file()
}

/// What [`list_dir`] gives for each entry of a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    /// The name of the entry.
    pub name: OsString,
    /// Its size in bytes.
    pub size: u64,
    /// Its time of change.
    pub modified: SystemTime,
    /// Whether it is a regular file, or a symbolic link to one.
    pub is_file: bool,
}

/// Lists a directory, also outside the test directories: the name, size and
/// time of change of each entry, sorted by name, without their contents.
///
/// A symbolic link is followed, unless its target is missing.
pub fn list_dir(dir: &Path) -> Result<Vec<FileInfo>, FileAccessError> {
    let entries = fs::read_dir(dir).map_err(io_error("list the directory", dir))?;
    let mut infos = Vec::new();
    for entry in entries {
        let entry = entry.map_err(io_error("list the directory", dir))?;
        let path = entry.path();
        let metadata = match fs::metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => fs::symlink_metadata(&path),
            other => other,
        }
        .map_err(io_error("read the metadata of", &path))?;
        let modified = metadata
            .modified()
            .map_err(io_error("read the time of change of", &path))?;
        infos.push(FileInfo {
            name: entry.file_name(),
            size: metadata.len(),
            modified,
            is_file: metadata.is_file(),
        });
    }
    infos.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(infos)
}
