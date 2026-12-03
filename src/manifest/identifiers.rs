//! The names and other identifiers that KnapSaC reads from files, each with
//! its own type, which checks its rules when it is made.
//!
//! The rules are those of the design: names of packages, executables and
//! profiles in `doc/design/configuration-file.md` (general rules and
//! profiles), module names in its `[library]` section, commits in
//! `doc/design/central-cache.md` (keys), and Git ref names in
//! `doc/design/versions-and-lock-file.md` (checks when it is read).

use std::fmt;

/// The longest name of a package, executable, profile or module.
pub const MAX_NAME_LENGTH: usize = 64;

/// An identifier that breaks its rules.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdentifierError {
    /// A name of a package, executable or profile breaks the general rules.
    #[error(
        "`{0}` is not a valid name: a name consists of lowercase ASCII letters, digits, `-` and `_`, starts with a letter and is at most 64 characters long"
    )]
    Name(String),
    /// A package is called `exec`.
    #[error(
        "`exec` is not a package name, because `knapsac debug exec/<name>` means an executable of the project"
    )]
    Exec,
    /// A profile is called `exec`.
    #[error("`exec` is not a profile name, because profiles follow the rules for package names")]
    ExecProfile,
    /// A profile is called `default`.
    #[error("`default` is not a profile name, because `--profile default` means no profile")]
    Default,
    /// A module name breaks its rules.
    #[error(
        "`{0}` is not a module name: a module name is an ASCII letter followed by letters, digits and `_`, at most 64 characters long"
    )]
    Module(String),
    /// A commit is not 40 or 64 hexadecimal digits.
    #[error("`{0}` is not a full commit: a commit is 40 or 64 hexadecimal digits")]
    Commit(String),
    /// A Git ref name breaks the rules of `git check-ref-format`.
    #[error("`{name}` is not a valid Git ref name: {reason}")]
    RefName {
        /// The name as it was given.
        name: String,
        /// Which rule it breaks.
        reason: &'static str,
    },
}

/// Checks the general rules for names of packages, executables and profiles.
fn check_name(name: &str) -> Result<(), IdentifierError> {
    let valid = name.len() <= MAX_NAME_LENGTH
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        Err(IdentifierError::Name(name.to_string()))
    }
}

/// Implements what every identifier type has: `as_str`, `Display` and
/// `AsRef<str>`.
macro_rules! identifier {
    ($type:ident) => {
        impl $type {
            /// The identifier as text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $type {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl AsRef<str> for $type {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl std::str::FromStr for $type {
            type Err = IdentifierError;

            fn from_str(text: &str) -> Result<Self, IdentifierError> {
                Self::new(text)
            }
        }
    };
}

/// The name of a package: the general rules for names, and not `exec`.
///
/// ```
/// use knapsac::manifest::identifiers::PackageName;
///
/// assert_eq!(PackageName::new("my-matrix").unwrap().as_str(), "my-matrix");
/// assert!(PackageName::new("Matrix").is_err());
/// assert!(PackageName::new("exec").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageName(String);

impl PackageName {
    /// Checks a package's name.
    pub fn new(name: &str) -> Result<Self, IdentifierError> {
        check_name(name)?;
        if name == "exec" {
            return Err(IdentifierError::Exec);
        }
        Ok(PackageName(name.to_string()))
    }
}

identifier!(PackageName);

/// The name of an executable: the general rules for names. It may be `exec`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExecutableName(String);

impl ExecutableName {
    /// Checks an executable's name.
    pub fn new(name: &str) -> Result<Self, IdentifierError> {
        check_name(name)?;
        Ok(ExecutableName(name.to_string()))
    }
}

identifier!(ExecutableName);

/// The name of a profile: the rules for package names, and not `default`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProfileName(String);

impl ProfileName {
    /// Checks a profile's name.
    pub fn new(name: &str) -> Result<Self, IdentifierError> {
        if name == "default" {
            return Err(IdentifierError::Default);
        }
        match PackageName::new(name) {
            Ok(name) => Ok(ProfileName(name.0)),
            Err(IdentifierError::Exec) => Err(IdentifierError::ExecProfile),
            Err(error) => Err(error),
        }
    }
}

identifier!(ProfileName);

/// The name of a SaC module: an ASCII letter followed by letters, digits and
/// `_`, at most 64 characters long.
///
/// Names are compared exactly. [`ModuleName::folded`] gives the form in which
/// two names that differ only in case are equal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleName(String);

impl ModuleName {
    /// Checks a module's name.
    pub fn new(name: &str) -> Result<Self, IdentifierError> {
        let valid = name.len() <= MAX_NAME_LENGTH
            && name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if valid {
            Ok(ModuleName(name.to_string()))
        } else {
            Err(IdentifierError::Module(name.to_string()))
        }
    }

    /// The name in lowercase, which is equal for `Foo` and `foo`.
    pub fn folded(&self) -> String {
        self.0.to_ascii_lowercase()
    }
}

identifier!(ModuleName);

/// A full Git commit: 40 hexadecimal digits, or 64 for a repository that uses
/// SHA-256, always in lowercase.
///
/// ```
/// use knapsac::manifest::identifiers::Commit;
///
/// let commit = Commit::new("3147391D946BB4B6C68EDD901F2ADD6AC1F31F8C").unwrap();
/// assert_eq!(commit.as_str(), "3147391d946bb4b6c68edd901f2add6ac1f31f8c");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Commit(String);

impl Commit {
    /// Checks a commit given in any case, and makes it lowercase, as Git
    /// writes commits.
    pub fn new(commit: &str) -> Result<Self, IdentifierError> {
        if matches!(commit.len(), 40 | 64) && commit.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(Commit(commit.to_ascii_lowercase()))
        } else {
            Err(IdentifierError::Commit(commit.to_string()))
        }
    }
}

identifier!(Commit);

/// A Git ref name, such as a branch or a tag, without `refs/heads/` or
/// `refs/tags/`, that follows the rules of `git check-ref-format`.
///
/// ```
/// use knapsac::manifest::identifiers::RefName;
///
/// assert!(RefName::new("feature/fast-fft").is_ok());
/// assert!(RefName::new("a..b").is_err());
/// assert!(RefName::new("x:y").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RefName(String);

impl RefName {
    /// Checks a ref name.
    pub fn new(name: &str) -> Result<Self, IdentifierError> {
        match ref_name_problem(name) {
            None => Ok(RefName(name.to_string())),
            Some(reason) => Err(IdentifierError::RefName {
                name: name.to_string(),
                reason,
            }),
        }
    }
}

identifier!(RefName);

/// The rule of `git check-ref-format` that `name` breaks, if any. A name of
/// one level, such as `main`, is allowed, as `refs/heads/` or `refs/tags/`
/// comes before it.
fn ref_name_problem(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        return Some("it is empty");
    }
    if name == "@" {
        return Some("it is `@`");
    }
    if name.starts_with('/') || name.ends_with('/') {
        return Some("it starts or ends with `/`");
    }
    if name.contains("//") {
        return Some("it contains `//`");
    }
    if name.contains("..") {
        return Some("it contains `..`");
    }
    if name.contains("@{") {
        return Some("it contains `@{`");
    }
    if name.ends_with('.') {
        return Some("it ends with `.`");
    }
    if name
        .chars()
        .any(|c| c.is_ascii_control() || " ~^:?*[\\".contains(c))
    {
        return Some(
            "it contains a control character, a space, or one of `~`, `^`, `:`, `?`, `*`, `[` and `\\`",
        );
    }
    if name.split('/').any(|part| part.starts_with('.')) {
        return Some("a part starts with `.`");
    }
    if name.split('/').any(|part| part.ends_with(".lock")) {
        return Some("a part ends with `.lock`");
    }
    None
}
