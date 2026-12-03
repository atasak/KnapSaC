//! Running `git` with restricted file access: the environment of every call,
//! the check of a remote, and finding the root of a repository.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[cfg(not(feature = "real-directories"))]
use std::env;

#[cfg(not(feature = "real-directories"))]
use super::test_dirs;
use super::{FileAccessError, check_path, checked};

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
