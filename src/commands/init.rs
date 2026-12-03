//! `knapsac init`: makes a directory into a new project (see "`knapsac init`"
//! in `doc/design/configuration-file.md`).
//!
//! [`init`] checks everything before it changes anything. Once it starts to
//! change the directory, a failure undoes what it did: it removes only what
//! it created, and gives an existing `.gitignore` its old contents back. Each
//! file is created only if it does not exist yet, so a file that appears
//! while `init` asks its question is never overwritten.

use std::io;
use std::path::{Component, Path, PathBuf};

use crate::file_access::git::{git_command, run_git};
use crate::file_access::{self, FileAccessError};
use crate::manifest::configuration::FILE_NAME;
use crate::manifest::identifiers::{IdentifierError, ModuleName, PackageName};
use crate::output::Output;

/// The line of `.gitignore` that makes Git ignore the build directory.
const IGNORE_TARGET: &[u8] = b"/target/";

/// An error of `knapsac init`.
#[derive(Debug, thiserror::Error)]
pub enum InitError {
    /// The base name of the project's directory is not a valid package name,
    /// and no `--name` was given.
    #[error("the name of the directory `{}` is not a valid package name", dir.display())]
    InvalidName {
        /// The project's directory.
        dir: PathBuf,
        /// The rule that the name breaks.
        #[source]
        source: IdentifierError,
    },
    /// A path that must be a directory is something else.
    #[error("`{}` is not a directory", path.display())]
    NotADirectory {
        /// The path.
        path: PathBuf,
    },
    /// The directory already has a `KnapSaC.toml`.
    #[error("`{}` already exists, so the directory is already a package", path.display())]
    AlreadyAPackage {
        /// The path of the `KnapSaC.toml`.
        path: PathBuf,
    },
    /// A file that `init` would create already exists.
    #[error("`{}` already exists, and KnapSaC does not overwrite it", path.display())]
    Exists {
        /// The path of the file.
        path: PathBuf,
    },
    /// The directory is not empty, there is no terminal to ask whether to add
    /// the project to it, and `--existing-project` was not given.
    #[error("`{}` is not empty, and there is no terminal to ask whether to add the project to it", dir.display())]
    NotEmpty {
        /// The project's directory.
        dir: PathBuf,
    },
    /// The user answered no to the question for a directory that is not
    /// empty.
    #[error("cancelled, because `{}` is not empty; nothing was changed", dir.display())]
    Cancelled {
        /// The project's directory.
        dir: PathBuf,
    },
    /// The answer to the question cannot be read.
    #[error("cannot read the answer to the question")]
    Question(#[source] io::Error),
    /// An operation on a file or `git` failed.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

impl InitError {
    /// The lines that the program prints below the `error:` line: the
    /// suggestion of an option, or the standard error of a failed `git`.
    pub fn details(&self) -> Vec<&str> {
        match self {
            InitError::InvalidName { .. } => {
                vec!["To give the package another name, use `--name <name>`."]
            }
            InitError::NotEmpty { .. } => {
                vec!["To add the project to it without asking, use `--existing-project`."]
            }
            InitError::FileAccess(error) => error.details(),
            _ => Vec::new(),
        }
    }
}

/// What `knapsac init` is asked to do: its options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitOptions {
    /// The project's directory, as an absolute path. It may not exist yet.
    pub dir: PathBuf,
    /// The package's name, from `--name`. Without it, the base name of `dir`.
    pub name: Option<PackageName>,
    /// `--lib`: a library instead of an executable.
    pub lib: bool,
    /// Whether to run `git init`; `--no-git` makes it `false`.
    pub git: bool,
    /// `--existing-project`: add the project to a directory that is not
    /// empty, without asking.
    pub existing_project: bool,
}

/// Asks the user whether to add the project to the directory, which is not
/// empty, and returns the answer: `true` for yes.
pub type Ask<'a> = &'a mut dyn FnMut(&Path) -> io::Result<bool>;

/// Makes `options.dir` into a new project, and returns the package's name.
///
/// `.` and `..` are first removed from `options.dir` as text, so that
/// `new/..` is the directory that contains `new`, also when `new` does not
/// exist.
///
/// `ask` is `None` without a terminal. It is only called for a directory
/// that is not empty, without `--existing-project`. `output` gets the calls of
/// `git` with `--verbose`, warnings for what could not be undone after a
/// failure, and the status line at the end.
///
/// ```
/// use knapsac::commands::init::{InitOptions, init};
/// use knapsac::output::{Output, Verbosity};
/// use knapsac::testing::{OutputBuffer, TestDir};
///
/// let dir = TestDir::new();
/// let options = InitOptions {
///     dir: dir.join("matrix"),
///     name: None,
///     lib: false,
///     git: false,
///     existing_project: false,
/// };
/// let output = Output::to_writer(Verbosity::Normal, false, Box::new(OutputBuffer::default()));
/// let name = init(&options, None, &output).unwrap();
/// assert_eq!(name.as_str(), "matrix");
/// assert!(dir.join("matrix").join("src").join("main.sac").exists());
/// ```
pub fn init(
    options: &InitOptions,
    ask: Option<Ask<'_>>,
    output: &Output,
) -> Result<PackageName, InitError> {
    let options = &InitOptions {
        dir: without_dots(&options.dir),
        ..options.clone()
    };
    let dir = &options.dir;
    let name = match &options.name {
        Some(name) => name.clone(),
        None => default_name(dir)?,
    };
    let plan = Plan::check(options, &name, output)?;
    if !plan.empty && !options.existing_project {
        let yes = match ask {
            None => return Err(InitError::NotEmpty { dir: dir.clone() }),
            Some(ask) => ask(dir).map_err(InitError::Question)?,
        };
        if !yes {
            return Err(InitError::Cancelled { dir: dir.clone() });
        }
    }
    let mut undo = Undo::default();
    match plan.carry_out(&name, options, output, &mut undo) {
        Ok(()) => {
            let kind = if options.lib { "library" } else { "executable" };
            output.status(
                "Created",
                format!("package {name} ({kind}) in {}", dir.display()),
            );
            Ok(name)
        }
        Err(error) => {
            undo.carry_out(output);
            Err(error)
        }
    }
}

/// The name of the module of a library made with `--lib`: the package's name
/// in CamelCase, where each part between `-` and `_` starts with a capital.
///
/// ```
/// use knapsac::manifest::identifiers::PackageName;
/// use knapsac::commands::init::module_name;
///
/// let name = PackageName::new("my-matrix").unwrap();
/// assert_eq!(module_name(&name).as_str(), "MyMatrix");
/// ```
pub fn module_name(name: &PackageName) -> ModuleName {
    let camel: String = name
        .as_str()
        .split(['-', '_'])
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect();
    ModuleName::new(&camel)
        .expect("a package name starts with a letter and has only letters, digits, `-` and `_`")
}

/// The contents of the new `KnapSaC.toml`.
fn configuration_text(name: &PackageName, lib: bool) -> String {
    if lib {
        format!("[package]\nname = \"{name}\"\n\n[library]\ndirs = \"src\"\n\n[dependencies]\n")
    } else {
        format!(
            "[package]\nname = \"{name}\"\n\n[[executable]]\nname = \"{name}\"\nmain = \"src/main.sac\"\n\n[dependencies]\n"
        )
    }
}

/// The name and contents of the new file in `src/`.
fn source_file(name: &PackageName, lib: bool) -> (String, String) {
    if lib {
        let module = module_name(name);
        (
            format!("{module}.sac"),
            format!("module {module};\n\nexport all;\n\nint answer()\n{{\n    return 42;\n}}\n"),
        )
    } else {
        (
            "main.sac".to_string(),
            "int main()\n{\n    return 42;\n}\n".to_string(),
        )
    }
}

/// The path without `.` and `..`, which are removed as text: `..` removes the
/// part before it, without looking at the file system.
fn without_dots(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    normal
}

/// The base name of the directory, whose path has no `.` and `..`, as the
/// package's name.
fn default_name(dir: &Path) -> Result<PackageName, InitError> {
    let base = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    PackageName::new(&base).map_err(|source| InitError::InvalidName {
        dir: dir.to_path_buf(),
        source,
    })
}

/// The metadata of a path without following a symbolic link, or `None` if
/// there is nothing, also because a parent is a file.
fn lstat(path: &Path) -> Result<Option<std::fs::Metadata>, FileAccessError> {
    match file_access::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(FileAccessError::Io { source, .. })
            if matches!(
                source.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Whether a path is a directory, following a symbolic link.
fn is_dir(path: &Path) -> Result<bool, FileAccessError> {
    match file_access::metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

/// What `init` found before it changes anything, and so what it will do.
struct Plan {
    /// The directories to create, the project's directory last.
    missing: Vec<PathBuf>,
    /// Whether the project's directory is empty or does not exist yet.
    empty: bool,
    /// Whether `src/` must be created.
    create_src: bool,
    /// Whether to run `git init`.
    git_init: bool,
    /// Whether `.git` existed before.
    git_existed: bool,
}

impl Plan {
    /// Checks the directory and Git, without changing anything.
    fn check(
        options: &InitOptions,
        name: &PackageName,
        output: &Output,
    ) -> Result<Plan, InitError> {
        let dir = &options.dir;
        let mut missing = Vec::new();
        let mut existing = dir.as_path();
        while lstat(existing)?.is_none() {
            missing.push(existing.to_path_buf());
            match existing.parent() {
                Some(parent) => existing = parent,
                None => break,
            }
        }
        missing.reverse();
        if !is_dir(existing)? {
            return Err(InitError::NotADirectory {
                path: existing.to_path_buf(),
            });
        }
        let mut plan = Plan {
            missing,
            empty: true,
            create_src: true,
            git_init: false,
            git_existed: false,
        };
        if plan.missing.is_empty() {
            let configuration = dir.join(FILE_NAME);
            if lstat(&configuration)?.is_some() {
                return Err(InitError::AlreadyAPackage {
                    path: configuration,
                });
            }
            let src = dir.join("src");
            if lstat(&src)?.is_some() {
                if !is_dir(&src)? {
                    return Err(InitError::NotADirectory { path: src });
                }
                plan.create_src = false;
                let source = src.join(source_file(name, options.lib).0);
                if lstat(&source)?.is_some() {
                    return Err(InitError::Exists { path: source });
                }
            }
            // A `.gitignore` that cannot be read is an error before anything
            // changes. It is read again after the question.
            let gitignore = dir.join(".gitignore");
            if lstat(&gitignore)?.is_some() {
                file_access::read(&gitignore)?;
            }
            plan.git_existed = lstat(&dir.join(".git"))?.is_some();
            plan.empty = file_access::read_dir(dir)?.is_empty();
        }
        if options.git {
            plan.git_init = file_access::git::repository_root(existing, output)?.is_none();
        }
        Ok(plan)
    }

    /// Makes the project, and records in `undo` what it changes. A file or
    /// directory is recorded only once `init` created it, so that one that
    /// appeared after the check is an error and is kept.
    fn carry_out(
        &self,
        name: &PackageName,
        options: &InitOptions,
        output: &Output,
        undo: &mut Undo,
    ) -> Result<(), InitError> {
        let dir = &options.dir;
        for missing in &self.missing {
            file_access::create_dir(missing)?;
            undo.created.push(Created::Dir(missing.clone()));
        }
        let src = dir.join("src");
        if self.create_src {
            file_access::create_dir(&src)?;
            undo.created.push(Created::Dir(src.clone()));
        }
        let configuration = dir.join(FILE_NAME);
        create_file(&configuration, configuration_text(name, options.lib), undo)?;
        let (file_name, contents) = source_file(name, options.lib);
        create_file(&src.join(file_name), contents, undo)?;

        let gitignore = dir.join(".gitignore");
        let old = match lstat(&gitignore)? {
            Some(_) => Some(file_access::read(&gitignore)?),
            None => None,
        };
        match &old {
            Some(old) => {
                if !old
                    .split(|&byte| byte == b'\n')
                    .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == IGNORE_TARGET)
                {
                    let mut new = old.clone();
                    if !new.is_empty() && !new.ends_with(b"\n") {
                        new.push(b'\n');
                    }
                    new.extend_from_slice(IGNORE_TARGET);
                    new.push(b'\n');
                    undo.gitignore = Some((gitignore.clone(), old.clone()));
                    file_access::write(&gitignore, new)?;
                }
            }
            None if self.git_init => {
                let mut new = IGNORE_TARGET.to_vec();
                new.push(b'\n');
                create_file(&gitignore, new, undo)?;
            }
            None => {}
        }

        if self.git_init {
            if !self.git_existed {
                undo.git_dir = Some(dir.join(".git"));
            }
            file_access::check_path(dir)?;
            let mut command = git_command();
            command
                .args(["init", "--quiet", "--end-of-options"])
                .arg(dir);
            output.running(&command);
            run_git(&mut command)?;
        }
        Ok(())
    }
}

/// Creates a new file, and records it in `undo`. A file that already exists
/// is the error [`InitError::Exists`], and is not recorded.
fn create_file(path: &Path, contents: impl AsRef<[u8]>, undo: &mut Undo) -> Result<(), InitError> {
    match file_access::create_new(path, contents) {
        Ok(()) => {
            undo.created.push(Created::File(path.to_path_buf()));
            Ok(())
        }
        Err(FileAccessError::Io { source, .. })
            if source.kind() == io::ErrorKind::AlreadyExists =>
        {
            Err(InitError::Exists {
                path: path.to_path_buf(),
            })
        }
        Err(error) => Err(error.into()),
    }
}

/// Something that `init` created.
enum Created {
    File(PathBuf),
    Dir(PathBuf),
}

/// What `init` changed so far, to undo after a failure.
#[derive(Default)]
struct Undo {
    /// What it created, in that order.
    created: Vec<Created>,
    /// An existing `.gitignore` that it changed, and its old contents.
    gitignore: Option<(PathBuf, Vec<u8>)>,
    /// The `.git` that `git init` may have created, which did not exist
    /// before.
    git_dir: Option<PathBuf>,
}

impl Undo {
    /// Undoes everything, and warns about what could not be undone.
    fn carry_out(self, output: &Output) {
        let warn = |result: Result<(), FileAccessError>| match result {
            Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            }
            Err(error) => {
                let cause = std::error::Error::source(&error).map(ToString::to_string);
                let details: Vec<&str> = cause.as_deref().into_iter().collect();
                output.warning(format!("while undoing `init`: {error}"), &details);
            }
            Ok(()) => {}
        };
        if let Some(git_dir) = &self.git_dir {
            warn(file_access::remove_dir_all(git_dir));
        }
        if let Some((path, old)) = &self.gitignore {
            warn(file_access::write(path, old));
        }
        for created in self.created.iter().rev() {
            warn(match created {
                Created::File(path) => file_access::remove_file(path),
                Created::Dir(path) => file_access::remove_dir(path),
            });
        }
    }
}
