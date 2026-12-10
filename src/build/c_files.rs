//! The C files of a build (see "C files" in
//! `doc/design/building-and-running.md`): which C files each module and
//! executable compiles, found from the objects of its `#pragma linkobj`, and
//! its include directories, with the checks of the objects and the headers.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use super::BuildError;
use super::graph::{GraphInputs, Links, ModuleGraph, Unit, describe_unit, unit_file};
use super::location::indirect_uses;
use crate::file_access::{self, FileAccessError};
use crate::manifest::identifiers::PackageName;

/// A C file that a module or executable compiles before its own call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CFile {
    /// The object, `<path>.o`, as `#pragma linkobj` gives it, relative to
    /// the working directory of the call, where it is made.
    pub object: PathBuf,
    /// The C file, `<srcdir>/<path>.c`, where `<srcdir>` is the directory of
    /// the SaC file.
    pub source: PathBuf,
}

/// A warning for a module or executable, which is printed before its call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// The line after `warning:`.
    pub message: String,
    /// The lines below it.
    pub details: Vec<String>,
}

/// The C files of a module or executable, and its include directories.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CFiles {
    /// The C files that it compiles, in the order of the `-M` result.
    pub compile: Vec<CFile>,
    /// Its include directories, and those of every module that it uses,
    /// directly or indirectly, in the order in which they are passed with
    /// `-Xp -I`.
    pub include_dirs: Vec<PathBuf>,
    /// The warnings for two headers with the same name in two packages.
    pub warnings: Vec<Warning>,
}

/// The include directories of a unit itself, with its C files.
struct Own {
    compile: Vec<CFile>,
    dirs: Vec<PathBuf>,
}

/// Finds the C files and the include directories of every unit of `graph`,
/// and checks them, before anything is compiled.
///
/// An object `<path>.o` of a unit is made from `<path>.c`, both relative to
/// the directory of its SaC file, if that C file exists. An object whose C
/// file does not exist, but which exists itself next to the SaC file, is
/// left to `sac2c`, and so is an absolute path. Otherwise it is
/// [`BuildError::NoObject`]. An object whose path contains `..` and whose C
/// file exists is [`BuildError::ObjectOutside`].
///
/// A unit's own include directories are the directories of its C files and
/// of the objects with a relative path that are left to `sac2c`, in the
/// order of their paths, and then the directory of its SaC file, if it links
/// an object or a library. Its include directories are its own and those of
/// every module that it uses, directly or indirectly, in the order of the
/// modules' names, each directory once. A module counts among them by its
/// own name; those of an executable come first.
///
/// A file in a unit's own include directories with the name of one in
/// `sac2c_headers`, from [`sac2c_headers`](crate::sac2c::found::sac2c_headers),
/// is [`BuildError::HidesSac2cHeader`]. Two headers, files that end in `.h`,
/// with the same name in two include directories of one package that a unit
/// gets are [`BuildError::TwoHeaders`], and in two packages a [`Warning`].
/// Only the files directly in each directory count, if they are regular
/// files or symbolic links to one.
pub fn c_files(
    inputs: &GraphInputs<'_>,
    graph: &ModuleGraph,
    sac2c_headers: &BTreeMap<OsString, PathBuf>,
) -> Result<BTreeMap<Unit, CFiles>, BuildError> {
    let none = Links::default();
    let mut units: Vec<Unit> = graph.modules.keys().cloned().map(Unit::Module).collect();
    units.extend(graph.executables.keys().cloned().map(Unit::Executable));

    let mut listed: BTreeMap<PathBuf, Vec<OsString>> = BTreeMap::new();
    let mut own: BTreeMap<&Unit, Own> = BTreeMap::new();
    for unit in &units {
        let found = own_files(inputs, unit, graph.links.get(unit).unwrap_or(&none))?;
        check_sac2c_headers(inputs, unit, &found.dirs, sac2c_headers, &mut listed)?;
        own.insert(unit, found);
    }

    let mut all = BTreeMap::new();
    for unit in &units {
        let (used, mut order) = match unit {
            Unit::Module(id) => (&graph.modules[id], Vec::new()),
            Unit::Executable(name) => (&graph.executables[name], vec![unit.clone()]),
        };
        let mut modules = indirect_uses(graph, used);
        if let Unit::Module(id) = unit {
            modules.push(id.clone());
            modules.sort_by(|a, b| (&a.module, &a.package).cmp(&(&b.module, &b.package)));
        }
        order.extend(modules.into_iter().map(Unit::Module));

        let mut include_dirs: Vec<PathBuf> = Vec::new();
        let mut packages: Vec<&PackageName> = Vec::new();
        for dependency in &order {
            let package = match dependency {
                Unit::Module(id) => &id.package,
                Unit::Executable(_) => &inputs.project.name,
            };
            for dir in &own[dependency].dirs {
                if !include_dirs.contains(dir) {
                    include_dirs.push(dir.clone());
                    packages.push(package);
                }
            }
        }
        let warnings = check_two_headers(inputs, unit, &include_dirs, &packages, &mut listed)?;
        all.insert(
            unit.clone(),
            CFiles {
                compile: own[unit].compile.clone(),
                include_dirs,
                warnings,
            },
        );
    }
    Ok(all)
}

/// The C files of `unit`, which links `links`, and its own include
/// directories.
fn own_files(inputs: &GraphInputs<'_>, unit: &Unit, links: &Links) -> Result<Own, BuildError> {
    let (package, file) = unit_file(inputs, unit);
    let sac_file = Path::new(file.as_str());
    let relative_dir = sac_file.parent().unwrap_or(Path::new(""));
    let src_dir = package.dir.join(relative_dir);
    let mut compile = Vec::new();
    let mut dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for object in &links.objects {
        let object_path = Path::new(object);
        if object_path.is_absolute() {
            continue;
        }
        let c_file = object.strip_suffix(".o").map(|stem| format!("{stem}.c"));
        let c_exists = match &c_file {
            Some(c_file) => file_access::exists(&src_dir.join(c_file))?,
            None => false,
        };
        if let (Some(c_file), true) = (&c_file, c_exists) {
            if object_path
                .components()
                .any(|component| component == Component::ParentDir)
            {
                return Err(BuildError::ObjectOutside {
                    unit: describe_unit(inputs, unit),
                    object: object.clone(),
                    details: vec![
                        format!(
                            "The object of {} would be made outside the working directory.",
                            relative_dir.join(c_file).display()
                        ),
                        format!(
                            "Move the C file next to {} or into a directory below it.",
                            sac_file.display()
                        ),
                    ],
                });
            }
            let source = normal(&src_dir.join(c_file));
            dirs.insert(parent(&source));
            compile.push(CFile {
                object: object_path.to_path_buf(),
                source,
            });
        } else if file_access::exists(&src_dir.join(object_path))? {
            dirs.insert(parent(&normal(&src_dir.join(object_path))));
        } else {
            let shown_object = relative_dir.join(object_path);
            let (missing, add) = match &c_file {
                Some(c_file) => {
                    let shown_c = relative_dir.join(c_file);
                    (
                        format!(
                            "Neither {} nor {} exists.",
                            shown_c.display(),
                            shown_object.display()
                        ),
                        shown_c,
                    )
                }
                None => (
                    format!("{} does not exist.", shown_object.display()),
                    shown_object,
                ),
            };
            return Err(BuildError::NoObject {
                unit: describe_unit(inputs, unit),
                object: object.clone(),
                details: vec![
                    missing,
                    format!(
                        "Add {}, or correct the #pragma linkobj in {}.",
                        add.display(),
                        sac_file.display()
                    ),
                ],
            });
        }
    }
    let mut dirs: Vec<PathBuf> = dirs.into_iter().collect();
    let src_dir = normal(&src_dir);
    if (!links.objects.is_empty() || !links.libraries.is_empty()) && !dirs.contains(&src_dir) {
        dirs.push(src_dir);
    }
    Ok(Own { compile, dirs })
}

/// `path` without the parts `.`.
fn normal(path: &Path) -> PathBuf {
    path.components().collect()
}

/// The directory of the file `path`.
fn parent(path: &Path) -> PathBuf {
    path.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// The names of the files directly in `dir` that are regular files or
/// symbolic links to one, sorted, listed once for each directory in
/// `listed`.
fn files_in<'a>(
    dir: &Path,
    listed: &'a mut BTreeMap<PathBuf, Vec<OsString>>,
) -> Result<&'a [OsString], BuildError> {
    if !listed.contains_key(dir) {
        let mut names = Vec::new();
        for path in file_access::read_dir(dir)? {
            let is_file = match file_access::metadata(&path) {
                Ok(metadata) => metadata.is_file(),
                // A link whose target is missing.
                Err(FileAccessError::Io { .. }) => false,
                Err(error) => return Err(error.into()),
            };
            if is_file && let Some(name) = path.file_name() {
                names.push(name.to_os_string());
            }
        }
        names.sort();
        listed.insert(dir.to_path_buf(), names);
    }
    Ok(&listed[dir])
}

/// Checks that no file in `dirs`, the own include directories of `unit`,
/// has the name of one in `sac2c`'s include directories.
fn check_sac2c_headers(
    inputs: &GraphInputs<'_>,
    unit: &Unit,
    dirs: &[PathBuf],
    sac2c_headers: &BTreeMap<OsString, PathBuf>,
    listed: &mut BTreeMap<PathBuf, Vec<OsString>>,
) -> Result<(), BuildError> {
    let (package, _) = unit_file(inputs, unit);
    for dir in dirs {
        for name in files_in(dir, listed)? {
            if let Some(theirs) = sac2c_headers.get(name) {
                let ours = dir.join(name);
                let shown = ours.strip_prefix(&package.dir).unwrap_or(&ours);
                return Err(BuildError::HidesSac2cHeader {
                    unit: describe_unit(inputs, unit),
                    name: name.to_string_lossy().into_owned(),
                    details: vec![
                        ours.display().to_string(),
                        theirs.display().to_string(),
                        format!("Rename {}.", shown.display()),
                    ],
                });
            }
        }
    }
    Ok(())
}

/// Checks the headers, files that end in `.h`, with the same name in the
/// include directories `dirs` of `unit`, each of the package in `packages`
/// at the same index: two of one package are an error, and two of two
/// packages a warning.
fn check_two_headers(
    inputs: &GraphInputs<'_>,
    unit: &Unit,
    dirs: &[PathBuf],
    packages: &[&PackageName],
    listed: &mut BTreeMap<PathBuf, Vec<OsString>>,
) -> Result<Vec<Warning>, BuildError> {
    let mut headers: BTreeMap<OsString, Vec<(PathBuf, &PackageName)>> = BTreeMap::new();
    for (dir, package) in dirs.iter().zip(packages) {
        for name in files_in(dir, listed)? {
            if name.as_encoded_bytes().ends_with(b".h") {
                headers
                    .entry(name.clone())
                    .or_default()
                    .push((dir.join(name), *package));
            }
        }
    }
    let mut warnings = Vec::new();
    for (name, found) in headers {
        if found.len() < 2 {
            continue;
        }
        let name = name.to_string_lossy().into_owned();
        if let Some((_, package)) = found
            .iter()
            .enumerate()
            .find(|(index, (_, package))| found[..*index].iter().any(|(_, other)| other == package))
            .map(|(_, header)| header)
        {
            let mut details: Vec<String> = found
                .iter()
                .filter(|(_, other)| other == package)
                .map(|(path, _)| path.display().to_string())
                .collect();
            details.push("Rename one of them.".to_string());
            return Err(BuildError::TwoHeaders {
                unit: describe_unit(inputs, unit),
                name,
                details,
            });
        }
        warnings.push(Warning {
            message: format!(
                "{} gets two headers {name}, and uses the first",
                describe_unit(inputs, unit)
            ),
            details: found
                .iter()
                .map(|(path, package)| format!("{} ({package})", path.display()))
                .collect(),
        });
    }
    Ok(warnings)
}
