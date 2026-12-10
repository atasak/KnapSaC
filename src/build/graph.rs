//! The module graph (see "The module graph" in
//! `doc/design/building-and-running.md`): which modules each module and
//! program of a build uses, according to `sac2c -M`, starting at the units
//! that a command needs, and only for what is needed.
//!
//! The results of a package from the index or from Git are kept in a scan
//! entry of the central cache, made for all modules of the package at once.
//! Those of the project, of its path dependencies and of the executables are
//! kept next to the fingerprints in `target/`, and are reused while the
//! file's contents and the build identity stay the same.
//!
//! [`module_graph`] then checks each use: a module must be in the file's own
//! package, in a package that it declares as a direct dependency, or found by
//! `sac2c` through `sac2crc`, and modules must not use each other in a cycle.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::fmt;
use std::path::Path;

use sha2::{Digest, Sha256};
use toml_edit::Document;

use super::fingerprint::{
    fingerprint_path, fingerprint_text, names_of, read_fingerprint, toml_names,
};
use super::{BuildError, BuildIdentity, hex, toml_string};
use crate::cache::keys::PackageKey;
use crate::cache::{Cache, Entry};
use crate::file_access;
use crate::manifest::configuration::{Package, PackagePath};
use crate::manifest::identifiers::{ExecutableName, ModuleName, PackageName};
use crate::manifest::lock_file::{LockFile, PackageKind, Repository};
use crate::output::Output;
use crate::resolution::choice::shortest_chains;
use crate::resolution::modules::BuildPackage;
use crate::sac2c::arguments::Arguments;
use crate::sac2c::command_line::GivenOption;
use crate::sac2c::options::OptionClass;
use crate::sac2c::{FoundModules, Sac2c, Sac2cError, describe, written};

/// A module of a package in the build.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleId {
    /// The package.
    pub package: PackageName,
    /// The module, which the package's library has.
    pub module: ModuleName,
}

impl fmt::Display for ModuleId {
    /// The module as the error for a cycle shows it, such as `Solve (package
    /// matrix)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (package {})", self.module, self.package)
    }
}

/// What a build needs: a module of a package, or an executable of the
/// project.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    /// A module.
    Module(ModuleId),
    /// An executable of the project.
    Executable(ExecutableName),
}

/// A module that a module or program uses.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Used {
    /// A module of a package in the build.
    Module(ModuleId),
    /// A module that `sac2c` finds itself through `sac2crc`, such as one of
    /// the standard library.
    Found(ModuleName),
}

/// The module graph of a build: every module and executable that it needs,
/// with the modules that each uses directly.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleGraph {
    /// The modules.
    pub modules: BTreeMap<ModuleId, BTreeSet<Used>>,
    /// The executables.
    pub executables: BTreeMap<ExecutableName, BTreeSet<Used>>,
    /// What the file of each module and executable links.
    pub links: BTreeMap<Unit, Links>,
}

/// What a file links, according to `sac2c -M`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Links {
    /// The objects: the string of each `#pragma linkobj`, as written, in the
    /// order of the `-M` result.
    pub objects: Vec<String>,
    /// The libraries of `#pragma linkwith`, each without the `-l`, such as
    /// `m`, in the order of the `-M` result.
    pub libraries: Vec<String>,
}

/// The result of `sac2c -M` for a file that it could scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Scanned {
    /// The modules that the file uses.
    pub(super) uses: BTreeSet<ModuleName>,
    /// What it links.
    pub(super) links: Links,
}

/// What [`module_graph`] works on.
#[derive(Debug, Clone, Copy)]
pub struct GraphInputs<'a> {
    /// The project's directory.
    pub project_dir: &'a Path,
    /// The project.
    pub project: &'a Package,
    /// The versions chosen for it.
    pub lock: &'a LockFile,
    /// Every package in `lock`, with its modules, from
    /// [`check_modules`](crate::resolution::modules::check_modules).
    pub packages: &'a BTreeMap<PackageName, BuildPackage>,
    /// The modules that `sac2c` finds itself for the target.
    pub found: &'a FoundModules,
    /// The build identity.
    pub identity: &'a BuildIdentity,
    /// The options of `sac2c` from which `identity` was made, the profile's
    /// first. Those that only change the output are not passed to `-M`.
    pub options: &'a [GivenOption],
    /// The directory of the build, `target/<target>/<profile>/`.
    pub build_dir: &'a Path,
}

/// The units that `knapsac build` needs: every module of the project's
/// library, and every executable of the project.
pub fn project_units(
    project: &Package,
    packages: &BTreeMap<PackageName, BuildPackage>,
) -> Vec<Unit> {
    let modules: Vec<ModuleName> = packages
        .get(&project.name)
        .map(|package| package.modules.keys().cloned().collect())
        .unwrap_or_default();
    let mut units: Vec<Unit> = modules
        .into_iter()
        .map(|module| {
            Unit::Module(ModuleId {
                package: project.name.clone(),
                module,
            })
        })
        .collect();
    units.extend(
        project
            .executables
            .iter()
            .map(|executable| Unit::Executable(executable.name.clone())),
    );
    units
}

/// Makes the module graph of a build, starting at `roots`, and checks it.
///
/// For each unit that is needed, the modules that its file uses, and the
/// objects and libraries that it links, come from
/// `sac2c -t <target> <options> -M <file>`, without the options that only
/// change the output:
///
/// - **for a package from the index or from Git**, from its scan entry,
///   `scan/<package-key>/<commit>/<identity>.toml`, which is made for all
///   modules of the package at once if it does not exist. A module for which
///   `sac2c -M` exits with another exit code than 0 is recorded with its exit
///   code and output, and is [`BuildError::ScanFailed`] only when it is
///   needed;
/// - **otherwise**, from the file next to its fingerprint,
///   `fingerprints/modules/<package>/<Module>.toml` or
///   `fingerprints/bin/<executable>.toml` in `build_dir`, if it was made for
///   the same contents of the file and the same build identity, or else from
///   a new call of `sac2c -M` in `build_dir/work/1/`, which writes the file.
///   A failure is [`BuildError::ScanFailed`] at once.
///
/// When a signal stops `sac2c -M`, the result is [`Sac2cError::Failed`] at
/// once, and no scan entry is made. A module that is used must be in the
/// file's own package, in a package that this package declares as a
/// dependency ([`BuildError::NotDeclared`]), or found by `sac2c`
/// ([`BuildError::NotProvided`]). Modules that use each other in a cycle are
/// [`BuildError::Cycle`].
///
/// # Panics
///
/// If a root is not a module of a package in `inputs.packages`, or not an
/// executable of the project, which would be a bug in KnapSaC.
pub fn module_graph(
    inputs: &GraphInputs<'_>,
    roots: &[Unit],
    sac2c: &Sac2c,
    cache: &Cache,
    output: &Output,
) -> Result<ModuleGraph, BuildError> {
    let mut scanner = Scanner {
        inputs,
        sac2c,
        cache,
        output,
        entries: BTreeMap::new(),
    };
    let chains = shortest_chains(&inputs.project.name, |name| {
        inputs
            .lock
            .packages
            .get(name)
            .map(|package| package.dependencies.iter().cloned().collect())
            .unwrap_or_default()
    });

    let mut graph = ModuleGraph::default();
    let mut queue: VecDeque<Unit> = VecDeque::new();
    let mut seen: BTreeSet<Unit> = BTreeSet::new();
    for root in roots {
        if seen.insert(root.clone()) {
            queue.push_back(root.clone());
        }
    }
    while let Some(unit) = queue.pop_front() {
        let Scanned { uses: names, links } = scanner.scanned(&unit)?;
        graph.links.insert(unit.clone(), links);
        let mut used = BTreeSet::new();
        for name in names {
            let resolved = resolve(inputs, &chains, &unit, &name)?;
            if let Used::Module(id) = &resolved {
                let next = Unit::Module(id.clone());
                if seen.insert(next.clone()) {
                    queue.push_back(next);
                }
            }
            used.insert(resolved);
        }
        match unit {
            Unit::Module(id) => {
                graph.modules.insert(id, used);
            }
            Unit::Executable(name) => {
                graph.executables.insert(name, used);
            }
        }
    }
    if let Some(cycle) = find_cycle(&graph) {
        let details = (0..cycle.len())
            .map(|i| format!("{} uses {}", cycle[i], cycle[(i + 1) % cycle.len()]))
            .collect();
        return Err(BuildError::Cycle { details });
    }
    Ok(graph)
}

/// The package of a unit: the module's, or the project for an executable.
fn unit_package<'a>(inputs: &GraphInputs<'a>, unit: &'a Unit) -> &'a PackageName {
    match unit {
        Unit::Module(id) => &id.package,
        Unit::Executable(_) => &inputs.project.name,
    }
}

/// The package of a unit, with the unit's file relative to the package's
/// directory.
pub(super) fn unit_file<'a>(
    inputs: &GraphInputs<'a>,
    unit: &Unit,
) -> (&'a BuildPackage, &'a PackagePath) {
    let package_name = match unit {
        Unit::Module(id) => &id.package,
        Unit::Executable(_) => &inputs.project.name,
    };
    let package = inputs
        .packages
        .get(package_name)
        .unwrap_or_else(|| panic!("{package_name} is not a package of the build"));
    let file = match unit {
        Unit::Module(id) => package
            .modules
            .get(&id.module)
            .unwrap_or_else(|| panic!("{} is not a module of {}", id.module, id.package)),
        Unit::Executable(name) => {
            &inputs
                .project
                .executables
                .iter()
                .find(|executable| executable.name == *name)
                .unwrap_or_else(|| panic!("{name} is not an executable of the project"))
                .main
        }
    };
    (package, file)
}

/// A unit as the errors name it, such as `module Solve in package matrix` or
/// `executable bench in package matrix`.
pub(super) fn describe_unit(inputs: &GraphInputs<'_>, unit: &Unit) -> String {
    match unit {
        Unit::Module(id) => format!("module {} in package {}", id.module, id.package),
        Unit::Executable(name) => {
            format!("executable {name} in package {}", inputs.project.name)
        }
    }
}

/// Finds the module `name` that `unit` uses.
fn resolve(
    inputs: &GraphInputs<'_>,
    chains: &BTreeMap<PackageName, Vec<String>>,
    unit: &Unit,
    name: &ModuleName,
) -> Result<Used, BuildError> {
    let own = unit_package(inputs, unit);
    let has = |package: &PackageName| {
        inputs
            .packages
            .get(package)
            .is_some_and(|found| found.modules.contains_key(name))
    };
    let id = |package: &PackageName| {
        Used::Module(ModuleId {
            package: package.clone(),
            module: name.clone(),
        })
    };
    if has(own) {
        return Ok(id(own));
    }
    let declared = inputs
        .lock
        .packages
        .get(own)
        .map(|package| &package.dependencies);
    if let Some(dependency) = declared
        .into_iter()
        .flatten()
        .find(|dependency| has(dependency))
    {
        return Ok(id(dependency));
    }
    if inputs.found.find(name).is_some() {
        return Ok(Used::Found(name.clone()));
    }
    if let Some(other) = inputs.packages.keys().find(|package| has(package)) {
        let chain = chains
            .get(other)
            .map_or_else(|| other.to_string(), |chain| chain.join(" → "));
        return Err(BuildError::NotDeclared {
            unit: describe_unit(inputs, unit),
            module: name.clone(),
            package: own.clone(),
            details: vec![
                format!("{name} is in package {other} ({chain})"),
                format!("Add {other} to the [dependencies] of {own}."),
            ],
        });
    }
    let (_, file) = unit_file(inputs, unit);
    Err(BuildError::NotProvided {
        unit: describe_unit(inputs, unit),
        module: name.clone(),
        details: vec![
            file.to_string(),
            format!("No dependency of {own} has a module {name}, and sac2c does not find one."),
        ],
    })
}

/// A cycle of modules in `graph`, if there is one: each module uses the
/// next, and the last uses the first.
fn find_cycle(graph: &ModuleGraph) -> Option<Vec<ModuleId>> {
    /// Visits `id`, with `stack` the modules on the way to it.
    fn visit<'a>(
        graph: &'a ModuleGraph,
        id: &'a ModuleId,
        stack: &mut Vec<&'a ModuleId>,
        done: &mut BTreeSet<&'a ModuleId>,
    ) -> Option<Vec<ModuleId>> {
        stack.push(id);
        for used in graph.modules.get(id).into_iter().flatten() {
            let Used::Module(next) = used else {
                continue;
            };
            if let Some(start) = stack.iter().position(|on_way| *on_way == next) {
                return Some(stack[start..].iter().map(|&id| id.clone()).collect());
            }
            if !done.contains(next)
                && let Some(cycle) = visit(graph, next, stack, done)
            {
                return Some(cycle);
            }
        }
        stack.pop();
        done.insert(id);
        None
    }

    let mut done = BTreeSet::new();
    for id in graph.modules.keys() {
        if !done.contains(id)
            && let Some(cycle) = visit(graph, id, &mut Vec::new(), &mut done)
        {
            return Some(cycle);
        }
    }
    None
}

/// The result of `sac2c -M` for one file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Scan {
    /// It exited with 0: what the file uses and links.
    Done(Scanned),
    /// It exited with another exit code.
    Failed {
        /// The exit code.
        exit_code: i32,
        /// What it wrote on standard output and standard error.
        output: String,
    },
}

/// Finds what units use, and keeps the scan entries that it read.
struct Scanner<'a> {
    inputs: &'a GraphInputs<'a>,
    sac2c: &'a Sac2c,
    cache: &'a Cache,
    output: &'a Output,
    entries: BTreeMap<PackageName, BTreeMap<ModuleName, Scan>>,
}

impl Scanner<'_> {
    /// What the file of `unit` uses and links.
    fn scanned(&mut self, unit: &Unit) -> Result<Scanned, BuildError> {
        if let Unit::Module(id) = unit
            && let Some(PackageKind::Repository(repository)) = self
                .inputs
                .lock
                .packages
                .get(&id.package)
                .map(|package| &package.kind)
        {
            let scan = self.scan_entry(&id.package, repository)?[&id.module].clone();
            return match scan {
                Scan::Done(scanned) => Ok(scanned),
                Scan::Failed { exit_code, output } => {
                    let (package, file) = unit_file(self.inputs, unit);
                    Err(BuildError::ScanFailed {
                        unit: describe_unit(self.inputs, unit),
                        command: describe(&self.arguments(&package.dir.join(file.as_str()))),
                        exit_code,
                        output,
                    })
                }
            };
        }
        self.scan_in_target(unit)
    }

    /// The scan entry of the package `name` from `repository`, which is made
    /// if it does not exist.
    fn scan_entry(
        &mut self,
        name: &PackageName,
        repository: &Repository,
    ) -> Result<&BTreeMap<ModuleName, Scan>, BuildError> {
        if !self.entries.contains_key(name) {
            let package = &self.inputs.packages[name];
            let entry = Entry::scan(
                &PackageKey::new(name, &repository.git),
                &repository.commit,
                &self.inputs.identity.hash(),
            );
            let short = &repository.commit.as_str()[..8];
            let activity = format!("scans {name} {short}…");
            let path = self
                .cache
                .make_entry(&entry, &activity, self.output, |tmp| {
                    let mut scans = BTreeMap::new();
                    for (module, file) in &package.modules {
                        let file = package.dir.join(file.as_str());
                        scans.insert(module.clone(), self.scan(&file, &tmp.cwd)?);
                    }
                    file_access::write(&tmp.entry, scan_entry_text(&scans))?;
                    Ok::<(), BuildError>(())
                })?;
            let text = file_access::read_to_string(&path)?;
            let scans = parse_scan_entry(&text, package).map_err(|problem| {
                BuildError::InvalidScanEntry {
                    path: path.clone(),
                    problem,
                }
            })?;
            self.entries.insert(name.clone(), scans);
        }
        Ok(&self.entries[name])
    }

    /// What the file of `unit`, which is built in `target/`, uses and links:
    /// from the file next to its fingerprint, if it was made for the same
    /// contents and build identity, or else from `sac2c -M`.
    fn scan_in_target(&self, unit: &Unit) -> Result<Scanned, BuildError> {
        let (package, file) = unit_file(self.inputs, unit);
        let path = package.dir.join(file.as_str());
        let source = hex(&Sha256::digest(file_access::read(&path)?));
        let identity = self.inputs.identity.hash();
        let fingerprint = fingerprint_path(self.inputs.build_dir, unit);
        if let Some(scanned) = read_fingerprint(&fingerprint, identity.as_str(), &source) {
            return Ok(scanned);
        }
        let work_dir = self.inputs.build_dir.join("work").join("1");
        match self.scan(&path, &work_dir)? {
            Scan::Done(scanned) => {
                if let Some(parent) = fingerprint.parent() {
                    file_access::create_dir_all(parent)?;
                }
                let text = fingerprint_text(None, identity.as_str(), &source, &scanned);
                file_access::write(&fingerprint, text)?;
                Ok(scanned)
            }
            Scan::Failed { exit_code, output } => Err(BuildError::ScanFailed {
                unit: describe_unit(self.inputs, unit),
                command: describe(&self.arguments(&path)),
                exit_code,
                output,
            }),
        }
    }

    /// The arguments of `sac2c -M` for `file`: `-t <target> <options> -M
    /// <file>`, without the options that only change the output.
    fn arguments(&self, file: &Path) -> Vec<OsString> {
        let options = self
            .inputs
            .options
            .iter()
            .filter(|given| given.option().class != OptionClass::OutputOnly);
        Arguments::new(self.inputs.identity.target())
            .options(options)
            .scan(file)
    }

    /// Runs `sac2c -M` on `file` in the empty directory `work_dir`. A signal
    /// that stops it is [`Sac2cError::Failed`].
    fn scan(&self, file: &Path, work_dir: &Path) -> Result<Scan, BuildError> {
        let arguments = self.arguments(file);
        let result = self.sac2c.run(&arguments, work_dir, self.output)?;
        let output = written(&result);
        match result.status.code() {
            Some(0) => Ok(Scan::Done(parse_scan(
                &result.stdout,
                &self.inputs.found.tree_suffix,
            ))),
            Some(exit_code) => Ok(Scan::Failed { exit_code, output }),
            None => Err(Sac2cError::Failed {
                command: describe(&arguments),
                status: result.status,
                output,
            }
            .into()),
        }
    }
}

/// What the output of `sac2c -M` says: `lib<X>Tree<suffix>` is a use of
/// module `X`, where `<suffix>` is `Tree<variant><ext>`, and
/// `lib<X>Mod<variant><ext>`, the module library, is left out. A line
/// `-l<name>` is a library of `linkwith`, and every other line that is not
/// empty is the string of a `linkobj`. Objects and libraries keep the order
/// of the output.
fn parse_scan(stdout: &[u8], tree_suffix: &str) -> Scanned {
    let module_suffix = format!(
        "Mod{}",
        tree_suffix.strip_prefix("Tree").unwrap_or(tree_suffix)
    );
    let module_of = |line: &str, suffix: &str| {
        let name = line.strip_prefix("lib")?.strip_suffix(suffix)?;
        ModuleName::new(name).ok()
    };
    let mut scanned = Scanned::default();
    for line in stdout.split(|&byte| byte == b'\n') {
        let line = String::from_utf8_lossy(line);
        if line.is_empty() || module_of(&line, &module_suffix).is_some() {
            continue;
        }
        if let Some(module) = module_of(&line, tree_suffix) {
            scanned.uses.insert(module);
        } else if let Some(library) = line.strip_prefix("-l") {
            scanned.links.libraries.push(library.to_string());
        } else {
            scanned.links.objects.push(line.into_owned());
        }
    }
    scanned
}

/// A list of strings as a TOML array.
pub(super) fn toml_strings(strings: &[String]) -> String {
    let strings: Vec<String> = strings.iter().map(|string| toml_string(string)).collect();
    format!("[{}]", strings.join(", "))
}

/// The strings in `value`, an array of strings.
pub(super) fn strings_of(value: &toml_edit::Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|string| Some(string.as_str()?.to_string()))
        .collect()
}

/// The fields `uses`, `objects` and `libraries` of a scan entry's table or
/// of the file next to a fingerprint, as TOML lines.
pub(super) fn scanned_text(scanned: &Scanned) -> String {
    format!(
        "uses = {}\nobjects = {}\nlibraries = {}\n",
        toml_names(&scanned.uses),
        toml_strings(&scanned.links.objects),
        toml_strings(&scanned.links.libraries)
    )
}

/// The text of a scan entry: a table for each module, with `uses`,
/// `objects` and `libraries`, or with `exit-code` and `output` if
/// `sac2c -M` failed.
fn scan_entry_text(scans: &BTreeMap<ModuleName, Scan>) -> String {
    let mut text = String::new();
    for (module, scan) in scans {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&format!("[{module}]\n"));
        match scan {
            Scan::Done(scanned) => text.push_str(&scanned_text(scanned)),
            Scan::Failed { exit_code, output } => {
                text.push_str(&format!("exit-code = {exit_code}\n"));
                text.push_str(&format!("output = {}\n", toml_string(output)));
            }
        }
    }
    text
}

/// Reads a scan entry of `package`, which must have a table for each of its
/// modules, and no other. The error says what is wrong.
fn parse_scan_entry(
    text: &str,
    package: &BuildPackage,
) -> Result<BTreeMap<ModuleName, Scan>, String> {
    let document = Document::parse(text).map_err(|error| error.message().to_string())?;
    let mut scans = BTreeMap::new();
    for (key, item) in document.as_table().iter() {
        let module = ModuleName::new(key)
            .ok()
            .filter(|module| package.modules.contains_key(module))
            .ok_or_else(|| format!("`{key}` is not a module of the package"))?;
        let table = item
            .as_table_like()
            .ok_or_else(|| format!("`{key}` is not a table"))?;
        let field = |name: &str| table.get(name).and_then(|item| item.as_value());
        let scan = match (field("uses"), field("exit-code"), field("output")) {
            (Some(uses), None, None) => Scan::Done(Scanned {
                uses: names_of(uses)
                    .ok_or_else(|| format!("`{key}.uses` is not a list of modules"))?,
                links: Links {
                    objects: field("objects")
                        .and_then(strings_of)
                        .ok_or_else(|| format!("`{key}.objects` is not a list of strings"))?,
                    libraries: field("libraries")
                        .and_then(strings_of)
                        .ok_or_else(|| format!("`{key}.libraries` is not a list of strings"))?,
                },
            }),
            (None, Some(exit_code), Some(output)) => Scan::Failed {
                exit_code: exit_code
                    .as_integer()
                    .and_then(|code| i32::try_from(code).ok())
                    .ok_or_else(|| format!("`{key}.exit-code` is not an exit code"))?,
                output: output
                    .as_str()
                    .ok_or_else(|| format!("`{key}.output` is not a string"))?
                    .to_string(),
            },
            _ => return Err(format!("`{key}` has other fields than a scan")),
        };
        if table.len() != if matches!(scan, Scan::Done(_)) { 3 } else { 2 } {
            return Err(format!("`{key}` has other fields than a scan"));
        }
        scans.insert(module, scan);
    }
    if let Some(missing) = package
        .modules
        .keys()
        .find(|module| !scans.contains_key(*module))
    {
        return Err(format!("it does not have the module {missing}"));
    }
    Ok(scans)
}
