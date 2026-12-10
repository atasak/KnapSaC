//! The C files of a build (see "C files" in
//! `doc/design/building-and-running.md`): which C files each module and
//! executable compiles, found from the objects of its `#pragma linkobj`, and
//! its include directories, with the checks of the objects and the headers.
//! For a package with a build script, it also finds the objects and headers
//! that the script made (see "What a build script makes").

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use super::BuildError;
use super::graph::{GraphInputs, Links, ModuleGraph, Unit, Used, describe_unit, unit_file};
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

/// An object that a module or executable copies from the output directory
/// of its package's build script before its own call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedObject {
    /// The object, `<path>.o`, as `#pragma linkobj` gives it, relative to
    /// the working directory of the call, where the copy goes.
    pub object: PathBuf,
    /// The object in the output directory, `<out>/<path>.o`.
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
    /// The objects that it copies from the output directory of its
    /// package's build script, in the order of the `-M` result.
    pub copy: Vec<CopiedObject>,
    /// Its include directories, and those of every module that it uses,
    /// directly or indirectly, in the order in which they are passed with
    /// `-Xp -I`.
    pub include_dirs: Vec<PathBuf>,
    /// The output directories of the build scripts that hold a library for
    /// `linkwith`, of its package and those of every module that it uses,
    /// directly or indirectly, in the order in which they are passed with
    /// `-E`.
    pub library_dirs: Vec<PathBuf>,
    /// The warnings for two headers with the same name in two packages.
    pub warnings: Vec<Warning>,
}

/// The include directories of a unit itself, with its C files and the
/// objects that it copies.
struct Own {
    compile: Vec<CFile>,
    copy: Vec<CopiedObject>,
    dirs: Vec<PathBuf>,
}

/// Finds the C files and the include directories of every unit of `graph`,
/// and checks them, before anything is compiled. For a unit that
/// [needs the output of a build script](needs_script_output), the result
/// holds the warnings found before the build, and [`unit_c_files`] finds
/// the rest just before its call.
///
/// An object `<path>.o` of a unit is made from `<path>.c`, both relative to
/// the directory of its SaC file, if that C file exists. An object whose C
/// file does not exist, but which exists itself next to the SaC file, is
/// left to `sac2c`, and so is an absolute path. Otherwise it is
/// [`BuildError::NoObject`]. An object whose path contains `..` and whose C
/// file exists is [`BuildError::ObjectOutside`]. These two errors wait for
/// [`unit_c_files`] when the unit's own package has a build script, which
/// may make the object; its other objects still give their include
/// directories.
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
    let mut units: Vec<Unit> = graph.modules.keys().cloned().map(Unit::Module).collect();
    units.extend(graph.executables.keys().cloned().map(Unit::Executable));
    collect(inputs, graph, &units, sac2c_headers, None)
}

/// Finds the C files and the include directories of `unit` of `graph`, as
/// [`c_files`] does, just before its call, once the build scripts that it
/// needs have run. `outputs` holds the output directory of the build script
/// of each package that has one, from
/// [`script_outputs`](super::script::script_outputs).
///
/// An object `<path>.o` of a unit whose package has a build script is found
/// first in the output directory `<out>`, then as `<path>.c` and then as
/// `<path>.o` next to the SaC file. One in the output is a [`CopiedObject`],
/// and is [`BuildError::CopiedObjectOutside`] if its path contains `..`. The
/// error for an object that is nowhere also names the script. The output
/// directory comes first among the unit's own include directories if a file
/// directly in it ends in `.h` and is a regular file or a symbolic link to
/// one.
///
/// The checks of the headers are made again, but give only the errors and
/// warnings that involve a header in an output directory: the others were
/// found by [`c_files`] before the build.
///
/// The output directory of each package of the unit and of the modules that
/// it uses, directly or indirectly, that holds a library, a file directly in
/// it named `lib<name>.a`, `lib<name>.so` or `lib<name>.dylib` that is a
/// regular file or a symbolic link to one, is one of its library
/// directories, in the order of its include directories, each once. Two of
/// them with a library of the same `<name>` are
/// [`BuildError::TwoLibraries`].
pub fn unit_c_files(
    inputs: &GraphInputs<'_>,
    graph: &ModuleGraph,
    unit: &Unit,
    sac2c_headers: &BTreeMap<OsString, PathBuf>,
    outputs: &BTreeMap<PackageName, PathBuf>,
) -> Result<CFiles, BuildError> {
    let mut all = collect(
        inputs,
        graph,
        std::slice::from_ref(unit),
        sac2c_headers,
        Some(outputs),
    )?;
    Ok(all.remove(unit).unwrap_or_default())
}

/// Whether `unit` of `graph` needs the output of a build script: whether
/// its package, or that of a module that it uses, directly or indirectly,
/// has a build script. Its C files and include directories then depend on
/// what the scripts make.
pub fn needs_script_output(inputs: &GraphInputs<'_>, graph: &ModuleGraph, unit: &Unit) -> bool {
    order(graph, unit).iter().any(|dependency| {
        let (package, _) = unit_file(inputs, dependency);
        package.package.build.is_some()
    })
}

/// `unit` and every module that it uses, directly or indirectly, in the
/// order of their include directories: an executable first, then the
/// modules by their names.
fn order(graph: &ModuleGraph, unit: &Unit) -> Vec<Unit> {
    static NONE: BTreeSet<Used> = BTreeSet::new();
    let (used, mut order) = match unit {
        Unit::Module(id) => (graph.modules.get(id).unwrap_or(&NONE), Vec::new()),
        Unit::Executable(name) => (
            graph.executables.get(name).unwrap_or(&NONE),
            vec![unit.clone()],
        ),
    };
    let mut modules = indirect_uses(graph, used);
    if let Unit::Module(id) = unit {
        modules.push(id.clone());
        modules.sort_by(|a, b| (&a.module, &a.package).cmp(&(&b.module, &b.package)));
    }
    order.extend(modules.into_iter().map(Unit::Module));
    order
}

/// The C files of each of `units`: before the build, as [`c_files`]
/// describes, when `outputs` is `None`, or else with the output directories
/// `outputs` of the build scripts, as [`unit_c_files`] describes.
fn collect(
    inputs: &GraphInputs<'_>,
    graph: &ModuleGraph,
    units: &[Unit],
    sac2c_headers: &BTreeMap<OsString, PathBuf>,
    outputs: Option<&BTreeMap<PackageName, PathBuf>>,
) -> Result<BTreeMap<Unit, CFiles>, BuildError> {
    let no_outputs = BTreeMap::new();
    let (outputs, output_dirs) = match outputs {
        Some(outputs) => {
            let dirs: BTreeSet<PathBuf> = outputs.values().map(|out| normal(out)).collect();
            (outputs, Some(dirs))
        }
        None => (&no_outputs, None),
    };
    let none = Links::default();
    let mut listed: BTreeMap<PathBuf, Vec<OsString>> = BTreeMap::new();
    let mut own: BTreeMap<Unit, Own> = BTreeMap::new();
    let mut all = BTreeMap::new();
    for unit in units {
        let order = order(graph, unit);
        let mut include_dirs: Vec<PathBuf> = Vec::new();
        let mut packages: Vec<&PackageName> = Vec::new();
        let mut library_dirs: Vec<(PathBuf, &PackageName)> = Vec::new();
        for dependency in &order {
            let (package, _) = unit_file(inputs, dependency);
            let name = &package.package.name;
            if package.package.build.is_some()
                && let Some(out) = outputs.get(name)
                && !library_dirs.iter().any(|(_, other)| *other == name)
                && file_access::exists(out)?
                && !libraries(files_in(&normal(out), &mut listed)?).is_empty()
            {
                library_dirs.push((normal(out), name));
            }
            if !own.contains_key(dependency) {
                let links = graph.links.get(dependency).unwrap_or(&none);
                let before = output_dirs.is_none();
                let found = own_files(inputs, dependency, links, outputs, before, &mut listed)?;
                let checked: Vec<PathBuf> = found
                    .dirs
                    .iter()
                    .filter(|dir| involved(output_dirs.as_ref(), dir))
                    .cloned()
                    .collect();
                check_sac2c_headers(inputs, dependency, &checked, sac2c_headers, &mut listed)?;
                own.insert(dependency.clone(), found);
            }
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
        let warnings = check_two_headers(
            inputs,
            unit,
            &include_dirs,
            &packages,
            output_dirs.as_ref(),
            &mut listed,
        )?;
        check_two_libraries(inputs, unit, &library_dirs, &mut listed)?;
        all.insert(
            unit.clone(),
            CFiles {
                compile: own[unit].compile.clone(),
                copy: own[unit].copy.clone(),
                include_dirs,
                library_dirs: library_dirs.into_iter().map(|(dir, _)| dir).collect(),
                warnings,
            },
        );
    }
    Ok(all)
}

/// The C files of `unit`, which links `links`, the objects that it copies
/// from the output directory in `outputs` of its package's build script,
/// and its own include directories. `before` means before the build, when
/// the errors for the objects of a package with a build script wait.
fn own_files(
    inputs: &GraphInputs<'_>,
    unit: &Unit,
    links: &Links,
    outputs: &BTreeMap<PackageName, PathBuf>,
    before: bool,
    listed: &mut BTreeMap<PathBuf, Vec<OsString>>,
) -> Result<Own, BuildError> {
    let (package, file) = unit_file(inputs, unit);
    let deferred = before && package.package.build.is_some();
    let sac_file = Path::new(file.as_str());
    let relative_dir = sac_file.parent().unwrap_or(Path::new(""));
    let src_dir = package.dir.join(relative_dir);
    let script = match (&package.package.build, outputs.get(&package.package.name)) {
        (Some(build), Some(out)) if file_access::exists(out)? => Some((build, out)),
        _ => None,
    };
    let mut compile = Vec::new();
    let mut copy = Vec::new();
    let mut dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for object in &links.objects {
        let object_path = Path::new(object);
        if object_path.is_absolute() {
            continue;
        }
        if let Some((build, out)) = script
            && file_access::exists(&out.join(object_path))?
        {
            if has_parent_dir(object_path) {
                return Err(BuildError::CopiedObjectOutside {
                    unit: describe_unit(inputs, unit),
                    object: object.clone(),
                    details: vec![
                        format!(
                            "{build} made {object}, whose copy in the working directory could be outside it."
                        ),
                        format!(
                            "Correct the #pragma linkobj in {}, so that its path has no `..`.",
                            sac_file.display()
                        ),
                    ],
                });
            }
            copy.push(CopiedObject {
                object: object_path.to_path_buf(),
                source: normal(&out.join(object_path)),
            });
            continue;
        }
        let c_file = object.strip_suffix(".o").map(|stem| format!("{stem}.c"));
        let c_exists = match &c_file {
            Some(c_file) => file_access::exists(&src_dir.join(c_file))?,
            None => false,
        };
        if let (Some(c_file), true) = (&c_file, c_exists) {
            if has_parent_dir(object_path) {
                if deferred {
                    continue;
                }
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
        } else if !deferred {
            let shown_object = relative_dir.join(object_path);
            let (mut missing, add) = match &c_file {
                Some(c_file) => {
                    let shown_c = relative_dir.join(c_file);
                    (
                        format!(
                            "Neither {} nor {} exists",
                            shown_c.display(),
                            shown_object.display()
                        ),
                        shown_c,
                    )
                }
                None => (
                    format!("{} does not exist", shown_object.display()),
                    shown_object,
                ),
            };
            if let Some((build, _)) = script {
                missing.push_str(&format!(", and {build} did not make {object}"));
            }
            missing.push('.');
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
    if let Some((_, out)) = script {
        let out = normal(out);
        let has_header = files_in(&out, listed)?
            .iter()
            .any(|name| name.as_encoded_bytes().ends_with(b".h"));
        if has_header && !dirs.contains(&out) {
            dirs.insert(0, out);
        }
    }
    let src_dir = normal(&src_dir);
    if (!links.objects.is_empty() || !links.libraries.is_empty()) && !dirs.contains(&src_dir) {
        dirs.push(src_dir);
    }
    Ok(Own {
        compile,
        copy,
        dirs,
    })
}

/// `path` without the parts `.`.
fn normal(path: &Path) -> PathBuf {
    path.components().collect()
}

/// Whether `path` has a part `..`.
fn has_parent_dir(path: &Path) -> bool {
    path.components()
        .any(|component| component == Component::ParentDir)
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
                Err(FileAccessError::Io { source, .. })
                    if source.kind() == std::io::ErrorKind::NotFound =>
                {
                    false
                }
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

/// The libraries for `linkwith` among the file names `names`: each name
/// `lib<name>.a`, `lib<name>.so` or `lib<name>.dylib`, with its `<name>`, in
/// the order of `names`.
fn libraries(names: &[OsString]) -> Vec<(&str, &OsString)> {
    names
        .iter()
        .filter_map(|file| {
            let stem = file.to_str()?.strip_prefix("lib")?;
            let name = [".a", ".so", ".dylib"]
                .iter()
                .find_map(|extension| stem.strip_suffix(extension))?;
            (!name.is_empty()).then_some((name, file))
        })
        .collect()
}

/// Checks that no two of `dirs`, the library directories of `unit`, each
/// with its package, hold a library with the same name.
fn check_two_libraries(
    inputs: &GraphInputs<'_>,
    unit: &Unit,
    dirs: &[(PathBuf, &PackageName)],
    listed: &mut BTreeMap<PathBuf, Vec<OsString>>,
) -> Result<(), BuildError> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (dir, package) in dirs {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (name, file) in libraries(files_in(dir, listed)?) {
            if seen.insert(name) {
                found
                    .entry(name.to_string())
                    .or_default()
                    .push(format!("{} ({package})", dir.join(file).display()));
            }
        }
    }
    match found.into_iter().find(|(_, libraries)| libraries.len() > 1) {
        Some((name, mut details)) => {
            details.push("Rename one of them.".to_string());
            Err(BuildError::TwoLibraries {
                unit: describe_unit(inputs, unit),
                name,
                details,
            })
        }
        None => Ok(()),
    }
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

/// Whether the checks of the headers in `dir` are made: always before the
/// build, when `output_dirs` is `None`, and otherwise only if `dir` is one
/// of the output directories `output_dirs`.
fn involved(output_dirs: Option<&BTreeSet<PathBuf>>, dir: &Path) -> bool {
    output_dirs.is_none_or(|output_dirs| output_dirs.contains(dir))
}

/// Checks the headers, files that end in `.h`, with the same name in the
/// include directories `dirs` of `unit`, each of the package in `packages`
/// at the same index: two of one package are an error, and two of two
/// packages a warning. With `output_dirs`, only the headers with a name of
/// one in those directories are checked.
fn check_two_headers(
    inputs: &GraphInputs<'_>,
    unit: &Unit,
    dirs: &[PathBuf],
    packages: &[&PackageName],
    output_dirs: Option<&BTreeSet<PathBuf>>,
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
        if found.len() < 2
            || !found
                .iter()
                .any(|(path, _)| involved(output_dirs, &parent(path)))
        {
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
