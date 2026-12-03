//! Reading and writing `KnapSaC.lock` (see "The lock file" in
//! `doc/design/versions-and-lock-file.md`).
//!
//! [`LockFile::read`] reads the file and checks every field, as "Checks when
//! it is read" in the design describes. [`LockFile::write`] writes it sorted,
//! in the layout of the design's example, through a temporary file.
//!
//! The file is parsed with `toml_edit`, which keeps the position of every key
//! and value, and walked here, as `KnapSaC.toml` is, so that each error names
//! the line, the package and the field. It is written as plain text, because
//! its layout is fixed. `toml_edit` only writes each string, so that it is
//! quoted and escaped as TOML requires.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use semver::Version;
use toml_edit::{Document, Item, Key, TableLike, Value};

use crate::file_access::{self, FileAccessError};
use crate::manifest::configuration::{PackagePath, PathProblem, dependency_path_problem};
use crate::manifest::git_url::{GitUrl, GitUrlError};
use crate::manifest::identifiers::{Commit, IdentifierError, PackageName, RefName};
use crate::manifest::toml_reading::{self, describe, describe_value};

/// The name of the lock file, next to the project's `KnapSaC.toml`.
pub const FILE_NAME: &str = "KnapSaC.lock";

/// The name of the temporary file that [`LockFile::write`] writes next to the
/// lock file and then renames.
pub const TEMPORARY_FILE_NAME: &str = ".KnapSaC.lock.tmp";

/// The format of the file that this KnapSaC reads and writes: the `version`
/// at the top.
pub const FORMAT: i64 = 1;

/// The first line of the file.
const HEADER: &str = "# Written by KnapSaC. Do not edit.";

/// The suggestion for a lock file that cannot be read.
const REMOVE: &str = "Remove `KnapSaC.lock` to choose every version again.";

/// The contents of a `KnapSaC.lock`: every package in the build, including
/// the project itself, by name.
///
/// A value that is written must follow the checks of the design, as one that
/// is read does. For example, a package from the index has a version, and
/// its tag gives that version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LockFile {
    /// The packages, by name.
    pub packages: BTreeMap<PackageName, LockedPackage>,
}

/// One `[[package]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedPackage {
    /// Which kind of package it is, with the fields of that kind.
    pub kind: PackageKind,
    /// `dependencies`: the names of the packages that it depends on.
    pub dependencies: BTreeSet<PackageName>,
}

/// The kind of a locked package, with its fields besides `name` and
/// `dependencies`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageKind {
    /// The project itself, which has no other fields.
    Project,
    /// A package from the index or from Git.
    Repository(Repository),
    /// `relative-path`: a path dependency, relative to the project's
    /// directory.
    RelativePath(String),
    /// `absolute-path`: a path dependency at an absolute path.
    AbsolutePath(String),
}

/// The fields of a package from the index or from Git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    /// `source`: how the package was declared.
    pub source: Source,
    /// `git`: the URL of the repository.
    pub git: GitUrl,
    /// `dir`: the package's directory in the repository at the locked commit.
    pub dir: PackagePath,
    /// `version` and `tag`, or `branch`, or neither.
    pub reference: Reference,
    /// `commit`: the full commit, in lowercase.
    pub commit: Commit,
}

/// The value of `source`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `"index"`: a package from the package index.
    Index,
    /// `"git"`: a dependency with `git`.
    Git,
}

impl Source {
    /// The value in the file.
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Index => "index",
            Source::Git => "git",
        }
    }
}

/// What the commit of a package from the index or Git was chosen by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reference {
    /// `version` and `tag`: a version, and the tag that gave it.
    Version {
        /// The chosen version, without build metadata.
        version: Version,
        /// The tag, `<name>-v<version>` or, for a package in the root of its
        /// repository, `v<version>`.
        tag: RefName,
    },
    /// `branch`: a dependency with `branch`.
    Branch(RefName),
    /// Neither: a dependency with `rev`, which has only the commit.
    Rev,
}

/// An error of reading or writing `KnapSaC.lock`.
#[derive(Debug, thiserror::Error)]
pub enum LockFileError {
    /// The file cannot be read or written.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
    /// The file is not valid TOML.
    #[error("`{}`, line {line}: this is not valid TOML: {message}", path.display())]
    Syntax {
        /// The file.
        path: PathBuf,
        /// The line of the error, from 1.
        line: usize,
        /// What the TOML parser says.
        message: String,
    },
    /// The file has another format, so another version of KnapSaC wrote it.
    #[error(
        "`{}` has format {found}, so another version of KnapSaC wrote it; this version reads format {FORMAT}",
        path.display()
    )]
    Format {
        /// The file.
        path: PathBuf,
        /// The `version` at its top.
        found: i64,
    },
    /// A field breaks a rule.
    #[error("`{}`, line {line}: invalid `{field}`{}", path.display(), of_package(package.as_deref()))]
    Invalid {
        /// The file.
        path: PathBuf,
        /// The line of the field, or of its `[[package]]` if it is missing,
        /// from 1.
        line: usize,
        /// The `name` of the package, as it is written, if it has one. The
        /// fields at the top belong to no package.
        package: Option<String>,
        /// The field, such as `commit`.
        field: String,
        /// The rule that it breaks, in a box, so that the error stays small.
        #[source]
        problem: Box<Problem>,
    },
}

/// The words after the field in [`LockFileError::Invalid`].
fn of_package(package: Option<&str>) -> String {
    match package {
        Some(name) => format!(" of package `{name}`"),
        None => String::new(),
    }
}

impl LockFileError {
    /// The lines that the program prints below the `error:` line: for a file
    /// that cannot be read, the suggestion to remove it.
    pub fn details(&self) -> Vec<&str> {
        match self {
            LockFileError::FileAccess(error) => error.details(),
            LockFileError::Syntax { .. } | LockFileError::Invalid { .. } => vec![REMOVE],
            LockFileError::Format { .. } => Vec::new(),
        }
    }
}

/// The rule that a field of `KnapSaC.lock` breaks.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// A field that `KnapSaC.lock` does not have.
    #[error("it is not a field of `KnapSaC.lock`")]
    Unknown,
    /// A required field is missing.
    #[error("it is required, but missing")]
    Missing,
    /// A value has the wrong type.
    #[error("it must be {expected}, not {found}")]
    WrongType {
        /// What it must be, such as `a string`.
        expected: &'static str,
        /// What it is, such as `an integer`.
        found: &'static str,
    },
    /// A field that the kind of package does not have, such as `commit` for
    /// a path dependency.
    #[error("it is not a field of {kind}")]
    NotForKind {
        /// The kind of package, such as `a path dependency`.
        kind: &'static str,
    },
    /// Two fields that exclude each other, such as `relative-path` and
    /// `absolute-path`, or `version` and `branch`.
    #[error("`{0}` and `{1}` cannot be given together")]
    Conflict(&'static str, &'static str),
    /// `source` is not `index` or `git`.
    #[error("`{0}` is not a source: a source is `index` or `git`")]
    Source(String),
    /// A package from the index without a version.
    #[error(
        "a package from the index has a `version` and a `tag`, because the index only gives versions"
    )]
    IndexWithoutVersion,
    /// A name, commit, branch or tag breaks its rules.
    #[error(transparent)]
    Identifier(#[from] IdentifierError),
    /// A commit with capital letters.
    #[error("`{0}` is not in lowercase, as a commit in `KnapSaC.lock` is")]
    Uppercase(String),
    /// A URL that KnapSaC refuses.
    #[error(transparent)]
    GitUrl(#[from] GitUrlError),
    /// A `dir` that breaks the rules for it.
    #[error(
        "`{dir}` is not a directory in the repository: {reason}; `dir` is `.` or a relative path with `/`"
    )]
    Dir {
        /// The directory as it is written.
        dir: String,
        /// Which rule it breaks.
        reason: &'static str,
    },
    /// A `version` that is not a version of Semantic Versioning 2.0.
    #[error("`{text}` is not a valid version: {message}")]
    Version {
        /// The version as it is written.
        text: String,
        /// What the `semver` crate says.
        message: String,
    },
    /// A `version` with build metadata, which no tag gives.
    #[error("`{0}` has build metadata, which a version that a tag gives never has")]
    BuildMetadata(String),
    /// A `tag` that does not give the package's `version`.
    #[error(
        "the tag `{tag}` does not give version {version} of `{name}`: that is `{name}-v{version}`, or `v{version}` for a package in the root of its repository"
    )]
    Tag {
        /// The tag.
        tag: RefName,
        /// The package.
        name: PackageName,
        /// The version.
        version: Version,
    },
    /// A `relative-path` or `absolute-path` that breaks the rules for paths.
    #[error("`{path}` is not allowed here: {problem}")]
    Path {
        /// The path as it is written.
        path: String,
        /// The rule that it breaks.
        problem: PathProblem,
    },
    /// Two `[[package]]` with one name.
    #[error("there are two packages called `{0}`; a package's name is unique in a build")]
    DuplicatePackage(PackageName),
    /// A name that is twice in `dependencies`.
    #[error("`{0}` is in the list twice")]
    DuplicateDependency(PackageName),
    /// A second entry without `source`, `relative-path` and `absolute-path`.
    #[error(
        "`{0}` is already the project; the file has one project, and every other entry has `source`, `relative-path` or `absolute-path`"
    )]
    SecondProject(PackageName),
    /// No entry is the project.
    #[error(
        "the file has no project: one entry, without `source`, `relative-path` and `absolute-path`, is the project"
    )]
    NoProject,
    /// A name in `dependencies` without a `[[package]]`.
    #[error("there is no `[[package]]` called `{0}` in the file")]
    UnknownDependency(PackageName),
}

/// The fields of a `[[package]]`, in the order in which they are written.
const PACKAGE_FIELDS: &[&str] = &[
    "name",
    "source",
    "git",
    "dir",
    "version",
    "tag",
    "branch",
    "commit",
    "relative-path",
    "absolute-path",
    "dependencies",
];

/// The kinds of packages, in the errors for a field that they do not have.
const PROJECT: &str = "the project; an entry without `source`, `relative-path` and `absolute-path` is the project, which has only `name` and `dependencies`";
const PATH_DEPENDENCY: &str = "a path dependency";
const FROM_INDEX: &str = "a package from the index";
const FROM_GIT: &str = "a package from Git";

impl LockFile {
    /// Reads and checks a `KnapSaC.lock`, or gives `None` if there is none.
    ///
    /// ```
    /// use knapsac::manifest::lock_file::LockFile;
    /// use knapsac::testing::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let path = dir.join("KnapSaC.lock");
    /// assert_eq!(LockFile::read(&path).unwrap(), None);
    ///
    /// dir.file(
    ///     "KnapSaC.lock",
    ///     "version = 1\n\n[[package]]\nname = \"bench\"\ndependencies = []\n",
    /// );
    /// let lock_file = LockFile::read(&path).unwrap().unwrap();
    /// assert_eq!(lock_file.packages.len(), 1);
    /// ```
    pub fn read(path: &Path) -> Result<Option<Self>, LockFileError> {
        match file_access::symlink_metadata(path) {
            Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
            Ok(_) => {}
        }
        let text = file_access::read_to_string(path)?;
        Self::parse(&text, path).map(Some)
    }

    /// Checks the text of a `KnapSaC.lock`. `path` is only used in errors.
    pub fn parse(text: &str, path: &Path) -> Result<Self, LockFileError> {
        let reader = Reader { text, path };
        let document = Document::parse(text).map_err(|error| LockFileError::Syntax {
            path: path.to_path_buf(),
            line: reader.line(error.span(), 1),
            message: error.message().to_string(),
        })?;
        reader.lock_file(document.as_table())
    }

    /// The text of the file: packages sorted by name, the names in
    /// `dependencies` sorted too, and the fields in a fixed order.
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use knapsac::manifest::lock_file::LockFile;
    ///
    /// let text = "# Written by KnapSaC. Do not edit.\nversion = 1\n\n[[package]]\nname = \"bench\"\ndependencies = []\n";
    /// let lock_file = LockFile::parse(text, Path::new("KnapSaC.lock")).unwrap();
    /// assert_eq!(lock_file.to_text(), text);
    /// ```
    pub fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\nversion = {FORMAT}\n");
        for (name, package) in &self.packages {
            text.push_str("\n[[package]]\n");
            push_field(&mut text, "name", name.as_str());
            match &package.kind {
                PackageKind::Project => {}
                PackageKind::Repository(repository) => {
                    push_field(&mut text, "source", repository.source.as_str());
                    push_field(&mut text, "git", repository.git.as_str());
                    push_field(&mut text, "dir", repository.dir.as_str());
                    match &repository.reference {
                        Reference::Version { version, tag } => {
                            push_field(&mut text, "version", &version.to_string());
                            push_field(&mut text, "tag", tag.as_str());
                        }
                        Reference::Branch(branch) => {
                            push_field(&mut text, "branch", branch.as_str())
                        }
                        Reference::Rev => {}
                    }
                    push_field(&mut text, "commit", repository.commit.as_str());
                }
                PackageKind::RelativePath(path) => push_field(&mut text, "relative-path", path),
                PackageKind::AbsolutePath(path) => push_field(&mut text, "absolute-path", path),
            }
            let dependencies: Vec<String> = package
                .dependencies
                .iter()
                .map(|name| toml_string(name.as_str()))
                .collect();
            text.push_str(&format!("dependencies = [{}]\n", dependencies.join(", ")));
        }
        text
    }

    /// Writes the file at `path` without ever leaving a partly written file:
    /// the text goes to [`TEMPORARY_FILE_NAME`] in the same directory, which
    /// is synced to the disk and then renamed. A leftover of an interrupted
    /// write is removed first, so that a symbolic link there is never
    /// followed.
    ///
    /// ```
    /// use knapsac::manifest::lock_file::{LockFile, LockedPackage, PackageKind};
    /// use knapsac::manifest::identifiers::PackageName;
    /// use knapsac::testing::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let path = dir.join("KnapSaC.lock");
    /// let mut lock_file = LockFile::default();
    /// lock_file.packages.insert(
    ///     PackageName::new("bench").unwrap(),
    ///     LockedPackage { kind: PackageKind::Project, dependencies: Default::default() },
    /// );
    /// lock_file.write(&path).unwrap();
    /// assert_eq!(LockFile::read(&path).unwrap(), Some(lock_file));
    /// ```
    pub fn write(&self, path: &Path) -> Result<(), LockFileError> {
        let temporary = self.write_temporary(path)?;
        file_access::rename(&temporary, path)?;
        Ok(())
    }

    /// The first part of [`LockFile::write`]: removes a leftover temporary
    /// file, writes a new one, and gives its path. Tests stop here to see
    /// what an interrupted write leaves.
    pub(crate) fn write_temporary(&self, path: &Path) -> Result<PathBuf, LockFileError> {
        let temporary = path.with_file_name(TEMPORARY_FILE_NAME);
        match file_access::symlink_metadata(&temporary) {
            Ok(_) => file_access::remove_file(&temporary)?,
            Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            }
            Err(error) => return Err(error.into()),
        }
        file_access::write_synced(&temporary, self.to_text())?;
        Ok(temporary)
    }
}

/// Adds the line `<key> = <value>` with the value as a TOML string.
fn push_field(text: &mut String, key: &str, value: &str) {
    text.push_str(key);
    text.push_str(" = ");
    text.push_str(&toml_string(value));
    text.push('\n');
}

/// A string as TOML writes it, quoted and escaped.
fn toml_string(value: &str) -> String {
    Value::from(value).to_string()
}

/// Which rule of `dir` a directory breaks, if any.
fn dir_problem(dir: &str) -> Option<&'static str> {
    if dir == "." {
        return None;
    }
    if dir.is_empty() {
        return Some("it is empty");
    }
    if dir.starts_with('/') {
        return Some("it starts with `/`");
    }
    if dir.ends_with('/') {
        return Some("it ends with `/`");
    }
    for part in dir.split('/') {
        match part {
            "" => return Some("it has an empty part"),
            "." => return Some("it has a part `.`"),
            ".." => return Some("it has a part `..`"),
            _ => {}
        }
    }
    None
}

/// A field of a `[[package]]`, with where it is.
struct Field<'a> {
    key: &'static str,
    line: usize,
    item: &'a Item,
}

/// The fields of one `[[package]]`, which are taken out one by one.
struct Entry<'a> {
    /// The line of its `[[package]]`.
    line: usize,
    /// Its `name` as it is written, if it is a string.
    package: Option<&'a str>,
    fields: Vec<Field<'a>>,
}

impl<'a> Entry<'a> {
    fn take(&mut self, key: &str) -> Option<Field<'a>> {
        let index = self.fields.iter().position(|field| field.key == key)?;
        Some(self.fields.remove(index))
    }
}

/// A `[[package]]` that has been read.
struct ReadPackage {
    name: PackageName,
    /// The line of `name`.
    name_line: usize,
    package: LockedPackage,
    /// The names in `dependencies`, each with its line.
    dependency_lines: Vec<(PackageName, usize)>,
}

/// Walks a parsed file, and gives errors with the file's name and lines.
struct Reader<'a> {
    text: &'a str,
    path: &'a Path,
}

impl Reader<'_> {
    /// The line, from 1, where `span` starts, or `fallback` without a span.
    fn line(&self, span: Option<Range<usize>>, fallback: usize) -> usize {
        toml_reading::line(self.text, span, fallback)
    }

    fn invalid(
        &self,
        line: usize,
        package: Option<&str>,
        field: &str,
        problem: impl Into<Problem>,
    ) -> LockFileError {
        LockFileError::Invalid {
            path: self.path.to_path_buf(),
            line,
            package: package.map(str::to_string),
            field: field.to_string(),
            problem: Box::new(problem.into()),
        }
    }

    fn field_error(
        &self,
        entry: &Entry<'_>,
        field: &Field<'_>,
        problem: impl Into<Problem>,
    ) -> LockFileError {
        self.invalid(field.line, entry.package, field.key, problem)
    }

    fn wrong_type(
        &self,
        entry: &Entry<'_>,
        field: &Field<'_>,
        expected: &'static str,
    ) -> LockFileError {
        let found = describe(field.item);
        self.field_error(entry, field, Problem::WrongType { expected, found })
    }

    fn required<'t>(&self, entry: &mut Entry<'t>, key: &str) -> Result<Field<'t>, LockFileError> {
        entry
            .take(key)
            .ok_or_else(|| self.invalid(entry.line, entry.package, key, Problem::Missing))
    }

    fn string<'t>(&self, entry: &Entry<'_>, field: &Field<'t>) -> Result<&'t str, LockFileError> {
        field
            .item
            .as_str()
            .ok_or_else(|| self.wrong_type(entry, field, "a string"))
    }

    fn lock_file(&self, root: &dyn TableLike) -> Result<LockFile, LockFileError> {
        let root_line = |key: &str| self.line(root.key(key).and_then(Key::span), 1);
        match root.get("version") {
            None => return Err(self.invalid(1, None, "version", Problem::Missing)),
            Some(item) => match item.as_integer() {
                Some(FORMAT) => {}
                Some(found) => {
                    return Err(LockFileError::Format {
                        path: self.path.to_path_buf(),
                        found,
                    });
                }
                None => {
                    let found = describe(item);
                    let problem = Problem::WrongType {
                        expected: "an integer",
                        found,
                    };
                    return Err(self.invalid(root_line("version"), None, "version", problem));
                }
            },
        }
        if let Some((key, _)) = root
            .iter()
            .find(|(key, _)| *key != "version" && *key != "package")
        {
            return Err(self.invalid(root_line(key), None, key, Problem::Unknown));
        }
        let mut lock_file = LockFile::default();
        let Some(item) = root.get("package") else {
            return Err(self.invalid(1, None, "package", Problem::NoProject));
        };
        let tables: Vec<(&dyn TableLike, usize)> = match item {
            Item::ArrayOfTables(tables) => tables
                .iter()
                .map(|table| (table as &dyn TableLike, self.line(table.span(), 1)))
                .collect(),
            Item::Value(Value::Array(array)) => array
                .iter()
                .map(|value| match value.as_inline_table() {
                    Some(table) => Ok((table as &dyn TableLike, self.line(value.span(), 1))),
                    None => Err(self.invalid(
                        self.line(value.span(), 1),
                        None,
                        "package",
                        Problem::WrongType {
                            expected: "a table",
                            found: describe_value(value),
                        },
                    )),
                })
                .collect::<Result<_, _>>()?,
            _ => {
                let problem = Problem::WrongType {
                    expected: "a list of tables, `[[package]]`",
                    found: describe(item),
                };
                return Err(self.invalid(root_line("package"), None, "package", problem));
            }
        };
        let mut project: Option<PackageName> = None;
        // The names in each `dependencies`, with their lines, in the order of
        // the file, which are checked once every name is known.
        let mut dependencies = Vec::new();
        for (table, line) in tables {
            let read = self.package(table, line)?;
            let name = read.name;
            if lock_file.packages.contains_key(&name) {
                return Err(self.invalid(
                    read.name_line,
                    Some(name.as_str()),
                    "name",
                    Problem::DuplicatePackage(name.clone()),
                ));
            }
            if read.package.kind == PackageKind::Project {
                if let Some(first) = &project {
                    return Err(self.invalid(
                        line,
                        Some(name.as_str()),
                        "source",
                        Problem::SecondProject(first.clone()),
                    ));
                }
                project = Some(name.clone());
            }
            dependencies.push((name.clone(), read.dependency_lines));
            lock_file.packages.insert(name, read.package);
        }
        for (name, names) in dependencies {
            for (dependency, line) in names {
                if !lock_file.packages.contains_key(&dependency) {
                    return Err(self.invalid(
                        line,
                        Some(name.as_str()),
                        "dependencies",
                        Problem::UnknownDependency(dependency),
                    ));
                }
            }
        }
        if project.is_none() {
            return Err(self.invalid(root_line("package"), None, "package", Problem::NoProject));
        }
        Ok(lock_file)
    }

    /// One `[[package]]`.
    fn package(&self, table: &dyn TableLike, line: usize) -> Result<ReadPackage, LockFileError> {
        let mut entry = Entry {
            line,
            package: table.get("name").and_then(Item::as_str),
            fields: Vec::new(),
        };
        for (key, item) in table.iter() {
            let field_line = self.line(table.key(key).and_then(Key::span), line);
            let Some(known) = PACKAGE_FIELDS.iter().find(|known| **known == key) else {
                return Err(self.invalid(field_line, entry.package, key, Problem::Unknown));
            };
            entry.fields.push(Field {
                key: known,
                line: field_line,
                item,
            });
        }
        let name_field = self.required(&mut entry, "name")?;
        let name = PackageName::new(self.string(&entry, &name_field)?)
            .map_err(|error| self.field_error(&entry, &name_field, error))?;
        let dependency_lines = self.dependencies(&mut entry)?;
        let dependencies = dependency_lines
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        let source = entry.take("source");
        let relative = entry.take("relative-path");
        let absolute = entry.take("absolute-path");
        let (kind, kind_name) = match (source, relative, absolute) {
            (Some(source), relative, absolute) => {
                let repository = self.repository(&mut entry, &name, &source)?;
                let kind_name = match repository.source {
                    Source::Index => FROM_INDEX,
                    Source::Git => FROM_GIT,
                };
                if let Some(field) = relative.as_ref().or(absolute.as_ref()) {
                    return Err(self.field_error(
                        &entry,
                        field,
                        Problem::NotForKind { kind: kind_name },
                    ));
                }
                (PackageKind::Repository(repository), kind_name)
            }
            (None, Some(_), Some(absolute)) => {
                let problem = Problem::Conflict("relative-path", "absolute-path");
                return Err(self.field_error(&entry, &absolute, problem));
            }
            (None, Some(relative), None) => {
                let path = self.path(&entry, &relative, false)?;
                (PackageKind::RelativePath(path), PATH_DEPENDENCY)
            }
            (None, None, Some(absolute)) => {
                let path = self.path(&entry, &absolute, true)?;
                (PackageKind::AbsolutePath(path), PATH_DEPENDENCY)
            }
            (None, None, None) => (PackageKind::Project, PROJECT),
        };
        if let Some(field) = entry.fields.first() {
            return Err(self.field_error(&entry, field, Problem::NotForKind { kind: kind_name }));
        }
        Ok(ReadPackage {
            name,
            name_line: name_field.line,
            package: LockedPackage { kind, dependencies },
            dependency_lines,
        })
    }

    /// The names in `dependencies`, each with its line.
    fn dependencies(
        &self,
        entry: &mut Entry<'_>,
    ) -> Result<Vec<(PackageName, usize)>, LockFileError> {
        let field = self.required(entry, "dependencies")?;
        let Some(array) = field.item.as_array() else {
            return Err(self.wrong_type(entry, &field, "a list of strings"));
        };
        let mut dependencies: Vec<(PackageName, usize)> = Vec::new();
        for value in array.iter() {
            let line = self.line(value.span(), field.line);
            let error =
                |problem: Problem| self.invalid(line, entry.package, "dependencies", problem);
            let Some(text) = value.as_str() else {
                return Err(error(Problem::WrongType {
                    expected: "a string",
                    found: describe_value(value),
                }));
            };
            let name = PackageName::new(text).map_err(|problem| error(problem.into()))?;
            if dependencies.iter().any(|(other, _)| *other == name) {
                return Err(error(Problem::DuplicateDependency(name)));
            }
            dependencies.push((name, line));
        }
        Ok(dependencies)
    }

    /// The fields of a package from the index or Git, whose `source` field is
    /// `source`.
    fn repository(
        &self,
        entry: &mut Entry<'_>,
        name: &PackageName,
        source_field: &Field<'_>,
    ) -> Result<Repository, LockFileError> {
        let source = match self.string(entry, source_field)? {
            "index" => Source::Index,
            "git" => Source::Git,
            other => {
                return Err(self.field_error(
                    entry,
                    source_field,
                    Problem::Source(other.to_string()),
                ));
            }
        };
        let git_field = self.required(entry, "git")?;
        let git = GitUrl::new(self.string(entry, &git_field)?)
            .map_err(|error| self.field_error(entry, &git_field, error))?;
        let dir_field = self.required(entry, "dir")?;
        let dir_text = self.string(entry, &dir_field)?;
        if let Some(reason) = dir_problem(dir_text) {
            let problem = Problem::Dir {
                dir: dir_text.to_string(),
                reason,
            };
            return Err(self.field_error(entry, &dir_field, problem));
        }
        let dir =
            PackagePath::new(dir_text).expect("a `dir` that passes the checks is a package path");
        let reference = self.reference(entry, name, &dir, source)?;
        let commit_field = self.required(entry, "commit")?;
        let commit_text = self.string(entry, &commit_field)?;
        let commit = Commit::new(commit_text)
            .map_err(|error| self.field_error(entry, &commit_field, error))?;
        if commit.as_str() != commit_text {
            let problem = Problem::Uppercase(commit_text.to_string());
            return Err(self.field_error(entry, &commit_field, problem));
        }
        Ok(Repository {
            source,
            git,
            dir,
            reference,
            commit,
        })
    }

    /// `version` and `tag`, or `branch`, or neither.
    fn reference(
        &self,
        entry: &mut Entry<'_>,
        name: &PackageName,
        dir: &PackagePath,
        source: Source,
    ) -> Result<Reference, LockFileError> {
        let version = entry.take("version");
        let tag = entry.take("tag");
        let branch = entry.take("branch");
        if let Some(branch) = &branch {
            if source == Source::Index {
                return Err(self.field_error(
                    entry,
                    branch,
                    Problem::NotForKind { kind: FROM_INDEX },
                ));
            }
            if let Some(other) = version.as_ref().or(tag.as_ref()) {
                return Err(self.field_error(
                    entry,
                    branch,
                    Problem::Conflict(other.key, "branch"),
                ));
            }
            let text = self.string(entry, branch)?;
            let branch_name =
                RefName::new(text).map_err(|error| self.field_error(entry, branch, error))?;
            return Ok(Reference::Branch(branch_name));
        }
        let (version_field, tag_field) = match (version, tag) {
            (Some(version), Some(tag)) => (version, tag),
            (Some(_), None) => {
                return Err(self.invalid(entry.line, entry.package, "tag", Problem::Missing));
            }
            (None, Some(_)) => {
                return Err(self.invalid(entry.line, entry.package, "version", Problem::Missing));
            }
            (None, None) if source == Source::Index => {
                return Err(self.invalid(
                    entry.line,
                    entry.package,
                    "version",
                    Problem::IndexWithoutVersion,
                ));
            }
            (None, None) => return Ok(Reference::Rev),
        };
        let text = self.string(entry, &version_field)?;
        let version = Version::parse(text).map_err(|error| {
            let problem = Problem::Version {
                text: text.to_string(),
                message: error.to_string(),
            };
            self.field_error(entry, &version_field, problem)
        })?;
        if !version.build.is_empty() {
            return Err(self.field_error(
                entry,
                &version_field,
                Problem::BuildMetadata(text.to_string()),
            ));
        }
        let tag_text = self.string(entry, &tag_field)?;
        let tag =
            RefName::new(tag_text).map_err(|error| self.field_error(entry, &tag_field, error))?;
        let gives_version = tag_text == format!("{name}-v{version}")
            || (dir.is_package_dir() && tag_text == format!("v{version}"));
        if !gives_version {
            let problem = Problem::Tag {
                tag,
                name: name.clone(),
                version,
            };
            return Err(self.field_error(entry, &tag_field, problem));
        }
        Ok(Reference::Version { version, tag })
    }

    /// `relative-path` or `absolute-path`, with the rules for paths in
    /// `[dependencies]`.
    fn path(
        &self,
        entry: &Entry<'_>,
        field: &Field<'_>,
        absolute: bool,
    ) -> Result<String, LockFileError> {
        let text = self.string(entry, field)?;
        match dependency_path_problem(text, absolute) {
            Some(problem) => Err(self.field_error(
                entry,
                field,
                Problem::Path {
                    path: text.to_string(),
                    problem,
                },
            )),
            None => Ok(text.to_string()),
        }
    }
}
