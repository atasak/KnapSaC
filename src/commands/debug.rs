//! `knapsac debug` (see "`knapsac debug`" in
//! `doc/design/building-and-running.md`), which builds what one module or
//! program uses, and makes one call of `sac2c` on it with any option that
//! `sac2c` knows.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use super::build::{BuildRequest, Built, DebugUnit, Roots, build_units};
use super::run::keep_running_on_ctrl_c;
use crate::build::compile::{compile_c_files, print_warnings};
use crate::build::graph::{ModuleId, Unit};
use crate::file_access;
use crate::manifest::configuration::Package;
use crate::manifest::identifiers::{ExecutableName, IdentifierError, ModuleName, PackageName};
use crate::output::{Output, shell_words};
use crate::resolution::modules::BuildPackage;
use crate::sac2c::arguments::Arguments;
use crate::sac2c::command_line::GivenOption;

/// The `<unit>` of `knapsac debug`, as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitName {
    /// A name without `/`: an executable or a module of the project.
    Name(String),
    /// `<package>/<Module>`: a module of a package of the build.
    Module(PackageName, ModuleName),
    /// `exec/<name>`: an executable of the project.
    Executable(ExecutableName),
}

/// An error in the `<unit>` of `knapsac debug`, which is an error of the
/// command line.
#[derive(Debug, thiserror::Error)]
pub enum UnitNameError {
    /// A package, module or executable name with `/` is not valid.
    #[error(transparent)]
    Name(#[from] IdentifierError),
    /// A name without `/` is neither a module's nor an executable's name.
    #[error("`{0}` is neither the name of a module nor that of an executable")]
    Neither(String),
}

impl std::str::FromStr for UnitName {
    type Err = UnitNameError;

    /// Reads `<package>/<Module>`, `exec/<name>`, or a name without `/`.
    ///
    /// ```
    /// use knapsac::commands::debug::UnitName;
    ///
    /// assert!(matches!("fft/Twiddle".parse(), Ok(UnitName::Module(..))));
    /// assert!(matches!("exec/bench".parse(), Ok(UnitName::Executable(_))));
    /// assert!(matches!("bench".parse(), Ok(UnitName::Name(_))));
    /// assert!("exec/Bench".parse::<UnitName>().is_err());
    /// assert!("a-B".parse::<UnitName>().is_err());
    /// ```
    fn from_str(text: &str) -> Result<Self, UnitNameError> {
        match text.split_once('/') {
            Some(("exec", name)) => Ok(UnitName::Executable(ExecutableName::new(name)?)),
            Some((package, module)) => Ok(UnitName::Module(
                PackageName::new(package)?,
                ModuleName::new(module)?,
            )),
            None => {
                if ExecutableName::new(text).is_ok() || ModuleName::new(text).is_ok() {
                    Ok(UnitName::Name(text.to_string()))
                } else {
                    Err(UnitNameError::Neither(text.to_string()))
                }
            }
        }
    }
}

/// An error of `knapsac debug`.
#[derive(Debug, thiserror::Error)]
pub enum DebugError {
    /// No unit is named, and the project has no executable.
    #[error("the project has no executable, so `knapsac debug` needs the name of a module")]
    NoExecutable {
        /// The line that lists the project's modules.
        details: Vec<String>,
    },
    /// No unit is named, and the project has several executables.
    #[error(
        "the project has several executables, so `knapsac debug` needs the name of a module or executable"
    )]
    SeveralExecutables {
        /// The line that lists their names.
        details: Vec<String>,
    },
    /// A name without `/` is neither an executable nor a module of the
    /// project.
    #[error("the project has no executable or module `{name}`")]
    Unknown {
        /// The name.
        name: String,
        /// The lines that list the project's executables and modules.
        details: Vec<String>,
    },
    /// The project has no executable with the name of `exec/<name>`.
    #[error("the project has no executable `{name}`")]
    UnknownExecutable {
        /// The name.
        name: ExecutableName,
        /// The line that lists the project's executables.
        details: Vec<String>,
    },
    /// The project uses no package with the name of `<package>/<Module>`.
    #[error("the project uses no package `{name}`")]
    UnknownPackage {
        /// The name.
        name: PackageName,
    },
    /// The package of `<package>/<Module>` has no such module.
    #[error("package `{package}` has no module `{module}`")]
    UnknownModule {
        /// The package.
        package: PackageName,
        /// The module.
        module: ModuleName,
        /// The line that lists the package's modules.
        details: Vec<String>,
    },
    /// A name without `/` is both an executable and a module of the project.
    #[error("{name} is both an executable and a module of {package}")]
    Both {
        /// The name.
        name: String,
        /// The project's package.
        package: PackageName,
        /// The lines that say how to choose.
        details: Vec<String>,
    },
    /// KnapSaC cannot keep running on Ctrl-C while `sac2c` runs.
    #[error("cannot set what Ctrl-C does while sac2c runs")]
    CtrlC(#[source] io::Error),
}

impl DebugError {
    /// The lines that the program prints below the `error:` line.
    pub fn details(&self) -> Vec<&str> {
        match self {
            DebugError::NoExecutable { details }
            | DebugError::SeveralExecutables { details }
            | DebugError::Unknown { details, .. }
            | DebugError::UnknownExecutable { details, .. }
            | DebugError::UnknownModule { details, .. }
            | DebugError::Both { details, .. } => details.iter().map(String::as_str).collect(),
            DebugError::UnknownPackage { .. } | DebugError::CtrlC(_) => Vec::new(),
        }
    }
}

/// The line that lists `names`, such as `Its executables are: bench, solve`,
/// or says that there are none.
fn listing(kind: &str, names: &[&str]) -> String {
    if names.is_empty() {
        format!("It has no {kind}.")
    } else {
        format!("Its {kind} are: {}", names.join(", "))
    }
}

/// The unit that `knapsac debug` works on: the one called `name`, or the
/// project's only executable if no name is given. `packages` are the
/// packages of the build, with their modules.
pub fn choose_unit(
    project: &Package,
    packages: &BTreeMap<PackageName, BuildPackage>,
    name: Option<&UnitName>,
) -> Result<Unit, DebugError> {
    let executables: Vec<&str> = project
        .executables
        .iter()
        .map(|executable| executable.name.as_str())
        .collect();
    let modules_of = |package: &PackageName| -> Vec<&str> {
        packages
            .get(package)
            .map(|package| package.modules.keys().map(ModuleName::as_str).collect())
            .unwrap_or_default()
    };
    let modules = modules_of(&project.name);
    let module = |module: ModuleName| {
        Unit::Module(ModuleId {
            package: project.name.clone(),
            module,
        })
    };
    match name {
        None => match project.executables.as_slice() {
            [] => Err(DebugError::NoExecutable {
                details: vec![listing("modules", &modules)],
            }),
            [only] => Ok(Unit::Executable(only.name.clone())),
            _ => Err(DebugError::SeveralExecutables {
                details: vec![listing("executables", &executables)],
            }),
        },
        Some(UnitName::Executable(name)) => {
            if executables.contains(&name.as_str()) {
                Ok(Unit::Executable(name.clone()))
            } else {
                Err(DebugError::UnknownExecutable {
                    name: name.clone(),
                    details: vec![listing("executables", &executables)],
                })
            }
        }
        Some(UnitName::Module(package, module)) => {
            if !packages.contains_key(package) {
                return Err(DebugError::UnknownPackage {
                    name: package.clone(),
                });
            }
            let modules = modules_of(package);
            if modules.contains(&module.as_str()) {
                Ok(Unit::Module(ModuleId {
                    package: package.clone(),
                    module: module.clone(),
                }))
            } else {
                Err(DebugError::UnknownModule {
                    package: package.clone(),
                    module: module.clone(),
                    details: vec![listing("modules", &modules)],
                })
            }
        }
        Some(UnitName::Name(name)) => {
            let is_executable = executables.contains(&name.as_str());
            let is_module = modules.contains(&name.as_str());
            match (is_executable, is_module) {
                (true, true) => Err(DebugError::Both {
                    name: name.clone(),
                    package: project.name.clone(),
                    details: vec![
                        format!("For the executable, use `knapsac debug exec/{name}`."),
                        format!(
                            "For the module, use `knapsac debug {}/{name}`.",
                            project.name
                        ),
                    ],
                }),
                (true, false) => Ok(Unit::Executable(
                    ExecutableName::new(name).expect("an executable's name is valid"),
                )),
                (false, true) => Ok(module(
                    ModuleName::new(name).expect("a module's name is valid"),
                )),
                (false, false) => Err(DebugError::Unknown {
                    name: name.clone(),
                    details: vec![
                        listing("executables", &executables),
                        listing("modules", &modules),
                    ],
                }),
            }
        }
    }
}

/// What `knapsac debug` is given, besides what `knapsac build` is given.
#[derive(Debug, Clone, Copy)]
pub struct DebugRequest<'a> {
    /// What the build is given. `build.targets` holds one target, and
    /// `build.options` are the options of `sac2c` on the command line,
    /// which only the call on the unit gets.
    pub build: BuildRequest<'a>,
    /// The unit, if it is named.
    pub unit: Option<&'a UnitName>,
    /// `--command-only`: print the call of `sac2c`, but do not make it.
    pub command_only: bool,
}

/// What `knapsac debug` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Debugged {
    /// For `--command-only`: the text for standard output, the directory as
    /// `cd <directory>` and then the command line, as a shell reads them.
    Command(String),
    /// `sac2c` ran, and ended in this way.
    Ran(ExitStatus),
}

/// `knapsac debug`: builds everything that the unit uses, as
/// [`build`](super::build::build) does, but without the options of the
/// command line, and then calls `sac2c` on the unit's file in
/// `target/<target>/<profile>/debug/<package>/<Module>/` or
/// `debug/exec/<name>/`, which is emptied first and kept afterwards:
///
/// ```text
/// sac2c -t <target> -T <dir1> -L <dir1> … <profile's options> <command line's options> -Xp -I<inc1> … -E <lib1> … [-o <out>] <file>
/// ```
///
/// `<inc1>`, … are the include directories of its
/// [C files](crate::build::c_files::CFiles), whose warnings are printed
/// first, and `<lib1>`, … its library directories. The C files are compiled before, in the directory, with the
/// profile's options, and the objects of the build script copied there, as
/// [`build_all`](crate::build::compile::build_all) does, also with
/// `request.command_only`. `-o` is passed only if the command line has none: `<out>` is the
/// directory for a module, and `<directory>/<name>` for an executable. The
/// paths of `-o` and `-olib` on the command line, relative to the
/// directory, are checked. The call has KnapSaC's standard input, output and
/// error, and while it runs, Ctrl-C does not stop KnapSaC, which waits for
/// it. The project lock and `cache.lock` are held until it ends. Nothing is
/// recorded as built: the unit gets no fingerprint and no build entry.
///
/// With `request.command_only`, the result is the directory and the command
/// line, and `sac2c` is not called on the unit.
pub fn debug(request: &DebugRequest<'_>, output: &Output) -> Result<Debugged, crate::Error> {
    let Built {
        debug,
        cache,
        project_lock,
        ..
    } = build_units(&request.build, Roots::Debug(request.unit), output)?;
    let unit = debug.expect("a build for knapsac debug gives its unit");
    let dir = debug_dir(&unit);
    if file_access::symlink_metadata(&dir).is_ok() {
        file_access::remove_dir_all(&dir)?;
    }
    file_access::create_dir_all(&dir)?;
    let sac2c = request.build.sac2c;
    print_warnings(output, &unit.c_files);
    let base = Arguments::new(&unit.target).options(&unit.options);
    let said = compile_c_files(
        sac2c,
        &base,
        &unit.c_files,
        &unit.unit,
        &unit.description,
        &dir,
        output,
    )?;
    if !said.is_empty() {
        output.block(&said);
    }
    let arguments = arguments(&unit, request.build.options, &dir)?;
    let line = shell_words(
        std::iter::once(sac2c.path().as_os_str()).chain(arguments.iter().map(OsString::as_os_str)),
    );
    if request.command_only {
        let cd = shell_words([OsStr::new("cd"), dir.as_os_str()]);
        return Ok(Debugged::Command(format!("{cd}\n{line}\n")));
    }
    output.status("Directory", dir.display());
    output.status("Running", &line);
    keep_running_on_ctrl_c().map_err(DebugError::CtrlC)?;
    let status = sac2c.run_in(&arguments, &dir)?;
    drop(cache);
    drop(project_lock);
    Ok(Debugged::Ran(status))
}

/// The directory of the call: `target/<target>/<profile>/debug/` with the
/// unit in its full form, `<package>/<Module>` or `exec/<name>`.
fn debug_dir(unit: &DebugUnit) -> PathBuf {
    let debug = unit.build_dir.join("debug");
    match &unit.unit {
        Unit::Module(id) => debug.join(id.package.as_str()).join(id.module.as_str()),
        Unit::Executable(name) => debug.join("exec").join(name.as_str()),
    }
}

/// The arguments of the call of `sac2c` on `unit` in `dir`, with the
/// options of the command line, `given`.
fn arguments(
    unit: &DebugUnit,
    given: &[GivenOption],
    dir: &Path,
) -> Result<Vec<OsString>, crate::Error> {
    let mut has_output = false;
    for option in given {
        let name = option.option().name;
        if name == "o" || name == "olib" {
            has_output |= name == "o";
            if let Some(path) = option.argument() {
                file_access::check_path(&dir.join(path))?;
            }
        }
    }
    let mut arguments = Arguments::new(&unit.target)
        .uses(&unit.uses)
        .options(&unit.options)
        .options(given)
        .include_dirs(&unit.c_files.include_dirs)
        .library_dirs(&unit.c_files.library_dirs);
    if !has_output {
        let out = match &unit.unit {
            Unit::Module(_) => dir.to_path_buf(),
            Unit::Executable(name) => dir.join(name.as_str()),
        };
        arguments = arguments.output(&out);
    }
    Ok(arguments.file(&unit.file))
}
