//! Reading `KnapSaC.toml` (see `doc/design/configuration-file.md`).
//!
//! [`Configuration::read`] reads the file and checks every rule that the
//! file alone decides. The rules that depend on the files on disk, such as
//! the library's modules, are checked by [`crate::project::library::find_modules`].
//!
//! The file is parsed with `toml_edit`, which keeps the position of every key
//! and value, and walked here, so that each error names the line and the
//! field.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use semver::VersionReq;
use toml_edit::{Document, Item, Key, Table, TableLike, Value};

use crate::file_access::{self, FileAccessError};
use crate::manifest::git_url::{GitUrl, GitUrlError};
use crate::manifest::identifiers::{
    Commit, ExecutableName, IdentifierError, PackageName, ProfileName, RefName,
};
use crate::manifest::toml_reading::{self, describe, describe_value};

/// The name of the configuration file.
pub const FILE_NAME: &str = "KnapSaC.toml";

/// The contents of a `KnapSaC.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Configuration {
    /// The package that the file describes, from `[package]` and the tables
    /// that belong to it. A file in the root of a repository may have only
    /// `[packages]`, and then describes no package.
    pub package: Option<Package>,
    /// `[packages]`: the directories of the other packages in a repository,
    /// relative to its root. Only used in the root of a repository that
    /// KnapSaC downloads, and ignored elsewhere.
    pub packages: BTreeMap<PackageName, PackagePath>,
}

/// A package: `[package]`, `[library]`, `[[executable]]`, `[profile.<name>]`
/// and `[dependencies]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// The package's name.
    pub name: PackageName,
    /// `build`: the package's build script, a file in the package, which is
    /// checked on disk by [`crate::project::library::find_modules`].
    pub build: Option<PackagePath>,
    /// `build-in`: the directory in the package where the build script runs,
    /// only with `build`. Without it, the script runs in an empty directory.
    pub build_in: Option<PackagePath>,
    /// The library, if the package has one.
    pub library: Option<Library>,
    /// The executables, in the order of the file.
    pub executables: Vec<Executable>,
    /// The profiles.
    pub profiles: BTreeMap<ProfileName, Profile>,
    /// The dependencies.
    pub dependencies: BTreeMap<PackageName, Dependency>,
}

/// `[library]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    /// The entries of `dirs`: `.sac` files and directories, which do not
    /// overlap. A single string is a list of one entry.
    pub dirs: Vec<PackagePath>,
}

/// An `[[executable]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Executable {
    /// The executable's name, unique in the package.
    pub name: ExecutableName,
    /// The SaC file with the program.
    pub main: PackagePath,
    /// The profile that it is built with, unless `--profile` is given. It is a
    /// profile of the same file.
    pub profile: Option<ProfileName>,
}

/// A `[profile.<name>]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The options for `sac2c`, one word per string. They are checked only
    /// when the profile is used.
    pub sac2c: Vec<String>,
}

/// A dependency in `[dependencies]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dependency {
    /// A package from the package index.
    Index {
        /// The version requirement, which version resolution checks.
        version: VersionReq,
    },
    /// A package from a Git repository.
    Git {
        /// The repository's URL.
        url: GitUrl,
        /// Which versions or which commit.
        reference: GitReference,
    },
    /// A package on this machine, relative to the directory of the
    /// `KnapSaC.toml` that declares it. The path may contain `..`.
    RelativePath(PathBuf),
    /// A package on this machine, at an absolute path.
    AbsolutePath(PathBuf),
}

/// What a Git dependency uses of its repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitReference {
    /// The versions that fit this requirement, which version resolution
    /// checks.
    Version(VersionReq),
    /// The newest commit of a branch.
    Branch(RefName),
    /// One commit.
    Rev(Commit),
}

/// A relative path inside a package, with `/`, such as an entry of `dirs`, a
/// `main` or a directory in `[packages]`.
///
/// It has no `..`. Parts that are `.` or empty are left out, so `./src/` is
/// `src`, and `.` is the package's directory itself.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackagePath(String);

impl PackagePath {
    /// Checks a path from the file.
    pub fn new(path: &str) -> Result<Self, PathProblem> {
        if path.is_empty() {
            return Err(PathProblem::Empty);
        }
        if path.starts_with('/') {
            return Err(PathProblem::Absolute);
        }
        let parts: Vec<&str> = path
            .split('/')
            .filter(|part| !part.is_empty() && *part != ".")
            .collect();
        if parts.contains(&"..") {
            return Err(PathProblem::Parent);
        }
        Ok(Self::from_parts(&parts))
    }

    fn from_parts(parts: &[&str]) -> Self {
        if parts.is_empty() {
            PackagePath(".".to_string())
        } else {
            PackagePath(parts.join("/"))
        }
    }

    /// The path with `/`, or `.` for the package's directory.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The parts of the path. The package's directory has none.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/').filter(|part| *part != ".")
    }

    /// Whether this is the package's directory itself.
    pub fn is_package_dir(&self) -> bool {
        self.0 == "."
    }

    /// The path below this one, with one more part.
    pub fn join(&self, part: &str) -> Self {
        let mut parts: Vec<&str> = self.parts().collect();
        parts.push(part);
        Self::from_parts(&parts)
    }

    /// Whether `self` is `other` or inside it.
    pub fn is_in(&self, other: &PackagePath) -> bool {
        let mut parts = self.parts();
        other.parts().all(|part| parts.next() == Some(part))
    }

    /// The path on disk, in the package's directory `package_dir`.
    pub fn in_dir(&self, package_dir: &Path) -> PathBuf {
        let mut path = package_dir.to_path_buf();
        path.extend(self.parts());
        path
    }
}

impl std::fmt::Display for PackagePath {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Why a path in the file breaks the rules for paths.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathProblem {
    /// The path is empty.
    #[error("the path is empty")]
    Empty,
    /// A path that must be relative starts with `/`.
    #[error("the path is absolute, but must be relative to the package's directory")]
    Absolute,
    /// A path that must stay in the package contains `..`.
    #[error("the path contains `..`, but must stay inside the package")]
    Parent,
    /// `absolute-path` is not absolute.
    #[error("the path is not absolute")]
    NotAbsolute,
    /// A directory in `[packages]` is the root of the repository.
    #[error("the directory is the root of the repository, where `[package]` describes the package")]
    Root,
}

/// Which rule for paths in `[dependencies]` the path of `relative-path`, or of
/// `absolute-path` if `absolute`, breaks, if any. A path in `KnapSaC.lock`
/// follows the same rules.
pub(crate) fn dependency_path_problem(path: &str, absolute: bool) -> Option<PathProblem> {
    if path.is_empty() {
        Some(PathProblem::Empty)
    } else if !absolute && path.starts_with('/') {
        Some(PathProblem::Absolute)
    } else if absolute && !path.starts_with('/') {
        Some(PathProblem::NotAbsolute)
    } else {
        None
    }
}

/// An error of reading `KnapSaC.toml`.
#[derive(Debug, thiserror::Error)]
pub enum ConfigurationError {
    /// The file cannot be read.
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
    /// A table or field breaks a rule.
    #[error("`{}`, line {line}: invalid `{field}`", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// The line of the field, or of its table if it is missing, from 1.
        line: usize,
        /// The field, with the tables that contain it, such as
        /// `dependencies.fft.git`.
        field: String,
        /// The rule that it breaks.
        #[source]
        problem: Problem,
    },
}

/// The rule that a table or field of `KnapSaC.toml` breaks.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// A table or field that `KnapSaC.toml` does not have.
    #[error("it is not a table or field of `KnapSaC.toml`")]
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
    /// A name or commit breaks its rules.
    #[error(transparent)]
    Identifier(#[from] IdentifierError),
    /// A URL that KnapSaC refuses.
    #[error(transparent)]
    GitUrl(#[from] GitUrlError),
    /// A path breaks the rules for paths.
    #[error("`{path}` is not allowed here: {problem}")]
    Path {
        /// The path as it was given.
        path: String,
        /// The rule that it breaks.
        problem: PathProblem,
    },
    /// `[packages]` lists the name of the file's own `[package]`.
    #[error(
        "`{0}` is the name of this file's own `[package]`, which is always found first, so this entry would never be used"
    )]
    OwnPackage(PackageName),
    /// Tables other than `[packages]` without `[package]`.
    #[error("it needs `[package]`; a file without `[package]` may only have `[packages]`")]
    WithoutPackage,
    /// `build-in` without `build`.
    #[error("it is only allowed with `build`, which names the build script")]
    BuildInWithoutBuild,
    /// `[package]` without a library and without executables.
    #[error("the package has no `[library]` and no `[[executable]]`")]
    Empty,
    /// `dirs` is an empty list.
    #[error("the list is empty; a package without a library leaves out `[library]`")]
    EmptyDirs,
    /// Two entries of `dirs` overlap.
    #[error("`{inner}` is in, or equal to, `{outer}`; the entries must not overlap")]
    Overlap {
        /// The entry that is inside the other one, as it was given.
        inner: String,
        /// The other entry, as it was given.
        outer: String,
    },
    /// Two executables with the same name.
    #[error("there are two executables called `{0}`")]
    DuplicateExecutable(ExecutableName),
    /// An executable's `profile` that is not in the file.
    #[error("there is no `[profile.{0}]` in this file")]
    UnknownProfile(ProfileName),
    /// A dependency with more than one of `git`, `relative-path` and
    /// `absolute-path`, or a Git dependency with more than one of `version`,
    /// `branch` and `rev`.
    #[error("`{0}` and `{1}` cannot be given together")]
    Conflict(&'static str, &'static str),
    /// A field that the kind of dependency does not have, such as `branch`
    /// without `git`, or `version` with a path.
    #[error("`{field}` is not allowed for a dependency {kind}")]
    NotForKind {
        /// The field.
        field: &'static str,
        /// The kind of dependency, such as `from the package index`.
        kind: &'static str,
    },
    /// A Git dependency without `version`, `branch` or `rev`.
    #[error("a dependency from Git needs one of `version`, `branch` and `rev`")]
    NoGitReference,
    /// A `version` that is not a valid version requirement.
    #[error("`{requirement}` is not a valid version requirement: {reason}")]
    Requirement {
        /// The requirement as it is written.
        requirement: String,
        /// What is wrong with it.
        reason: String,
    },
}

/// The fields of each table. The tables `[packages]`, `[profile]` and
/// `[dependencies]` have a field for each package or profile.
const ROOT_FIELDS: &[&str] = &[
    "package",
    "packages",
    "library",
    "executable",
    "profile",
    "dependencies",
];
const PACKAGE_FIELDS: &[&str] = &["name", "build", "build-in"];
const LIBRARY_FIELDS: &[&str] = &["dirs"];
const EXECUTABLE_FIELDS: &[&str] = &["name", "main", "profile"];
const PROFILE_FIELDS: &[&str] = &["sac2c"];
const DEPENDENCY_FIELDS: &[&str] = &[
    "version",
    "git",
    "branch",
    "rev",
    "relative-path",
    "absolute-path",
];

impl Configuration {
    /// Reads and checks a `KnapSaC.toml`.
    ///
    /// ```
    /// use knapsac::manifest::configuration::Configuration;
    /// use knapsac::testing::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let path = dir.file(
    ///     "KnapSaC.toml",
    ///     "[package]\nname = \"bench\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/main.sac\"\n",
    /// );
    /// let configuration = Configuration::read(&path).unwrap();
    /// assert_eq!(configuration.package.unwrap().name.as_str(), "bench");
    /// ```
    pub fn read(path: &Path) -> Result<Self, ConfigurationError> {
        let text = file_access::read_to_string(path)?;
        Self::parse(&text, path)
    }

    /// Checks the text of a `KnapSaC.toml`. `path` is only used in errors.
    pub fn parse(text: &str, path: &Path) -> Result<Self, ConfigurationError> {
        let reader = Reader { text, path };
        let document = Document::parse(text).map_err(|error| ConfigurationError::Syntax {
            path: path.to_path_buf(),
            line: reader.line(error.span(), 1),
            message: error.message().to_string(),
        })?;
        reader.configuration(document.as_table())
    }
}

/// A value in the parsed file: an item, a table of an array of tables, or an
/// element of an array.
#[derive(Clone, Copy)]
enum Node<'a> {
    Item(&'a Item),
    Table(&'a Table),
    Value(&'a Value),
}

impl<'a> Node<'a> {
    fn value(self) -> Option<&'a Value> {
        match self {
            Node::Item(item) => item.as_value(),
            Node::Table(_) => None,
            Node::Value(value) => Some(value),
        }
    }

    fn as_str(self) -> Option<&'a str> {
        self.value().and_then(Value::as_str)
    }

    fn as_table_like(self) -> Option<&'a dyn TableLike> {
        match self {
            Node::Item(item) => item.as_table_like(),
            Node::Table(table) => Some(table),
            Node::Value(value) => value.as_inline_table().map(|table| table as &dyn TableLike),
        }
    }

    fn span(self) -> Option<Range<usize>> {
        match self {
            Node::Item(item) => item.span(),
            Node::Table(table) => table.span(),
            Node::Value(value) => value.span(),
        }
    }

    /// What the value is, for errors.
    fn description(self) -> &'static str {
        match self {
            Node::Item(item) => describe(item),
            Node::Table(_) => "a table",
            Node::Value(value) => describe_value(value),
        }
    }
}

/// A field of a table, with where it is.
struct Field<'a> {
    /// The full name, such as `dependencies.fft.git`.
    name: String,
    /// The line of its key.
    line: usize,
    node: Node<'a>,
}

/// The fields of one table, which are taken out one by one.
struct Fields<'a> {
    /// The full name of the table, empty for the root.
    name: String,
    /// The line of the table's header, or of its key.
    line: usize,
    fields: Vec<(&'a str, Field<'a>)>,
}

impl<'a> Fields<'a> {
    /// Takes out a field, if the table has it.
    fn take(&mut self, key: &str) -> Option<Field<'a>> {
        let index = self.fields.iter().position(|(other, _)| *other == key)?;
        Some(self.fields.remove(index).1)
    }

    /// Takes out every field, in the order of the file.
    fn take_all(&mut self) -> Vec<(&'a str, Field<'a>)> {
        std::mem::take(&mut self.fields)
    }

    fn full_name(&self, key: &str) -> String {
        if self.name.is_empty() {
            key.to_string()
        } else {
            format!("{}.{key}", self.name)
        }
    }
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

    fn invalid(&self, line: usize, field: String, problem: Problem) -> ConfigurationError {
        ConfigurationError::Invalid {
            path: self.path.to_path_buf(),
            line,
            field,
            problem,
        }
    }

    fn field_error(&self, field: &Field<'_>, problem: impl Into<Problem>) -> ConfigurationError {
        self.invalid(field.line, field.name.clone(), problem.into())
    }

    fn wrong_type(&self, field: &Field<'_>, expected: &'static str) -> ConfigurationError {
        self.field_error(
            field,
            Problem::WrongType {
                expected,
                found: field.node.description(),
            },
        )
    }

    /// The fields of a field that must be a table. With `known`, every other
    /// field is an error; without, every key is allowed.
    fn table<'t>(
        &self,
        field: &Field<'t>,
        known: Option<&[&str]>,
    ) -> Result<Fields<'t>, ConfigurationError> {
        let table = field
            .node
            .as_table_like()
            .ok_or_else(|| self.wrong_type(field, "a table"))?;
        self.fields(field.name.clone(), field.line, table, known)
    }

    fn fields<'t>(
        &self,
        name: String,
        line: usize,
        table: &'t dyn TableLike,
        known: Option<&[&str]>,
    ) -> Result<Fields<'t>, ConfigurationError> {
        let mut fields = Fields {
            name,
            line,
            fields: Vec::new(),
        };
        for (key, item) in table.iter() {
            let field = Field {
                name: fields.full_name(key),
                line: self.line(table.key(key).and_then(Key::span), line),
                node: Node::Item(item),
            };
            if known.is_some_and(|known| !known.contains(&key)) {
                return Err(self.field_error(&field, Problem::Unknown));
            }
            fields.fields.push((key, field));
        }
        Ok(fields)
    }

    fn string<'t>(&self, field: &Field<'t>) -> Result<&'t str, ConfigurationError> {
        field
            .node
            .as_str()
            .ok_or_else(|| self.wrong_type(field, "a string"))
    }

    /// A field that must be there.
    fn required<'t>(
        &self,
        fields: &mut Fields<'t>,
        key: &str,
    ) -> Result<Field<'t>, ConfigurationError> {
        match fields.take(key) {
            Some(field) => Ok(field),
            None => Err(self.invalid(fields.line, fields.full_name(key), Problem::Missing)),
        }
    }

    /// The elements of a list, each as a field with its own line.
    fn list<'t>(
        &self,
        field: &Field<'t>,
        expected: &'static str,
    ) -> Result<Vec<Field<'t>>, ConfigurationError> {
        let element = |node: Node<'t>| Field {
            name: field.name.clone(),
            line: self.line(node.span(), field.line),
            node,
        };
        match field.node {
            Node::Item(Item::ArrayOfTables(tables)) => Ok(tables
                .iter()
                .map(|table| element(Node::Table(table)))
                .collect()),
            _ => match field.node.value() {
                Some(Value::Array(array)) => Ok(array
                    .iter()
                    .map(|value| element(Node::Value(value)))
                    .collect()),
                _ => Err(self.wrong_type(field, expected)),
            },
        }
    }

    fn package_path(&self, field: &Field<'_>) -> Result<PackagePath, ConfigurationError> {
        let text = self.string(field)?;
        PackagePath::new(text).map_err(|problem| self.path_error(field, text, problem))
    }

    fn path_error(
        &self,
        field: &Field<'_>,
        path: &str,
        problem: PathProblem,
    ) -> ConfigurationError {
        self.field_error(
            field,
            Problem::Path {
                path: path.to_string(),
                problem,
            },
        )
    }

    fn configuration(&self, root: &dyn TableLike) -> Result<Configuration, ConfigurationError> {
        let mut root = self.fields(String::new(), 1, root, Some(ROOT_FIELDS))?;
        let packages_field = root.take("packages");
        let package = match root.take("package") {
            Some(field) => Some(self.package(&field, &mut root)?),
            None => {
                if let Some((_, field)) = root.fields.first() {
                    return Err(self.field_error(field, Problem::WithoutPackage));
                }
                None
            }
        };
        let packages = match packages_field {
            Some(field) => self.packages(&field, package.as_ref().map(|package| &package.name))?,
            None => BTreeMap::new(),
        };
        Ok(Configuration { package, packages })
    }

    /// `[packages]`, in a file whose own `[package]` is called `own`, if it
    /// has one.
    fn packages(
        &self,
        field: &Field<'_>,
        own: Option<&PackageName>,
    ) -> Result<BTreeMap<PackageName, PackagePath>, ConfigurationError> {
        let mut packages = BTreeMap::new();
        for (name, field) in self.table(field, None)?.take_all() {
            let name = PackageName::new(name).map_err(|error| self.field_error(&field, error))?;
            if own == Some(&name) {
                return Err(self.field_error(&field, Problem::OwnPackage(name)));
            }
            let dir = self.package_path(&field)?;
            if dir.is_package_dir() {
                return Err(self.path_error(&field, self.string(&field)?, PathProblem::Root));
            }
            packages.insert(name, dir);
        }
        Ok(packages)
    }

    /// `[package]` and the tables that belong to it, which are taken out of
    /// `root`.
    fn package(
        &self,
        field: &Field<'_>,
        root: &mut Fields<'_>,
    ) -> Result<Package, ConfigurationError> {
        let mut fields = self.table(field, Some(PACKAGE_FIELDS))?;
        let name_field = self.required(&mut fields, "name")?;
        let name = PackageName::new(self.string(&name_field)?)
            .map_err(|error| self.field_error(&name_field, error))?;
        let build = match fields.take("build") {
            Some(field) => Some(self.package_path(&field)?),
            None => None,
        };
        let build_in = match fields.take("build-in") {
            Some(field) => {
                let path = self.package_path(&field)?;
                if build.is_none() {
                    return Err(self.field_error(&field, Problem::BuildInWithoutBuild));
                }
                Some(path)
            }
            None => None,
        };
        let library = match root.take("library") {
            Some(field) => Some(self.library(&field)?),
            None => None,
        };
        let profiles = match root.take("profile") {
            Some(field) => self.profiles(&field)?,
            None => BTreeMap::new(),
        };
        let executables = match root.take("executable") {
            Some(field) => self.executables(&field, &profiles)?,
            None => Vec::new(),
        };
        let dependencies = match root.take("dependencies") {
            Some(field) => self.dependencies(&field)?,
            None => BTreeMap::new(),
        };
        if library.is_none() && executables.is_empty() {
            return Err(self.field_error(field, Problem::Empty));
        }
        Ok(Package {
            name,
            build,
            build_in,
            library,
            executables,
            profiles,
            dependencies,
        })
    }

    fn library(&self, field: &Field<'_>) -> Result<Library, ConfigurationError> {
        let mut fields = self.table(field, Some(LIBRARY_FIELDS))?;
        let dirs_field = self.required(&mut fields, "dirs")?;
        let entries = if dirs_field.node.as_str().is_some() {
            vec![dirs_field]
        } else {
            let entries = self.list(&dirs_field, "a string or a list of strings")?;
            if entries.is_empty() {
                return Err(self.field_error(&dirs_field, Problem::EmptyDirs));
            }
            entries
        };
        let mut dirs: Vec<(PackagePath, &str)> = Vec::new();
        for entry in &entries {
            let text = self.string(entry)?;
            let path = self.package_path(entry)?;
            for (other, other_text) in &dirs {
                let (inner, outer) = if path.is_in(other) {
                    (text, *other_text)
                } else if other.is_in(&path) {
                    (*other_text, text)
                } else {
                    continue;
                };
                return Err(self.field_error(
                    entry,
                    Problem::Overlap {
                        inner: inner.to_string(),
                        outer: outer.to_string(),
                    },
                ));
            }
            dirs.push((path, text));
        }
        Ok(Library {
            dirs: dirs.into_iter().map(|(path, _)| path).collect(),
        })
    }

    fn profiles(
        &self,
        field: &Field<'_>,
    ) -> Result<BTreeMap<ProfileName, Profile>, ConfigurationError> {
        let mut profiles = BTreeMap::new();
        for (name, field) in self.table(field, None)?.take_all() {
            let name = ProfileName::new(name).map_err(|error| self.field_error(&field, error))?;
            let mut fields = self.table(&field, Some(PROFILE_FIELDS))?;
            let options = self.required(&mut fields, "sac2c")?;
            let sac2c = self
                .list(&options, "a list of strings")?
                .iter()
                .map(|option| self.string(option).map(str::to_string))
                .collect::<Result<_, _>>()?;
            profiles.insert(name, Profile { sac2c });
        }
        Ok(profiles)
    }

    fn executables(
        &self,
        field: &Field<'_>,
        profiles: &BTreeMap<ProfileName, Profile>,
    ) -> Result<Vec<Executable>, ConfigurationError> {
        let mut executables: Vec<Executable> = Vec::new();
        for entry in self.list(field, "a list of tables, `[[executable]]`")? {
            let mut fields = self.table(&entry, Some(EXECUTABLE_FIELDS))?;
            let name_field = self.required(&mut fields, "name")?;
            let name = ExecutableName::new(self.string(&name_field)?)
                .map_err(|error| self.field_error(&name_field, error))?;
            if executables.iter().any(|executable| executable.name == name) {
                return Err(self.field_error(&name_field, Problem::DuplicateExecutable(name)));
            }
            let main = self.package_path(&self.required(&mut fields, "main")?)?;
            let profile = match fields.take("profile") {
                Some(field) => {
                    let profile = ProfileName::new(self.string(&field)?)
                        .map_err(|error| self.field_error(&field, error))?;
                    if !profiles.contains_key(&profile) {
                        return Err(self.field_error(&field, Problem::UnknownProfile(profile)));
                    }
                    Some(profile)
                }
                None => None,
            };
            executables.push(Executable {
                name,
                main,
                profile,
            });
        }
        Ok(executables)
    }

    fn dependencies(
        &self,
        field: &Field<'_>,
    ) -> Result<BTreeMap<PackageName, Dependency>, ConfigurationError> {
        let mut dependencies = BTreeMap::new();
        for (name, field) in self.table(field, None)?.take_all() {
            let name = PackageName::new(name).map_err(|error| self.field_error(&field, error))?;
            dependencies.insert(name, self.dependency(&field)?);
        }
        Ok(dependencies)
    }

    fn dependency(&self, field: &Field<'_>) -> Result<Dependency, ConfigurationError> {
        if field.node.as_str().is_some() {
            return Ok(Dependency::Index {
                version: self.requirement(field)?,
            });
        }
        if field.node.as_table_like().is_none() {
            return Err(self.wrong_type(field, "a version requirement or a table"));
        }
        let mut fields = self.table(field, Some(DEPENDENCY_FIELDS))?;
        let mut take = |key: &'static str| fields.take(key).map(|field| (key, field));
        let version = take("version");
        let git = take("git");
        let branch = take("branch");
        let rev = take("rev");
        let relative = take("relative-path");
        let absolute = take("absolute-path");
        let source = self.only_one([&git, &relative, &absolute])?;
        let not_for = |kind: &'static str, (key, field): &(&'static str, Field<'_>)| {
            self.field_error(field, Problem::NotForKind { field: key, kind })
        };
        match source {
            None => {
                if let Some(field) = branch.as_ref().or(rev.as_ref()) {
                    return Err(not_for("without `git`", field));
                }
                let Some((_, version)) = &version else {
                    return Err(self.invalid(
                        fields.line,
                        fields.full_name("version"),
                        Problem::Missing,
                    ));
                };
                Ok(Dependency::Index {
                    version: self.requirement(version)?,
                })
            }
            Some(("git", url_field)) => {
                let url = GitUrl::new(self.string(url_field)?)
                    .map_err(|error| self.field_error(url_field, error))?;
                let reference = match self.only_one([&version, &branch, &rev])? {
                    Some(("version", field)) => GitReference::Version(self.requirement(field)?),
                    Some(("branch", field)) => GitReference::Branch(
                        RefName::new(self.string(field)?)
                            .map_err(|error| self.field_error(field, error))?,
                    ),
                    Some((_, field)) => GitReference::Rev(
                        Commit::new(self.string(field)?)
                            .map_err(|error| self.field_error(field, error))?,
                    ),
                    None => return Err(self.field_error(url_field, Problem::NoGitReference)),
                };
                Ok(Dependency::Git { url, reference })
            }
            Some((key, path_field)) => {
                if let Some(field) = [&version, &branch, &rev].into_iter().flatten().next() {
                    return Err(not_for("on a path", field));
                }
                let text = self.string(path_field)?;
                let absolute = key == "absolute-path";
                if let Some(problem) = dependency_path_problem(text, absolute) {
                    return Err(self.path_error(path_field, text, problem));
                }
                Ok(if absolute {
                    Dependency::AbsolutePath(PathBuf::from(text))
                } else {
                    Dependency::RelativePath(PathBuf::from(text))
                })
            }
        }
    }

    /// A `version`, which must be a valid version requirement.
    fn requirement(&self, field: &Field<'_>) -> Result<VersionReq, ConfigurationError> {
        let text = self.string(field)?;
        VersionReq::parse(text).map_err(|error| {
            self.field_error(
                field,
                Problem::Requirement {
                    requirement: text.to_string(),
                    reason: error.to_string(),
                },
            )
        })
    }

    /// The one field of `choices` that is given, if any, or an error for the
    /// second one that is given.
    fn only_one<'f, 't>(
        &self,
        choices: [&'f Option<(&'static str, Field<'t>)>; 3],
    ) -> Result<Option<(&'static str, &'f Field<'t>)>, ConfigurationError> {
        let mut given = choices
            .into_iter()
            .flatten()
            .map(|(key, field)| (*key, field));
        let first = given.next();
        if let (Some((first, _)), Some((second, field))) = (first, given.next()) {
            return Err(self.field_error(field, Problem::Conflict(first, second)));
        }
        Ok(first)
    }
}
