//! Compiling the modules of a build (see "The calls of `sac2c`" in
//! `doc/design/building-and-running.md`).
//!
//! [`build_all`] builds the modules in the cache that are missing and those
//! in `target/`, with the executables, of all builds of a command at once,
//! up to `--jobs` calls of `sac2c` at once, a module only after the modules
//! that it uses, each where [`locations`](super::location::locations)
//! says.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use super::BuildError;
use super::c_files::{CFiles, Warning, needs_script_output, unit_c_files};
use super::fingerprint::{
    self, Fingerprint, fingerprint_path, fingerprint_text, stored_fingerprint,
};
use super::graph::{
    GraphInputs, ModuleGraph, ModuleId, Scanned, Unit, Used, describe_unit, unit_file,
};
use super::jobs::{lock, run_jobs};
use super::location::{CacheBuild, Location, indirect_uses, modules_used, repository};
use super::script::{
    Script, TargetScript, run_in_cache, run_in_target, script_dir, script_entry,
    script_fingerprint, script_fingerprint_path,
};
use crate::cache::keys::{PackageKey, RepoKey, ShortHash};
use crate::cache::{Cache, Entry, Use};
use crate::file_access;
use crate::manifest::identifiers::{Commit, ModuleName, PackageName, ProfileName};
use crate::manifest::lock_file::{LockFile, PackageKind, Reference, Repository};
use crate::output::Output;
use crate::sac2c::arguments::Arguments;
use crate::sac2c::options::OptionClass;
use crate::sac2c::{Sac2c, describe, new_work_dir, written};

/// One build of a command: what it builds for one target with one profile
/// (see "Several builds in one command" in
/// `doc/design/building-and-running.md`).
#[derive(Debug, Clone, Copy)]
pub struct Build<'a> {
    /// What its module graph was made from, with its directory
    /// `target/<target>/<profile>/`.
    pub inputs: GraphInputs<'a>,
    /// Its module graph.
    pub graph: &'a ModuleGraph,
    /// Where each module of the graph is built, from
    /// [`locations`](super::location::locations).
    pub locations: &'a BTreeMap<ModuleId, Location>,
    /// The C files and include directories of each unit of the graph, as
    /// found before the build, from [`c_files`](super::c_files::c_files).
    pub c_files: &'a BTreeMap<Unit, CFiles>,
    /// The files in `sac2c`'s include directories, for the units whose C
    /// files are found just before their calls.
    pub headers: &'a BTreeMap<OsString, PathBuf>,
    /// The output directory of the build script of each package that has
    /// one, from [`script_outputs`](super::script::script_outputs).
    pub outputs: &'a BTreeMap<PackageName, PathBuf>,
    /// Its profile, or `None` for no profile.
    pub profile: Option<&'a ProfileName>,
    /// A unit of the graph that is not built, only what it uses: the unit
    /// of `knapsac debug`, which is the graph's only root.
    pub skip: Option<&'a Unit>,
}

impl Build<'_> {
    /// The build as the `Finished` line names it, such as `target seq` or
    /// `target seq, profile release`.
    fn describe(&self) -> String {
        let target = self.inputs.identity.target();
        match self.profile {
            Some(profile) => format!("target {target}, profile {profile}"),
            None => format!("target {target}"),
        }
    }
}

/// A job of [`build_all`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Job {
    /// The build script of a package in `target/`, of the build with this
    /// index.
    Script(usize, PackageName),
    /// The build script of a package in the cache, by the path of its
    /// script entry, which several builds may need.
    ScriptEntry(PathBuf),
    /// A module in the cache, by the path of its build entry, which several
    /// builds may need.
    Cache(PathBuf),
    /// A module or executable in `target/`, of the build with this index.
    Target(usize, Unit),
}

/// Builds everything that `builds` need: the modules in the cache whose
/// build entry does not exist yet, and the modules and executables in
/// `target/` whose [fingerprint](super::fingerprint::Fingerprint) changed or
/// whose output, `bin/<executable>` or the module's tree, is missing. A
/// module that several builds need with the same build key is built once.
///
/// A module in the cache is built as in "Making an entry" in
/// `doc/design/central-cache.md`, with one call for each of its
/// [C files](super::c_files::CFiles), and then its own:
///
/// ```text
/// sac2c -t <target> <options> -Xp -I<inc1> … -cc ccmod -o <cwd>/<path>.o <srcdir>/<path>.c
/// sac2c -t <target> <options> -Xp -I<inc1> … -E <lib1> … -o <cache>/tmp/<entry> -T <dir1> -L <dir1> … <file>
/// ```
///
/// `<options>` are those of the build without the ones that only change the
/// output, `<inc1>`, … the include directories of its C files, `<lib1>`, …
/// its library directories, and `<dir1>`, … the build entries of every module that it uses, directly or
/// indirectly, sorted by name. The calls run in the empty directory
/// `<cwd>`, `tmp/<entry>.cwd`, where the objects stay until the module's
/// own call. An executable's C files get `ccprog` instead of `ccmod`. The C
/// file, the object and the include directories are checked before
/// `sac2c` runs. Afterwards, the tree of the module must
/// exist, or the build fails with [`BuildError::NoTree`]. Then `build.toml`,
/// with the inputs of the build key, is written in the entry. The use of
/// every build entry is recorded in its `.compiled`, and that of the source
/// entry of each package with a module in the cache in its `.used`, also
/// when the entry already existed.
///
/// A unit in `target/` is built in place, in
/// `target/<target>/<profile>/modules/<package>/<Module>/`, or
/// `target/<target>/<profile>/bin/<executable>` for an executable:
///
/// ```text
/// sac2c -t <target> <options> -Xp -I<inc1> … -E <lib1> … -o <out> -T <dir1> -L <dir1> … <file>
/// ```
///
/// `<options>` include those that only change the output. The call runs,
/// after those of its C files, in
/// `target/<target>/<profile>/work/<n>/`, which is emptied first, with `<n>`
/// from 1 to `jobs`, one for each call that runs at the same time. Its
/// fingerprint is removed before the call and written after it succeeds,
/// next to the result of `sac2c -M`. What `sac2c` wrote is printed as one
/// block after the call, but only for units in `target/`.
///
/// Each unit that is compiled prints `Compiling <name> (<package>)`, with
/// the target and the profile if there are several builds, and each build
/// prints `Finished` with the time since `start` at which its last unit
/// was done.
///
/// Up to `jobs` calls run at once, shared by all builds, and a module starts
/// only when every module that it uses is built. When a call fails, no new
/// call starts, and the result is [`BuildError::CompileFailed`] with the
/// call and its output, once the running calls have ended. The failed
/// module's entry or fingerprint is not made.
///
/// The build script of the project or of a path dependency runs first, as one
/// job, when a unit of the graph is in its package and its output is
/// missing: its fingerprint does not match, or its output directory does
/// not exist. It runs in a `work/<n>/` too, unless it has
/// `build-in`. The build script of a package from the index or from Git
/// runs as one job too, into its
/// [script entry](super::script::script_entry), which is made if it does
/// not exist yet, once for every build with the same build identity, and
/// whose use is recorded in its `.compiled`. Every unit
/// waits for the scripts of its own package and of the packages of every
/// module that it uses. The C files of a unit that needs the output of a
/// script are [found again](unit_c_files) just before its calls, with the
/// checks that wait for the scripts' output, and
/// the objects that its package's script made are copied into `<cwd>`
/// instead of compiled. An error there fails that unit.
///
/// The unit of [`Build::skip`] is not built, and gets neither a fingerprint
/// nor a build entry, but the use of its package's source entry is
/// recorded.
pub fn build_all(
    builds: &[Build<'_>],
    sac2c: &Sac2c,
    cache: &Cache,
    output: &Output,
    jobs: NonZeroUsize,
    start: Instant,
) -> Result<(), BuildError> {
    let mut sources = Vec::new();
    for build in builds {
        record_sources(&build.inputs, build.locations, cache, &mut sources)?;
    }
    let mut other = BTreeMap::new();
    let mut fingerprints = Vec::new();
    for build in builds {
        fingerprints.push(fingerprint::fingerprints(
            &build.inputs,
            build.graph,
            build.locations,
            &mut other,
        )?);
    }
    let Jobs {
        dependencies,
        scripts,
        entry_scripts,
        in_cache,
    } = job_graph(builds, &fingerprints, sac2c, cache, &mut other)?;

    let label = |index: usize| {
        if builds.len() == 1 {
            return String::new();
        }
        let build = &builds[index];
        let target = build.inputs.identity.target();
        match build.profile {
            Some(profile) => format!(" [{target}, {profile}]"),
            None => format!(" [{target}]"),
        }
    };
    let slots = Mutex::new((1..=jobs.get()).collect::<BTreeSet<usize>>());
    let ends: Mutex<Vec<Option<Instant>>> = Mutex::new(vec![None; builds.len()]);
    let in_slot = |index: usize, run: &dyn Fn(&Path) -> Result<(), BuildError>| {
        let slot = lock(&slots)
            .pop_first()
            .expect("no more jobs run at once than there are slots");
        let work_dir = builds[index]
            .inputs
            .build_dir
            .join("work")
            .join(slot.to_string());
        let result = run(&work_dir);
        lock(&slots).insert(slot);
        result
    };
    run_jobs(&dependencies, jobs, |job| {
        let index = match job {
            Job::Script(index, name) => {
                let script = &scripts[&(*index, name.clone())];
                let title = format!(
                    "{} ({}){}",
                    describe_package(builds[*index].inputs.lock, name),
                    script.script.build,
                    label(*index)
                );
                in_slot(*index, &|work_dir| {
                    run_in_target(script, work_dir, &title, output)
                })?;
                *index
            }
            Job::ScriptEntry(path) => {
                let (index, cached) = &entry_scripts[path];
                let script = &cached.script;
                let title = format!(
                    "{} ({}){}",
                    describe_package(builds[*index].inputs.lock, &script.package.package.name),
                    script.build,
                    label(*index)
                );
                run_in_cache(script, &cached.entry, cached.commit, cache, &title, output)?;
                *index
            }
            Job::Cache(dir) => {
                let (index, id, cached) = in_cache[dir];
                build_module(
                    &builds[index],
                    id,
                    cached,
                    sac2c,
                    cache,
                    output,
                    &label(index),
                )?;
                index
            }
            Job::Target(index, unit) => {
                in_slot(*index, &|work_dir| {
                    build_in_target(
                        &builds[*index],
                        unit,
                        &fingerprints[*index][unit],
                        work_dir,
                        sac2c,
                        output,
                        &label(*index),
                    )
                })?;
                *index
            }
        };
        lock(&ends)[index] = Some(Instant::now());
        Ok::<(), BuildError>(())
    })?;
    let ends = lock(&ends);
    for (build, end) in builds.iter().zip(ends.iter()) {
        let end = end.unwrap_or_else(Instant::now);
        output.status(
            "Finished",
            format!(
                "{} in {:.1}s",
                build.describe(),
                end.duration_since(start).as_secs_f64()
            ),
        );
    }
    Ok(())
}

/// The jobs of [`build_all`], and what each of them builds.
struct Jobs<'a> {
    /// Each job, with the jobs that must be done before it starts.
    dependencies: BTreeMap<Job, BTreeSet<Job>>,
    /// The build script of each [`Job::Script`], by its build and package.
    scripts: BTreeMap<(usize, PackageName), TargetScript<'a>>,
    /// The build script of each [`Job::ScriptEntry`], with the first build
    /// that needs it.
    entry_scripts: BTreeMap<PathBuf, (usize, CacheScript<'a>)>,
    /// The module of each [`Job::Cache`], with the first build that needs
    /// it, and its build entry.
    in_cache: BTreeMap<PathBuf, (usize, &'a ModuleId, &'a CacheBuild)>,
}

/// The jobs that `builds` need, as [`build_all`] describes, with the
/// `fingerprints` of the units of each build. `other` holds the SHA-256 of
/// the other files of each package, as in
/// [`fingerprints`](fingerprint::fingerprints).
fn job_graph<'a>(
    builds: &[Build<'a>],
    fingerprints: &[BTreeMap<Unit, Fingerprint>],
    sac2c: &Sac2c,
    cache: &Cache,
    other: &mut BTreeMap<PackageName, [u8; 32]>,
) -> Result<Jobs<'a>, BuildError> {
    let job_of = |index: usize, id: &ModuleId| match &builds[index].locations[id] {
        Location::Cache(cached) => Job::Cache(cached.dir.clone()),
        Location::Target => Job::Target(index, Unit::Module(id.clone())),
    };
    let mut in_cache: BTreeMap<PathBuf, (usize, &ModuleId, &CacheBuild)> = BTreeMap::new();
    let mut dependencies: BTreeMap<Job, BTreeSet<Job>> = BTreeMap::new();
    let mut scripts: BTreeMap<(usize, PackageName), TargetScript<'_>> = BTreeMap::new();
    let mut entry_scripts: BTreeMap<PathBuf, (usize, CacheScript<'_>)> = BTreeMap::new();
    let mut entry_of: BTreeMap<(usize, PackageName), PathBuf> = BTreeMap::new();
    for (index, build) in builds.iter().enumerate() {
        let (in_target, in_cache) = scripts_to_run(build, sac2c, other)?;
        for script in in_target {
            let name = script.script.package.package.name.clone();
            dependencies.insert(Job::Script(index, name.clone()), BTreeSet::new());
            scripts.insert((index, name), script);
        }
        for script in in_cache {
            let name = script.script.package.package.name.clone();
            let path = cache.entry_path(&script.entry);
            entry_of.insert((index, name), path.clone());
            dependencies.insert(Job::ScriptEntry(path.clone()), BTreeSet::new());
            entry_scripts.entry(path).or_insert((index, script));
        }
    }
    // A unit waits for the scripts that it needs. A script that is not a
    // job counts as done.
    let after_scripts = |index: usize, unit: &Unit, mut needs: BTreeSet<Job>| {
        needs.extend(
            script_packages(&builds[index], unit)
                .into_iter()
                .map(|package| match entry_of.get(&(index, package.clone())) {
                    Some(path) => Job::ScriptEntry(path.clone()),
                    None => Job::Script(index, package),
                }),
        );
        needs
    };
    for (index, build) in builds.iter().enumerate() {
        for (id, location) in build.locations {
            if let Location::Cache(cached) = location {
                let unit = Unit::Module(id.clone());
                if in_cache.contains_key(&cached.dir) || is_skipped(build, &unit) {
                    continue;
                }
                in_cache.insert(cached.dir.clone(), (index, id, cached));
                let needs = modules_used(build.graph, id)
                    .map(|used| job_of(index, used))
                    .collect();
                dependencies.insert(
                    Job::Cache(cached.dir.clone()),
                    after_scripts(index, &unit, needs),
                );
            }
        }
        for (unit, fingerprint) in &fingerprints[index] {
            let path = fingerprint_path(build.inputs.build_dir, unit);
            if is_skipped(build, unit)
                || (stored_fingerprint(&path).as_deref() == Some(fingerprint.value.as_str())
                    && file_access::exists(&unit_output(&build.inputs, unit))?)
            {
                continue;
            }
            let needs = modules_of(used_by(build.graph, unit))
                .map(|used| job_of(index, used))
                .collect();
            dependencies.insert(
                Job::Target(index, unit.clone()),
                after_scripts(index, unit, needs),
            );
        }
    }
    Ok(Jobs {
        dependencies,
        scripts,
        entry_scripts,
        in_cache,
    })
}

/// The packages whose build scripts `unit` of `build` needs: its own
/// package, and that of every module that it uses, directly or indirectly.
fn script_packages(build: &Build<'_>, unit: &Unit) -> BTreeSet<PackageName> {
    let own = match unit {
        Unit::Module(id) => id.package.clone(),
        Unit::Executable(_) => build.inputs.project.name.clone(),
    };
    let mut packages: BTreeSet<PackageName> =
        indirect_uses(build.graph, used_by(build.graph, unit))
            .into_iter()
            .map(|id| id.package)
            .collect();
    packages.insert(own);
    packages
}

/// The build script of a package from the index or from Git, which
/// [`run_in_cache`] runs.
struct CacheScript<'a> {
    /// The script.
    script: Script<'a>,
    /// Its script entry.
    entry: Entry,
    /// The commit of its package.
    commit: &'a Commit,
}

/// The build scripts of `build` whose output is needed, because a unit of
/// the graph is in the package: first those of the project and its path
/// dependencies that run in `target/`, because the script's
/// [fingerprint](script_fingerprint) does not match or its output directory
/// does not exist, and then every one of a package from the index or from
/// Git, whose script entry is made if it does not exist, and whose use is
/// recorded. `other` keeps the SHA-256 of the
/// [other files](fingerprint::other_files) of each package, as in
/// [`fingerprint::fingerprints`].
fn scripts_to_run<'a>(
    build: &Build<'a>,
    sac2c: &Sac2c,
    other: &mut BTreeMap<PackageName, [u8; 32]>,
) -> Result<(Vec<TargetScript<'a>>, Vec<CacheScript<'a>>), BuildError> {
    let inputs = build.inputs;
    let mut needed: BTreeSet<&PackageName> =
        build.graph.modules.keys().map(|id| &id.package).collect();
    if !build.graph.executables.is_empty() {
        needed.insert(&inputs.project.name);
    }
    let options = inputs
        .options
        .iter()
        .filter(|given| given.option().class != OptionClass::OutputOnly);
    let mut compile_c = vec![sac2c.path().as_os_str().to_os_string()];
    compile_c.extend(
        Arguments::new(inputs.identity.target())
            .options(options)
            .words(),
    );
    let mut scripts = Vec::new();
    let mut in_cache = Vec::new();
    for name in needed {
        let package = &inputs.packages[name];
        let Some(build_path) = &package.package.build else {
            continue;
        };
        let script = Script {
            package,
            build: build_path,
            target: inputs.identity.target(),
            compile_c: compile_c.clone(),
        };
        if let Some(PackageKind::Repository(repository)) =
            inputs.lock.packages.get(name).map(|package| &package.kind)
        {
            let entry = script_entry(&inputs, name)
                .expect("a package from a repository with a build script has a script entry");
            in_cache.push(CacheScript {
                script,
                entry,
                commit: &repository.commit,
            });
            continue;
        }
        let others = match other.get(name) {
            Some(hash) => *hash,
            None => {
                let hash = fingerprint::other_files(package)?;
                other.insert(name.clone(), hash);
                hash
            }
        };
        let value = script_fingerprint(&inputs.identity.inputs(), &others);
        let path = script_fingerprint_path(inputs.build_dir, name);
        if stored_fingerprint(&path).as_deref() == Some(value.as_str())
            && file_access::exists(&script_dir(inputs.build_dir, name))?
        {
            continue;
        }
        scripts.push(TargetScript {
            script,
            build_dir: inputs.build_dir,
            fingerprint: value,
            others,
        });
    }
    Ok((scripts, in_cache))
}

/// Whether `unit` is the unit that `build` does not build.
fn is_skipped(build: &Build<'_>, unit: &Unit) -> bool {
    build.skip == Some(unit)
}

/// The file of the module or executable `unit` of `build`, and the build
/// directories of every module that it uses, directly or indirectly, in
/// the order in which its call of `sac2c` passes them with `-T` and `-L`.
/// Every module that it uses must be built in the cache or in `target/`.
pub fn call_inputs(build: &Build<'_>, unit: &Unit) -> (PathBuf, Vec<PathBuf>) {
    let inputs = &build.inputs;
    let (package, file) = unit_file(inputs, unit);
    let dirs = indirect_uses(build.graph, used_by(build.graph, unit))
        .into_iter()
        .map(|dependency| match &build.locations[&dependency] {
            Location::Cache(cached) => cached.dir.clone(),
            Location::Target => module_dir(inputs.build_dir, &dependency),
        })
        .collect();
    (package.dir.join(file.as_str()), dirs)
}

/// The modules that `unit` uses directly, with those that `sac2c` finds
/// itself.
fn used_by<'a>(graph: &'a ModuleGraph, unit: &Unit) -> &'a BTreeSet<Used> {
    static NONE: BTreeSet<Used> = BTreeSet::new();
    match unit {
        Unit::Module(id) => graph.modules.get(id),
        Unit::Executable(name) => graph.executables.get(name),
    }
    .unwrap_or(&NONE)
}

/// The modules of packages in `used`.
fn modules_of(used: &BTreeSet<Used>) -> impl Iterator<Item = &ModuleId> {
    used.iter().filter_map(|used| match used {
        Used::Module(id) => Some(id),
        Used::Found(_) => None,
    })
}

/// The directory `target/<target>/<profile>/modules/<package>/<Module>/` of
/// a module built in the build's directory `build_dir`.
fn module_dir(build_dir: &Path, id: &ModuleId) -> PathBuf {
    build_dir
        .join("modules")
        .join(id.package.as_str())
        .join(id.module.as_str())
}

/// The tree of the module `module` that `sac2c` writes with `-o <out>`.
fn tree_of(inputs: &GraphInputs<'_>, out: &Path, module: &ModuleName) -> PathBuf {
    out.join(&inputs.found.tree_dir)
        .join(format!("lib{module}{}", inputs.found.tree_suffix))
}

/// What building the unit `unit` in `target/` makes: the tree of a module,
/// or `bin/<executable>`.
fn unit_output(inputs: &GraphInputs<'_>, unit: &Unit) -> PathBuf {
    match unit {
        Unit::Module(id) => tree_of(inputs, &module_dir(inputs.build_dir, id), &id.module),
        Unit::Executable(name) => inputs.build_dir.join("bin").join(name.as_str()),
    }
}

/// A package as the `Compiling` lines name it: `fft 0.3.2` with its version,
/// `utils, ../utils` with its path, or only its name.
fn describe_package(lock: &LockFile, name: &PackageName) -> String {
    match lock.packages.get(name).map(|package| &package.kind) {
        Some(PackageKind::RelativePath(path) | PackageKind::AbsolutePath(path)) => {
            format!("{name}, {path}")
        }
        Some(PackageKind::Repository(Repository {
            reference: Reference::Version { version, .. },
            ..
        })) => format!("{name} {version}"),
        _ => name.to_string(),
    }
}

/// Builds the module or executable `unit` of `build` in `target/`, in the
/// working directory `work_dir`, with its fingerprint, as [`build_all`]
/// describes.
fn build_in_target(
    build: &Build<'_>,
    unit: &Unit,
    fingerprint: &Fingerprint,
    work_dir: &Path,
    sac2c: &Sac2c,
    output: &Output,
    label: &str,
) -> Result<(), BuildError> {
    let inputs = &build.inputs;
    compiling(output, build, unit, label);
    let c_files = c_files_for(build, unit)?;
    print_warnings(output, &c_files);
    let used = used_by(build.graph, unit);
    let scanned = Scanned {
        uses: used
            .iter()
            .map(|used| match used {
                Used::Module(id) => id.module.clone(),
                Used::Found(name) => name.clone(),
            })
            .collect(),
        links: build.graph.links.get(unit).cloned().unwrap_or_default(),
    };
    let identity = inputs.identity.hash();
    let fingerprint_file = fingerprint_path(inputs.build_dir, unit);
    if let Some(parent) = fingerprint_file.parent() {
        file_access::create_dir_all(parent)?;
    }
    let text = |value| fingerprint_text(value, identity.as_str(), &fingerprint.source, &scanned);
    file_access::write(&fingerprint_file, text(None))?;

    let out = match unit {
        Unit::Module(id) => {
            let out = module_dir(inputs.build_dir, id);
            file_access::create_dir_all(&out)?;
            out
        }
        Unit::Executable(name) => {
            let bin = inputs.build_dir.join("bin");
            file_access::create_dir_all(&bin)?;
            bin.join(name.as_str())
        }
    };
    let base = Arguments::new(inputs.identity.target()).options(inputs.options);
    let said = compile(sac2c, build, unit, &c_files, base, &out, work_dir, output)?;
    if !said.is_empty() {
        output.block(&said);
    }
    file_access::write(&fingerprint_file, text(Some(&fingerprint.value)))?;
    Ok(())
}

/// Records the use of the source entry of each package with a module in the
/// cache in `locations`, in its `.used`, once for each entry in `recorded`.
fn record_sources(
    inputs: &GraphInputs<'_>,
    locations: &BTreeMap<ModuleId, Location>,
    cache: &Cache,
    recorded: &mut Vec<Entry>,
) -> Result<(), BuildError> {
    for (id, location) in locations {
        if let (Location::Cache(_), Some(repository)) = (location, repository(inputs, id)) {
            let source = Entry::source(&RepoKey::new(&repository.git), &repository.commit);
            if !recorded.contains(&source) {
                cache.record_use(&source, Use::Used)?;
                recorded.push(source);
            }
        }
    }
    Ok(())
}

/// Builds the module `id` of `build` in its build entry `cached`, if the
/// entry does not exist yet, and records its use. When it compiles, it
/// prints `Compiling <module> (<package>)<label>`.
fn build_module(
    build: &Build<'_>,
    id: &ModuleId,
    cached: &CacheBuild,
    sac2c: &Sac2c,
    cache: &Cache,
    output: &Output,
    label: &str,
) -> Result<(), BuildError> {
    let Build {
        inputs,
        graph,
        locations,
        ..
    } = build;
    let unit = Unit::Module(id.clone());
    let commit = repository(inputs, id).map_or("", |repository| &repository.commit.as_str()[..8]);
    let activity = format!("compiles {} of {} {commit}…", id.module, id.package);
    cache.make_entry(&cached.entry, &activity, output, |tmp| {
        compiling(output, build, &unit, label);
        let c_files = c_files_for(build, &unit)?;
        print_warnings(output, &c_files);
        file_access::create_dir_all(&tmp.entry)?;
        let options = inputs
            .options
            .iter()
            .filter(|given| given.option().class != OptionClass::OutputOnly);
        let base = Arguments::new(inputs.identity.target()).options(options);
        compile(
            sac2c, build, &unit, &c_files, base, &tmp.entry, &tmp.cwd, output,
        )?;
        let repository = repository(inputs, id).expect("a module in the cache has a repository");
        let uses: Vec<(&ModuleName, &ShortHash)> = modules_used(graph, id)
            .map(|used| match locations.get(used) {
                Some(Location::Cache(dependency)) => (&used.module, &dependency.key),
                _ => panic!("{used} is used by a module in the cache, but is not in it"),
            })
            .collect();
        let text = inputs.identity.build_toml(
            &PackageKey::new(&id.package, &repository.git),
            &repository.commit,
            &repository.dir,
            &id.module,
            inputs.options,
            &uses,
        );
        file_access::write(&tmp.entry.join("build.toml"), &text)?;
        Ok::<(), BuildError>(())
    })?;
    cache.record_use(&cached.entry, Use::Compiled)?;
    Ok(())
}

/// Prints `Compiling <name> (<package>)<label>` for `unit` of `build`,
/// before its call.
fn compiling(output: &Output, build: &Build<'_>, unit: &Unit, label: &str) {
    let inputs = &build.inputs;
    let (name, package) = match unit {
        Unit::Module(id) => (id.module.as_str(), &id.package),
        Unit::Executable(name) => (name.as_str(), &inputs.project.name),
    };
    output.status(
        "Compiling",
        format!("{name} ({}){label}", describe_package(inputs.lock, package)),
    );
}

/// The C files of `unit` of `build`: those found before the build, or,
/// for a unit that needs the output of a build script, those
/// [found now](unit_c_files), once the scripts have run, with the warnings
/// found before the build that are not found again now.
pub(crate) fn c_files_for<'a>(
    build: &Build<'a>,
    unit: &Unit,
) -> Result<Cow<'a, CFiles>, BuildError> {
    let found = &build.c_files[unit];
    if !needs_script_output(&build.inputs, build.graph, unit) {
        return Ok(Cow::Borrowed(found));
    }
    let mut now = unit_c_files(
        &build.inputs,
        build.graph,
        unit,
        build.headers,
        build.outputs,
    )?;
    // A warning found again now names the same header, with the one in the
    // output among its details.
    let mut warnings: Vec<Warning> = found
        .warnings
        .iter()
        .filter(|warning| {
            !now.warnings
                .iter()
                .any(|again| again.message == warning.message)
        })
        .cloned()
        .collect();
    warnings.append(&mut now.warnings);
    now.warnings = warnings;
    Ok(Cow::Owned(now))
}

/// Prints the warnings of `c_files`, before the call of their unit.
pub(crate) fn print_warnings(output: &Output, c_files: &CFiles) {
    for warning in &c_files.warnings {
        let details: Vec<&str> = warning.details.iter().map(String::as_str).collect();
        output.warning(&warning.message, &details);
    }
}

/// Prepares the call of `sac2c` on `unit`, `description`, in `dir`, and
/// returns what `sac2c` wrote: checks the include and library directories
/// of `c_files`, and compiles each of its C files into its object in `dir`,
/// with the arguments of `base`, which give the target and the options:
///
/// ```text
/// sac2c -t <target> <options> -Xp -I<inc1> … -cc ccmod -o <dir>/<path>.o <srcdir>/<path>.c
/// ```
///
/// `ccprog` instead of `ccmod` for an executable. The directories of
/// `<path>` are created in `dir` first, and the C file and the object are
/// checked before `sac2c` runs. A call that fails is
/// [`BuildError::CompileFailed`]. Before the C files, each object of
/// `c_files` that a build script made is copied into `dir`, as
/// `<dir>/<path>.o`, after checking both paths; a symbolic link in the
/// output is followed, so the copy is a regular file.
pub(crate) fn compile_c_files(
    sac2c: &Sac2c,
    base: &Arguments,
    c_files: &CFiles,
    unit: &Unit,
    description: &str,
    dir: &Path,
    output: &Output,
) -> Result<String, BuildError> {
    for dir in c_files.include_dirs.iter().chain(&c_files.library_dirs) {
        file_access::check_path(dir)?;
    }
    let command = match unit {
        Unit::Module(_) => "ccmod",
        Unit::Executable(_) => "ccprog",
    };
    for copied in &c_files.copy {
        let object = dir.join(&copied.object);
        file_access::check_path(&copied.source)?;
        file_access::check_path(&object)?;
        if let Some(parent) = object.parent() {
            file_access::create_dir_all(parent)?;
        }
        file_access::copy(&copied.source, &object)?;
    }
    let mut said = String::new();
    for c_file in &c_files.compile {
        let object = dir.join(&c_file.object);
        file_access::check_path(&c_file.source)?;
        file_access::check_path(&object)?;
        if let Some(parent) = object.parent() {
            file_access::create_dir_all(parent)?;
        }
        let arguments = base.clone().include_dirs(&c_files.include_dirs).c_file(
            command,
            &object,
            &c_file.source,
        );
        let result = sac2c.run_there(&arguments, dir, output)?;
        let text = written(&result);
        if !result.status.success() {
            return Err(BuildError::CompileFailed {
                unit: description.to_string(),
                command: describe(&arguments),
                status: result.status,
                output: text,
            });
        }
        said.push_str(&text);
    }
    Ok(said)
}

/// Compiles `unit` of `build` with `-o <out>`, in the new empty directory
/// `work_dir`, which is removed afterwards, and returns what `sac2c` wrote.
/// Its [C files](compile_c_files), `c_files`, are compiled first, in the
/// same directory. `base` gives the target and the options. A call that
/// fails is [`BuildError::CompileFailed`], and one that does not make the
/// tree of a module is [`BuildError::NoTree`].
#[expect(
    clippy::too_many_arguments,
    reason = "the unit, its C files, and where its call runs and writes"
)]
fn compile(
    sac2c: &Sac2c,
    build: &Build<'_>,
    unit: &Unit,
    c_files: &CFiles,
    base: Arguments,
    out: &Path,
    work_dir: &Path,
    output: &Output,
) -> Result<String, BuildError> {
    new_work_dir(work_dir)?;
    let result = compile_in(sac2c, build, unit, c_files, base, out, work_dir, output);
    let removed = file_access::remove_dir_all(work_dir);
    let said = result?;
    removed?;
    Ok(said)
}

/// [`compile`] in `work_dir`, which exists.
#[expect(clippy::too_many_arguments, reason = "the arguments of `compile`")]
fn compile_in(
    sac2c: &Sac2c,
    build: &Build<'_>,
    unit: &Unit,
    c_files: &CFiles,
    base: Arguments,
    out: &Path,
    work_dir: &Path,
    output: &Output,
) -> Result<String, BuildError> {
    let inputs = &build.inputs;
    let description = describe_unit(inputs, unit);
    let mut said = compile_c_files(sac2c, &base, c_files, unit, &description, work_dir, output)?;
    let (file, dirs) = call_inputs(build, unit);
    let arguments = base
        .include_dirs(&c_files.include_dirs)
        .library_dirs(&c_files.library_dirs)
        .output(out)
        .uses(&dirs)
        .file(&file);
    let result = sac2c.run_there(&arguments, work_dir, output)?;
    let text = written(&result);
    if !result.status.success() {
        return Err(BuildError::CompileFailed {
            unit: description,
            command: describe(&arguments),
            status: result.status,
            output: text,
        });
    }
    said.push_str(&text);
    if let Unit::Module(id) = unit {
        let tree = tree_of(inputs, out, &id.module);
        if !file_access::exists(&tree)? {
            let (package, file) = unit_file(inputs, unit);
            return Err(BuildError::NoTree {
                module: id.module.clone(),
                file: package.dir.join(file.as_str()),
                tree,
                output: said,
            });
        }
    }
    Ok(said)
}
