//! Running the `git` program (see "Talking to Git" in
//! `doc/design/central-cache.md`).
//!
//! A command makes one [`Git`] and runs every call of `git` through it. Before
//! its first other call, [`Git`] runs `git --version` once, and stops with
//! [`GitError::TooOld`] for a version older than 2.24, which does not know
//! `--end-of-options`. The environment of each call, and the check of a
//! remote, come from [restricted file access](crate::file_access::git).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use crate::file_access::git::{
    check_remote, check_repository_root, git_command_with, limit_repository_search,
};
use crate::file_access::{self, FileAccessError};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, RefName};
use crate::output::Output;

/// The oldest version of Git that KnapSaC uses, as major and minor version.
const MIN_VERSION: (u64, u64) = (2, 24);

/// An error of running `git`.
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    /// The `git` program cannot be started.
    #[error("cannot run `git`, which KnapSaC needs")]
    Missing(#[source] io::Error),
    /// A `git` command failed. Its standard error is not in the message, but
    /// in the [details](GitError::details).
    #[error("`{command}` failed ({status})")]
    Failed {
        /// The command with its arguments.
        command: String,
        /// How `git` exited.
        status: ExitStatus,
        /// What `git` wrote on standard error.
        stderr: String,
    },
    /// `git --version` gives a version older than 2.24, or output that does
    /// not start with `git version <major>.<minor>`.
    #[error("KnapSaC needs Git 2.24 or newer, but `git --version` gives: {output}")]
    TooOld {
        /// What `git --version` wrote, without the line break at the end.
        output: String,
    },
    /// A `git` command wrote a line that KnapSaC does not understand.
    #[error("`{command}` gives a line that KnapSaC does not understand: `{line}`")]
    UnexpectedOutput {
        /// The command with its arguments.
        command: String,
        /// The line.
        line: String,
    },
    /// A remote has no branch with this name.
    #[error("{url} has no branch `{branch}`")]
    MissingBranch {
        /// The remote.
        url: String,
        /// The branch.
        branch: RefName,
    },
    /// A path or remote that restricted file access refuses, before `git`
    /// runs.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

impl GitError {
    /// The lines that the program prints below the `error:` line, before the
    /// causes: the standard error of a failed `git` command, and nothing for
    /// the other errors.
    pub fn details(&self) -> Vec<&str> {
        match self {
            GitError::Failed { stderr, .. } => stderr.lines().collect(),
            _ => Vec::new(),
        }
    }
}

/// A tag of a remote repository, with the commit that it points to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tag {
    /// The tag's name, without `refs/tags/`.
    pub name: RefName,
    /// The commit: for an annotated tag, the commit that the tag object
    /// points to.
    pub commit: Commit,
}

/// The `git` of one command, which checks its version once, before its first
/// other call.
///
/// ```
/// use knapsac::git::Git;
/// use knapsac::manifest::git_url::GitUrl;
/// use knapsac::testing::{TestDir, no_output};
///
/// let dir = TestDir::new();
/// let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
/// dir.tag(&remote, "v1.0.0", false);
/// let output = no_output();
/// let git = Git::new(&output);
/// let url = GitUrl::new(remote.to_str().unwrap()).unwrap();
/// let tags = git.list_tags(&url).unwrap();
/// assert_eq!(tags.len(), 1);
/// assert_eq!(tags[0].name.as_str(), "v1.0.0");
/// ```
pub struct Git<'a> {
    program: OsString,
    output: &'a Output,
    terminal: bool,
    version_checked: Cell<bool>,
}

impl<'a> Git<'a> {
    /// The `git` in `PATH`, without a terminal. `output` gets every call with
    /// `--verbose`.
    pub fn new(output: &'a Output) -> Self {
        Git {
            program: OsString::from("git"),
            output,
            terminal: false,
            version_checked: Cell::new(false),
        }
    }

    /// Runs `program` instead of the `git` in `PATH`, such as a stand-in in a
    /// test.
    pub fn with_program(self, program: impl Into<OsString>) -> Self {
        Git {
            program: program.into(),
            ..self
        }
    }

    /// Whether `git` may ask the user on the terminal, such as for a
    /// password. Without a terminal, `GIT_TERMINAL_PROMPT=0` makes it fail
    /// instead.
    pub fn with_terminal(self, terminal: bool) -> Self {
        Git { terminal, ..self }
    }

    /// A command that runs `git` with the environment of
    /// [`git_command_with`], and
    /// the settings that would change downloaded files overridden.
    pub fn command(&self) -> Command {
        let mut command = git_command_with(&self.program);
        command.args([
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.eol=lf",
            "-c",
            "submodule.recurse=false",
        ]);
        command.env("GIT_LFS_SKIP_SMUDGE", "1");
        if !self.terminal {
            command.env("GIT_TERMINAL_PROMPT", "0");
        }
        command
    }

    /// Runs a command of [`command`](Git::command), after checking the
    /// version of `git` if this is the first call, and returns its standard
    /// output if it succeeds.
    pub fn run(&self, command: &mut Command) -> Result<String, GitError> {
        self.run_bytes(command)
            .map(|stdout| String::from_utf8_lossy(&stdout).into_owned())
    }

    /// As [`run`](Git::run), but returns the standard output as it is.
    fn run_bytes(&self, command: &mut Command) -> Result<Vec<u8>, GitError> {
        self.check_version()?;
        self.output.running(command);
        run_git_bytes(command)
    }

    /// Runs `git --version` once, and checks that it is 2.24 or newer.
    fn check_version(&self) -> Result<(), GitError> {
        if self.version_checked.get() {
            return Ok(());
        }
        let mut command = self.command();
        command.arg("--version");
        self.output.running(&command);
        let text = run_git(&mut command)?;
        let text = text.trim_end();
        if !is_supported_version(text) {
            return Err(GitError::TooOld {
                output: text.to_string(),
            });
        }
        self.version_checked.set(true);
        Ok(())
    }

    /// The root of the repository that `git rev-parse --show-toplevel` finds
    /// in `dir` or its parents, or `None` if it finds none.
    ///
    /// Without the feature, the search stops at the test directory
    /// (`GIT_CEILING_DIRECTORIES`), and a root outside the test directories is
    /// an error.
    pub fn repository_root(&self, dir: &Path) -> Result<Option<PathBuf>, GitError> {
        let mut command = self.command();
        let resolved = limit_repository_search(&mut command, dir)?;
        // The error for a missing repository is recognized by its English text.
        command
            .env("LC_ALL", "C")
            .arg("-C")
            .arg(&resolved)
            .args(["rev-parse", "--show-toplevel"]);
        let stdout = match self.run(&mut command) {
            Ok(stdout) => stdout,
            Err(GitError::Failed { stderr, .. }) if stderr.contains("not a git repository") => {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let root = PathBuf::from(stdout.trim_end_matches('\n'));
        check_repository_root(dir, &root)?;
        Ok(Some(root))
    }

    /// The tags of the repository at `url`, sorted by name, each with its
    /// commit, from `git ls-remote --tags`, without downloading the
    /// repository.
    ///
    /// The URL is checked before `git` runs (see
    /// [`check_remote`]).
    pub fn list_tags(&self, url: &GitUrl) -> Result<Vec<Tag>, GitError> {
        check_remote(url.as_str())?;
        let mut command = self.command();
        // `ls-remote` needs no repository. A `--git-dir` that is not one keeps
        // `git` from using the repository of the directory that KnapSaC runs
        // in, with its settings.
        command
            .arg("--git-dir=/dev/null")
            .args(["ls-remote", "--tags", "--end-of-options"])
            .arg(url.as_str());
        let stdout = self.run(&mut command)?;
        parse_tags(&stdout).map_err(|line| GitError::UnexpectedOutput {
            command: command_text(&command),
            line: line.to_string(),
        })
    }

    /// The commit of the branch `branch` of the repository at `url`, from
    /// `git ls-remote`, without downloading the repository.
    ///
    /// The URL is checked before `git` runs (see [`check_remote`]). A branch
    /// that the remote does not have is [`GitError::MissingBranch`].
    pub fn branch_commit(&self, url: &GitUrl, branch: &RefName) -> Result<Commit, GitError> {
        check_remote(url.as_str())?;
        let reference = format!("refs/heads/{branch}");
        let mut command = self.command();
        // As in `list_tags`, `--git-dir` keeps `git` from using a repository
        // of the directory that KnapSaC runs in.
        command
            .arg("--git-dir=/dev/null")
            .args(["ls-remote", "--end-of-options"])
            .arg(url.as_str())
            .arg(&reference);
        let stdout = self.run(&mut command)?;
        // `ls-remote` matches the pattern against the end of each ref, so a
        // longer ref that ends in it may also be listed.
        for line in stdout.lines() {
            let parsed = line
                .split_once('\t')
                .and_then(|(commit, name)| Some((Commit::new(commit).ok()?, name)));
            match parsed {
                Some((commit, name)) if name == reference => return Ok(commit),
                Some(_) => {}
                None => {
                    return Err(GitError::UnexpectedOutput {
                        command: command_text(&command),
                        line: line.to_string(),
                    });
                }
            }
        }
        Err(GitError::MissingBranch {
            url: url.to_string(),
            branch: branch.clone(),
        })
    }

    /// Creates an empty bare repository at `git_dir`, which must not exist,
    /// for a download.
    pub fn init_bare(&self, git_dir: &Path) -> Result<(), GitError> {
        file_access::check_path(git_dir)?;
        let mut command = self.command();
        command.args(["init", "--bare", "--quiet"]).arg(git_dir);
        self.run(&mut command)?;
        Ok(())
    }

    /// Fetches the tag `tag` of the repository at `url` into the bare
    /// repository `git_dir`, with only the commit that it points to and no
    /// history, and returns that commit, or `None` if the remote has no such
    /// tag.
    ///
    /// The URL is checked before `git` runs (see [`check_remote`]).
    pub fn fetch_tag(
        &self,
        git_dir: &Path,
        url: &GitUrl,
        tag: &RefName,
    ) -> Result<Option<Commit>, GitError> {
        missing_tag_is_none(self.fetch(git_dir, url, &format!("refs/tags/{tag}")))
    }

    /// Creates an empty bare repository at `git_dir`, which must not exist,
    /// whose remote `origin` is `url`, and which may fetch the contents of
    /// files from it later: a partial clone that
    /// [`fetch_tag_without_contents`](Git::fetch_tag_without_contents) and
    /// [`fetch_commit_without_contents`](Git::fetch_commit_without_contents)
    /// fill. The settings are stored in the repository, because each later
    /// call needs them.
    ///
    /// The URL is checked before `git` runs (see [`check_remote`]).
    pub fn init_partial(&self, git_dir: &Path, url: &GitUrl) -> Result<(), GitError> {
        check_remote(url.as_str())?;
        self.init_bare(git_dir)?;
        let settings: [&[&str]; 5] = [
            &["core.repositoryformatversion", "1"],
            &["extensions.partialClone", "origin"],
            &["--end-of-options", "remote.origin.url", url.as_str()],
            &["remote.origin.promisor", "true"],
            &["remote.origin.partialclonefilter", "blob:none"],
        ];
        for setting in settings {
            let mut command = self.command();
            command
                .arg(git_dir_option(git_dir))
                .arg("config")
                .args(setting);
            self.run(&mut command)?;
        }
        Ok(())
    }

    /// Fetches the tag `tag` of the remote `origin` into the partial clone
    /// `git_dir` (see [`init_partial`](Git::init_partial)), with the commit
    /// that it points to and its directories, but without the contents of
    /// its files, and returns that commit, or `None` if the remote has no
    /// such tag.
    pub fn fetch_tag_without_contents(
        &self,
        git_dir: &Path,
        tag: &RefName,
    ) -> Result<Option<Commit>, GitError> {
        missing_tag_is_none(self.fetch_from(
            git_dir,
            &["--filter=blob:none"],
            OsStr::new("origin"),
            &format!("refs/tags/{tag}"),
        ))
    }

    /// Fetches the commit `commit` of the remote `origin` into the partial
    /// clone `git_dir` (see [`init_partial`](Git::init_partial)), with its
    /// directories, but without the contents of its files and without its
    /// history, and returns the commit that was fetched, which a caller
    /// compares with `commit`.
    pub fn fetch_commit_without_contents(
        &self,
        git_dir: &Path,
        commit: &Commit,
    ) -> Result<Commit, GitError> {
        self.fetch_from(
            git_dir,
            &["--filter=blob:none"],
            OsStr::new("origin"),
            commit.as_str(),
        )
    }

    /// The mode of `path` in the tree of `commit`, such as `040000` for a
    /// directory, `100644` for a file and `120000` for a symbolic link, from
    /// `git ls-tree`, or `None` if the tree does not list it.
    ///
    /// `path` is relative to the root of the repository, with `/`. It is
    /// taken literally, not as a pattern. `git ls-tree` lists nothing for a
    /// path through a symbolic link, so a caller asks for each part of a
    /// path.
    pub fn tree_mode(
        &self,
        git_dir: &Path,
        commit: &Commit,
        path: &str,
    ) -> Result<Option<String>, GitError> {
        file_access::check_path(git_dir)?;
        let mut command = self.command();
        command
            .env("GIT_LITERAL_PATHSPECS", "1")
            .arg(git_dir_option(git_dir))
            .args(["ls-tree", "--end-of-options", commit.as_str(), "--", path]);
        let stdout = self.run(&mut command)?;
        let unexpected = |line: &str| GitError::UnexpectedOutput {
            command: command_text(&command),
            line: line.to_string(),
        };
        let mut lines = stdout.lines();
        let Some(line) = lines.next() else {
            return Ok(None);
        };
        if let Some(other) = lines.next() {
            return Err(unexpected(other));
        }
        // `<mode> SP <type> SP <object> TAB <path>`
        let mode = line
            .split_once('\t')
            .and_then(|(info, _)| info.split(' ').next())
            .filter(|mode| !mode.is_empty() && mode.bytes().all(|b| b.is_ascii_digit()));
        match mode {
            Some(mode) => Ok(Some(mode.to_string())),
            None => Err(unexpected(line)),
        }
    }

    /// The contents of the file `path` in the tree of `commit`, from
    /// `git cat-file -p`. In a partial clone, `git` fetches them from the
    /// remote first.
    pub fn read_file(
        &self,
        git_dir: &Path,
        commit: &Commit,
        path: &str,
    ) -> Result<Vec<u8>, GitError> {
        file_access::check_path(git_dir)?;
        let mut command = self.command();
        command
            .arg(git_dir_option(git_dir))
            .args(["cat-file", "-p"])
            .arg(format!("{commit}:{path}"));
        self.run_bytes(&mut command)
    }

    /// Fetches the commit `commit` of the repository at `url` into the bare
    /// repository `git_dir`, without its history, and returns the commit
    /// that was fetched, which a caller compares with `commit`.
    ///
    /// The URL is checked before `git` runs (see [`check_remote`]).
    pub fn fetch_commit(
        &self,
        git_dir: &Path,
        url: &GitUrl,
        commit: &Commit,
    ) -> Result<Commit, GitError> {
        self.fetch(git_dir, url, commit.as_str())
    }

    /// Fetches `what`, a ref or a commit, with `--depth 1`, and returns the
    /// commit of `FETCH_HEAD`.
    fn fetch(&self, git_dir: &Path, url: &GitUrl, what: &str) -> Result<Commit, GitError> {
        check_remote(url.as_str())?;
        self.fetch_from(git_dir, &[], OsStr::new(url.as_str()), what)
    }

    /// Fetches `what` with `--depth 1` and the `options`, from `remote`, a URL
    /// or the name of a remote, and returns the commit of `FETCH_HEAD`.
    fn fetch_from(
        &self,
        git_dir: &Path,
        options: &[&str],
        remote: &OsStr,
        what: &str,
    ) -> Result<Commit, GitError> {
        file_access::check_path(git_dir)?;
        let mut command = self.command();
        command
            .env("LC_ALL", "C")
            .arg(git_dir_option(git_dir))
            .args(["fetch", "--depth", "1"])
            .args(options)
            .args(["--no-tags", "--quiet", "--end-of-options"])
            .arg(remote)
            .arg(what);
        self.run(&mut command)?;
        let mut command = self.command();
        command
            .arg(git_dir_option(git_dir))
            .args(["rev-parse", "FETCH_HEAD^{commit}"]);
        let stdout = self.run(&mut command)?;
        let line = stdout.trim_end_matches('\n');
        Commit::new(line).map_err(|_| GitError::UnexpectedOutput {
            command: command_text(&command),
            line: line.to_string(),
        })
    }

    /// Writes the files of `commit`, which the bare repository `git_dir`
    /// holds, into the directory `work_tree`.
    pub fn checkout(
        &self,
        git_dir: &Path,
        work_tree: &Path,
        commit: &Commit,
    ) -> Result<(), GitError> {
        file_access::check_path(git_dir)?;
        file_access::check_path(work_tree)?;
        let mut work_tree_option = OsString::from("--work-tree=");
        work_tree_option.push(work_tree);
        let mut command = self.command();
        command
            .arg(git_dir_option(git_dir))
            .arg(work_tree_option)
            .args(["checkout", "--force", "--quiet", commit.as_str(), "--", "."]);
        self.run(&mut command)?;
        Ok(())
    }
}

/// The result of fetching a tag, with `None` if the remote has no such tag.
fn missing_tag_is_none(fetched: Result<Commit, GitError>) -> Result<Option<Commit>, GitError> {
    match fetched {
        Ok(commit) => Ok(Some(commit)),
        // The error is recognized by its English text.
        Err(GitError::Failed { stderr, .. })
            if stderr.contains("couldn't find remote ref refs/tags/") =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// The option `--git-dir=<git_dir>`.
fn git_dir_option(git_dir: &Path) -> OsString {
    let mut option = OsString::from("--git-dir=");
    option.push(git_dir);
    option
}

/// Whether the output of `git --version` starts with
/// `git version <major>.<minor>`, at least [`MIN_VERSION`]. A suffix, such as
/// `.1 (Apple Git-146)` or `.1.windows.1`, may follow.
fn is_supported_version(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("git version ") else {
        return false;
    };
    let Some((major, rest)) = leading_number(rest) else {
        return false;
    };
    let Some((minor, _)) = rest.strip_prefix('.').and_then(leading_number) else {
        return false;
    };
    (major, minor) >= MIN_VERSION
}

/// The decimal number at the start of `text`, and the rest.
fn leading_number(text: &str) -> Option<(u64, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    // A number too large for `u64` is certainly new enough.
    let digits = &text[..end];
    if digits.is_empty() {
        return None;
    }
    Some((digits.parse().unwrap_or(u64::MAX), &text[end..]))
}

/// The tags in the output of `git ls-remote --tags`, or the first line that
/// is not `<commit>\trefs/tags/<tag>`, with `^{}` after the tag for the commit
/// of an annotated tag.
fn parse_tags(stdout: &str) -> Result<Vec<Tag>, &str> {
    // For each tag: the commit of its own line, and that of its `^{}` line.
    let mut tags: BTreeMap<RefName, (Option<Commit>, Option<Commit>)> = BTreeMap::new();
    for line in stdout.lines() {
        let parsed = line.split_once('\t').and_then(|(commit, reference)| {
            let commit = Commit::new(commit).ok()?;
            let name = reference.strip_prefix("refs/tags/")?;
            let (name, peeled) = match name.strip_suffix("^{}") {
                Some(name) => (name, true),
                None => (name, false),
            };
            Some((RefName::new(name).ok()?, commit, peeled))
        });
        let Some((name, commit, peeled)) = parsed else {
            return Err(line);
        };
        let entry = tags.entry(name).or_default();
        if peeled {
            entry.1 = Some(commit);
        } else {
            entry.0 = Some(commit);
        }
    }
    Ok(tags
        .into_iter()
        .filter_map(|(name, (own, peeled))| {
            Some(Tag {
                name,
                commit: peeled.or(own)?,
            })
        })
        .collect())
}

/// Runs a `git` command without checking the version, and returns its
/// standard output if it succeeds. A command of KnapSaC uses [`Git::run`]
/// instead; this is for the setup of tests.
pub fn run_git(command: &mut Command) -> Result<String, GitError> {
    run_git_bytes(command).map(|stdout| String::from_utf8_lossy(&stdout).into_owned())
}

/// As [`run_git`], but returns the standard output as it is.
fn run_git_bytes(command: &mut Command) -> Result<Vec<u8>, GitError> {
    let output = command.output().map_err(GitError::Missing)?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(GitError::Failed {
            command: command_text(command),
            status: output.status,
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        })
    }
}

/// The command line of a `git` command, for an error.
fn command_text(command: &Command) -> String {
    let arguments: Vec<_> = command.get_args().map(OsStr::to_string_lossy).collect();
    format!("git {}", arguments.join(" "))
}
