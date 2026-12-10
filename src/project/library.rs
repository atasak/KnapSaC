//! Finding a package's modules on disk (see `[library]` in
//! `doc/design/configuration-file.md`).
//!
//! [`find_modules`] lists the `.sac` files of the library, and checks the
//! rules that depend on the files on disk: no symbolic links, no other
//! packages or built files in the library, and unique module names. It also
//! checks each executable's `main`, and the files of the build script.

use std::collections::BTreeMap;
use std::fs::Metadata;
use std::path::Path;

use crate::file_access::{self, FileAccessError};
use crate::manifest::configuration::{FILE_NAME, Package, PackagePath};
use crate::manifest::identifiers::{ExecutableName, IdentifierError, ModuleName, PackageName};

/// The directories of a package that a library must not take in.
const RESERVED_DIRS: [&str; 2] = ["target", ".git"];

/// An error of finding a package's modules.
#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    /// A file cannot be read, or does not exist.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
    /// A symbolic link in the library, in an entry of `dirs` or in a `main`.
    #[error("`{path}` in the package {package} is a symbolic link, which KnapSaC does not follow")]
    SymbolicLink {
        /// The package.
        package: PackageName,
        /// The link, relative to the package's directory.
        path: PackagePath,
    },
    /// A file in the library that is not a regular file or a directory, such
    /// as a FIFO.
    #[error("`{path}` in the library of {package} is neither a regular file nor a directory")]
    NotAFileOrDirectory {
        /// The package.
        package: PackageName,
        /// The file, relative to the package's directory.
        path: PackagePath,
    },
    /// An entry of `dirs` that is a file without `.sac`.
    #[error(
        "`{entry}` in `dirs` of the library of {package} is a file that does not end in `.sac`"
    )]
    NotSac {
        /// The package.
        package: PackageName,
        /// The entry.
        entry: PackagePath,
    },
    /// A `.sac` file whose name is not a module name.
    #[error("`{path}` in the library of {package} is not named after a module")]
    ModuleName {
        /// The package.
        package: PackageName,
        /// The file, relative to the package's directory.
        path: PackagePath,
        /// The rule that its name breaks.
        #[source]
        source: IdentifierError,
    },
    /// A directory in `dirs` that is, contains or is inside the package's
    /// `target/` or `.git/`.
    #[error("`{dir}` in `dirs` of the library of {package} takes in the package's `{reserved}`")]
    Reserved {
        /// The package.
        package: PackageName,
        /// The entry of `dirs`.
        dir: PackagePath,
        /// `target` or `.git`.
        reserved: &'static str,
    },
    /// A directory in the library with its own `KnapSaC.toml`.
    #[error("`{dir}` in the library of {package} has its own `KnapSaC.toml`")]
    OtherPackage {
        /// The package.
        package: PackageName,
        /// The directory, relative to the package's directory.
        dir: PackagePath,
    },
    /// Two files with the same module name.
    #[error("the library of {package} has two modules {name}: {first} and {second}")]
    DuplicateModule {
        /// The package.
        package: PackageName,
        /// The module's name.
        name: ModuleName,
        /// The first file.
        first: PackagePath,
        /// The second file.
        second: PackagePath,
    },
    /// Two module names that differ only in case.
    #[error(
        "the library of {package} has modules {first_name} and {second_name}, whose names differ only in case: {first} and {second}"
    )]
    CaseClash {
        /// The package.
        package: PackageName,
        /// The first module.
        first_name: ModuleName,
        /// Its file.
        first: PackagePath,
        /// The second module.
        second_name: ModuleName,
        /// Its file.
        second: PackagePath,
    },
    /// An executable's `main` that is not a regular file.
    #[error(
        "the `main` of the executable {executable} of {package}, `{main}`, is not a regular file"
    )]
    MainNotAFile {
        /// The package.
        package: PackageName,
        /// The executable.
        executable: ExecutableName,
        /// Its `main`.
        main: PackagePath,
    },
    /// A `build` that is not a regular file.
    #[error("the build script of {package}, `{build}`, is not a regular file")]
    BuildNotAFile {
        /// The package.
        package: PackageName,
        /// Its `build`.
        build: PackagePath,
    },
    /// A `build-in` that is not a directory.
    #[error("the `build-in` of {package}, `{dir}`, is not a directory")]
    BuildInNotADirectory {
        /// The package.
        package: PackageName,
        /// Its `build-in`.
        dir: PackagePath,
    },
    /// A `build-in` that is, contains or is inside the package's `target/`
    /// or `.git/`.
    #[error("the `build-in` of {package}, `{dir}`, takes in the package's `{reserved}`")]
    BuildInReserved {
        /// The package.
        package: PackageName,
        /// Its `build-in`.
        dir: PackagePath,
        /// `target` or `.git`.
        reserved: &'static str,
    },
    /// An executable's `main` that is one of the library's modules.
    #[error(
        "the `main` of the executable {executable} of {package}, `{main}`, is one of the library's modules"
    )]
    MainInLibrary {
        /// The package.
        package: PackageName,
        /// The executable.
        executable: ExecutableName,
        /// Its `main`.
        main: PackagePath,
    },
}

/// Finds the modules of a package's library, in the package's directory
/// `package_dir`, and checks the `main` of each executable, and the `build`
/// and `build-in` of a build script: `build` must be a regular file and
/// `build-in` a directory, neither a symbolic link nor with one on its way,
/// and `build-in` must not take in `target/` or `.git/`.
///
/// The modules are one flat set: the `.sac` files of each directory in
/// `dirs`, also in subdirectories, and the listed `.sac` files. Each is named
/// after its file, without its directories. Other files are left out.
/// Symbolic links are not followed, but are errors. The result gives each
/// module's file, relative to the package's directory.
///
/// ```
/// use knapsac::manifest::configuration::Configuration;
/// use knapsac::project::library::find_modules;
/// use knapsac::testing::TestDir;
///
/// let dir = TestDir::new();
/// let path = dir.file("KnapSaC.toml", "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n");
/// knapsac::file_access::create_dir_all(&dir.path().join("src/solve")).unwrap();
/// knapsac::file_access::write(&dir.path().join("src/solve/Solve.sac"), "module Solve;").unwrap();
/// let package = Configuration::read(&path).unwrap().package.unwrap();
/// let modules = find_modules(dir.path(), &package).unwrap();
/// let solve = &modules[&"Solve".parse().unwrap()];
/// assert_eq!(solve.as_str(), "src/solve/Solve.sac");
/// ```
pub fn find_modules(
    package_dir: &Path,
    package: &Package,
) -> Result<BTreeMap<ModuleName, PackagePath>, LibraryError> {
    let mut finder = Finder {
        package_dir,
        package: &package.name,
        modules: BTreeMap::new(),
    };
    for entry in package.library.iter().flat_map(|library| &library.dirs) {
        let metadata = finder.metadata_without_links(entry)?;
        if metadata.is_file() {
            if !entry.as_str().ends_with(".sac") {
                return Err(LibraryError::NotSac {
                    package: package.name.clone(),
                    entry: entry.clone(),
                });
            }
            finder.add_module(entry)?;
        } else if metadata.is_dir() {
            if let Some(reserved) = finder.reserved_in(entry)? {
                return Err(LibraryError::Reserved {
                    package: package.name.clone(),
                    dir: entry.clone(),
                    reserved,
                });
            }
            finder.list(entry)?;
        } else {
            return Err(finder.not_a_file_or_directory(entry));
        }
    }
    for executable in &package.executables {
        let main_error = |main: &PackagePath| LibraryError::MainNotAFile {
            package: package.name.clone(),
            executable: executable.name.clone(),
            main: main.clone(),
        };
        if executable.main.is_package_dir() {
            return Err(main_error(&executable.main));
        }
        if !finder.metadata_without_links(&executable.main)?.is_file() {
            return Err(main_error(&executable.main));
        }
        if finder.modules.values().any(|path| *path == executable.main) {
            return Err(LibraryError::MainInLibrary {
                package: package.name.clone(),
                executable: executable.name.clone(),
                main: executable.main.clone(),
            });
        }
    }
    if let Some(build) = &package.build
        && (build.is_package_dir() || !finder.metadata_without_links(build)?.is_file())
    {
        return Err(LibraryError::BuildNotAFile {
            package: package.name.clone(),
            build: build.clone(),
        });
    }
    if let Some(dir) = &package.build_in {
        if !finder.metadata_without_links(dir)?.is_dir() {
            return Err(LibraryError::BuildInNotADirectory {
                package: package.name.clone(),
                dir: dir.clone(),
            });
        }
        if let Some(reserved) = finder.reserved_in(dir)? {
            return Err(LibraryError::BuildInReserved {
                package: package.name.clone(),
                dir: dir.clone(),
                reserved,
            });
        }
    }
    Ok(finder.modules)
}

/// What [`find_modules`] has found so far.
struct Finder<'a> {
    package_dir: &'a Path,
    package: &'a PackageName,
    modules: BTreeMap<ModuleName, PackagePath>,
}

impl Finder<'_> {
    /// The metadata of `path`, after checking that neither it nor a directory
    /// on its way from the package's directory is a symbolic link.
    fn metadata_without_links(&self, path: &PackagePath) -> Result<Metadata, LibraryError> {
        let mut way = PackagePath::new(".").expect("`.` is a path in the package");
        // The package's directory itself may be reached through a link.
        let mut metadata = file_access::metadata(self.package_dir)?;
        for part in path.parts() {
            way = way.join(part);
            metadata = file_access::symlink_metadata(&way.in_dir(self.package_dir))?;
            if metadata.is_symlink() {
                return Err(LibraryError::SymbolicLink {
                    package: self.package.clone(),
                    path: way,
                });
            }
        }
        Ok(metadata)
    }

    /// The package's `target` or `.git` that the directory `dir` is,
    /// contains or lies inside, if any.
    fn reserved_in(&self, dir: &PackagePath) -> Result<Option<&'static str>, LibraryError> {
        for reserved in RESERVED_DIRS {
            let inside = dir.parts().next() == Some(reserved);
            let contains =
                dir.is_package_dir() && file_access::exists(&self.package_dir.join(reserved))?;
            if inside || contains {
                return Ok(Some(reserved));
            }
        }
        Ok(None)
    }

    /// Adds the `.sac` files in a directory of the library, also in its
    /// subdirectories.
    fn list(&mut self, dir: &PackagePath) -> Result<(), LibraryError> {
        let path = dir.in_dir(self.package_dir);
        if !dir.is_package_dir() && file_access::exists(&path.join(FILE_NAME))? {
            return Err(LibraryError::OtherPackage {
                package: self.package.clone(),
                dir: dir.clone(),
            });
        }
        for entry in file_access::read_dir(&path)? {
            let name = entry
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let file = dir.join(&name);
            let metadata = file_access::symlink_metadata(&entry)?;
            if metadata.is_symlink() {
                return Err(LibraryError::SymbolicLink {
                    package: self.package.clone(),
                    path: file,
                });
            } else if metadata.is_dir() {
                self.list(&file)?;
            } else if !metadata.is_file() {
                return Err(self.not_a_file_or_directory(&file));
            } else if name.ends_with(".sac") {
                self.add_module(&file)?;
            }
        }
        Ok(())
    }

    /// Adds a `.sac` file as a module, after checking its name.
    fn add_module(&mut self, file: &PackagePath) -> Result<(), LibraryError> {
        let file_name = file.parts().last().unwrap_or_default();
        let stem = file_name.strip_suffix(".sac").unwrap_or(file_name);
        let name = ModuleName::new(stem).map_err(|source| LibraryError::ModuleName {
            package: self.package.clone(),
            path: file.clone(),
            source,
        })?;
        if let Some(first) = self.modules.get(&name) {
            return Err(LibraryError::DuplicateModule {
                package: self.package.clone(),
                name,
                first: first.clone(),
                second: file.clone(),
            });
        }
        if let Some((first_name, first)) = self
            .modules
            .iter()
            .find(|(other, _)| other.folded() == name.folded())
        {
            return Err(LibraryError::CaseClash {
                package: self.package.clone(),
                first_name: first_name.clone(),
                first: first.clone(),
                second_name: name,
                second: file.clone(),
            });
        }
        self.modules.insert(name, file.clone());
        Ok(())
    }

    fn not_a_file_or_directory(&self, path: &PackagePath) -> LibraryError {
        LibraryError::NotAFileOrDirectory {
            package: self.package.clone(),
            path: path.clone(),
        }
    }
}
