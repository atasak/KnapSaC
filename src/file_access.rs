//! Restricted file access (see `doc/design/file-access.md`).
//!
//! Without the feature `real-directories`, KnapSaC only uses files inside the
//! *test directories*, a set that is global for the whole process. Every
//! operation on files goes through the functions of this module, which check
//! each path before the operation. A path outside is refused, never
//! redirected, so a refused operation changes nothing.
//!
//! [`find_program`] and [`list_dir`] are the only exceptions: they read what
//! the file system says about files outside the test directories, and cannot
//! write.
//!
//! The functions that run `git` leave out the user's Git configuration, and
//! [`check_remote`] only accepts local remotes inside a test directory.
//!
//! With the feature, there are no checks at all.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;
use std::{env, fs};

#[cfg(not(feature = "real-directories"))]
use std::path::Component;
#[cfg(not(feature = "real-directories"))]
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The line that every call of the program prints first, without the feature.
#[cfg(not(feature = "real-directories"))]
pub const WARNING: &str = "warning: this KnapSaC is built without `real-directories` and only uses files in KNAPSAC_TEST_DIR; see doc/design/file-access.md in KnapSaC's repository";

/// An error of restricted file access, or of an operation on files or `git`
/// that the checks allowed.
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
    /// The `git` program cannot be started.
    #[error("cannot run `git`, which KnapSaC needs")]
    GitMissing(#[source] io::Error),
    /// A `git` command failed. Its standard error is not in the message, but
    /// in the [details](FileAccessError::details).
    #[error("`{command}` failed ({status})")]
    GitFailed {
        /// The command with its arguments.
        command: String,
        /// How `git` exited.
        status: std::process::ExitStatus,
        /// What `git` wrote on standard error.
        stderr: String,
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

impl FileAccessError {
    /// The lines that the program prints below the `error:` line, before the
    /// causes: the standard error of a failed `git` command, and nothing for
    /// the other errors.
    pub fn details(&self) -> Vec<&str> {
        match self {
            FileAccessError::GitFailed { stderr, .. } => stderr.lines().collect(),
            _ => Vec::new(),
        }
    }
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
                            return Err(io::Error::other("too many levels of symbolic links"));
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
        });
    }
    infos.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(infos)
}

/// Checks a Git remote before `git` uses it.
///
/// Without the feature, only a path or a `file://` URL inside a test
/// directory is accepted. Others, such as `https` and `ssh`, are refused.
pub fn check_remote(url: &str) -> Result<(), FileAccessError> {
    #[cfg(not(feature = "real-directories"))]
    {
        let path = local_remote_path(url).ok_or_else(|| FileAccessError::RemoteNotLocal {
            url: url.to_string(),
        })?;
        check_path(&path)
    }
    #[cfg(feature = "real-directories")]
    {
        let _ = url;
        Ok(())
    }
}

/// The path of a local remote, or `None` for a URL that `git` would not
/// read as a local path.
#[cfg(not(feature = "real-directories"))]
fn local_remote_path(url: &str) -> Option<PathBuf> {
    if let Some(rest) = url.strip_prefix("file://") {
        // `file://host/path` names another host.
        return rest.starts_with('/').then(|| PathBuf::from(rest));
    }
    if url.is_empty() || url.contains("://") {
        return None;
    }
    // `git` reads `host:path` as SSH if no `/` comes before the first `:`.
    if let Some(colon) = url.find(':') {
        if !url[..colon].contains('/') {
            return None;
        }
    }
    Some(PathBuf::from(url))
}

/// The variables that would make `git` use another repository than the one
/// that KnapSaC names, which every build removes.
const REPOSITORY_VARIABLES: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
];

/// The variables that would make `git` search for a repository elsewhere, or
/// use other settings than the ones that KnapSaC gives, which a build without
/// the feature also removes.
#[cfg(not(feature = "real-directories"))]
const TEST_GIT_VARIABLES: &[&str] = &[
    "GIT_CEILING_DIRECTORIES",
    "GIT_DISCOVERY_ACROSS_FILESYSTEM",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_SYSTEM",
];

/// A command that runs `git`.
///
/// It removes the variables that would make `git` use another repository,
/// such as `GIT_DIR` from a Git hook. Without the feature, it also leaves out
/// the user's and the system's Git configuration, and allows no protocol
/// except `file`.
pub fn git_command() -> Command {
    let mut command = Command::new("git");
    for variable in REPOSITORY_VARIABLES {
        command.env_remove(variable);
    }
    #[cfg(not(feature = "real-directories"))]
    {
        for variable in TEST_GIT_VARIABLES {
            command.env_remove(variable);
        }
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "protocol.allow=never",
                "-c",
                "protocol.file.allow=always",
            ]);
    }
    command
}

/// Runs a `git` command, and returns its standard output if it succeeds.
pub fn run_git(command: &mut Command) -> Result<String, FileAccessError> {
    let output = command.output().map_err(FileAccessError::GitMissing)?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(git_failed(command, &output))
    }
}

fn git_failed(command: &Command, output: &Output) -> FileAccessError {
    let arguments: Vec<_> = command.get_args().map(OsStr::to_string_lossy).collect();
    FileAccessError::GitFailed {
        command: format!("git {}", arguments.join(" ")),
        status: output.status,
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
    }
}

/// The root of the repository that `git rev-parse --show-toplevel` finds in
/// `dir` or its parents, or `None` if it finds none. `output` shows the call
/// with `--verbose`.
///
/// Without the feature, the search stops at the test directory
/// (`GIT_CEILING_DIRECTORIES`), and a root outside the test directories is an
/// error.
pub fn repository_root(
    dir: &Path,
    output: &crate::output::Output,
) -> Result<Option<PathBuf>, FileAccessError> {
    let resolved = checked(dir)?;
    let mut command = git_command();
    #[cfg(not(feature = "real-directories"))]
    {
        let ceilings: Vec<PathBuf> = test_dirs()
            .iter()
            .filter(|test_dir| resolved.starts_with(test_dir))
            .cloned()
            .collect();
        let ceilings = env::join_paths(ceilings).map_err(|_| FileAccessError::Outside {
            path: dir.to_path_buf(),
        })?;
        command.env("GIT_CEILING_DIRECTORIES", ceilings);
    }
    // The error for a missing repository is recognized by its English text.
    command
        .env("LC_ALL", "C")
        .arg("-C")
        .arg(&resolved)
        .args(["rev-parse", "--show-toplevel"]);
    output.running(&command);
    let result = command.output().map_err(FileAccessError::GitMissing)?;
    if !result.status.success() {
        return if String::from_utf8_lossy(&result.stderr).contains("not a git repository") {
            Ok(None)
        } else {
            Err(git_failed(&command, &result))
        };
    }
    let root = PathBuf::from(String::from_utf8_lossy(&result.stdout).trim_end_matches('\n'));
    match check_path(&root) {
        Ok(()) => Ok(Some(root)),
        Err(FileAccessError::Outside { .. }) => Err(FileAccessError::RepositoryOutside {
            path: dir.to_path_buf(),
            root,
        }),
        Err(error) => Err(error),
    }
}
