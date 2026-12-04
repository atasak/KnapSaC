//! Compiling the modules of a build (see "Where a module is built" and "The
//! calls of `sac2c`" in `doc/design/building-and-running.md`).
//!
//! [`locations`] decides for each module of the [module graph](ModuleGraph)
//! where it is built, with the build key of each module in the cache, and
//! [`build_in_cache`] builds the modules in the cache that are missing, each
//! in its own build entry, up to `--jobs` calls of `sac2c` at once, a module
//! only after the modules that it uses. [`build_all`] builds the modules in
//! the cache and those in `target/`, with the executables, of all builds of
//! a command at once.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::num::NonZeroUsize;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Instant;

use super::BuildError;
use super::fingerprint::{self, Fingerprint};
use super::graph::{
    GraphInputs, ModuleGraph, ModuleId, Unit, Used, describe, describe_unit, fingerprint_path,
    fingerprint_text, stored_fingerprint, unit_file,
};
use crate::cache::keys::{PackageKey, RepoKey, ShortHash};
use crate::cache::{Cache, Entry, Use};
use crate::file_access;
use crate::manifest::identifiers::{ModuleName, PackageName, ProfileName};
use crate::manifest::lock_file::{LockFile, PackageKind, Reference, Repository};
use crate::output::Output;
use crate::sac2c::Sac2c;
use crate::sac2c::options::OptionClass;

/// Where a module is built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// In the central cache, because its package and the packages of all
    /// modules that it uses, directly or indirectly, come from the index or
    /// from Git.
    Cache(CacheBuild),
    /// In the project's `target/`: a module of the project, of a path
    /// dependency, or of a package whose module uses one of theirs.
    Target,
}

/// The build of a module in the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheBuild {
    /// Its build key.
    pub key: ShortHash,
    /// Its build entry, `build/<package-key>/<module>/<build-key>`.
    pub entry: Entry,
    /// The absolute path of the entry, which `-T` and `-L` give to the
    /// modules that use it.
    pub dir: PathBuf,
}

/// Decides for each module of `graph` where it is built: in the cache if
/// its package comes from the index or from Git and every module that it
/// uses directly is built in the cache too, else in `target/`. A module in
/// the cache gets its build key, from the build identity, its package, its
/// name and the build keys of the modules that it uses directly.
pub fn locations(
    inputs: &GraphInputs<'_>,
    graph: &ModuleGraph,
    cache: &Cache,
) -> BTreeMap<ModuleId, Location> {
    let mut locations: BTreeMap<ModuleId, Location> = BTreeMap::new();
    for id in dependencies_first(graph) {
        let location = match repository(inputs, &id) {
            Some(repository) => {
                let mut keys = Vec::new();
                let mut in_cache = true;
                for used in modules_used(graph, &id) {
                    match &locations[used] {
                        Location::Cache(build) => keys.push(&build.key),
                        Location::Target => in_cache = false,
                    }
                }
                if in_cache {
                    let package = PackageKey::new(&id.package, &repository.git);
                    let key = inputs.identity.build_key(
                        &package,
                        &repository.commit,
                        &repository.dir,
                        &id.module,
                        &keys,
                    );
                    let entry = Entry::build(&package, &id.module, &key);
                    let dir = cache.entry_path(&entry);
                    Location::Cache(CacheBuild { key, entry, dir })
                } else {
                    Location::Target
                }
            }
            None => Location::Target,
        };
        locations.insert(id, location);
    }
    locations
}

/// Every module that a module or program with the direct uses `used`
/// uses, directly or indirectly, sorted by the module's name, as the `-T`
/// and `-L` of its call of `sac2c` list their build directories.
pub fn indirect_uses(graph: &ModuleGraph, used: &BTreeSet<Used>) -> Vec<ModuleId> {
    let mut found: BTreeSet<&ModuleId> = BTreeSet::new();
    let mut stack: Vec<&ModuleId> = used
        .iter()
        .filter_map(|used| match used {
            Used::Module(id) => Some(id),
            Used::Found(_) => None,
        })
        .collect();
    while let Some(id) = stack.pop() {
        if found.insert(id) {
            stack.extend(modules_used(graph, id));
        }
    }
    let mut sorted: Vec<ModuleId> = found.into_iter().cloned().collect();
    sorted.sort_by(|a, b| (&a.module, &a.package).cmp(&(&b.module, &b.package)));
    sorted
}

/// Builds every module of `graph` that `locations` puts in the cache and
/// whose build entry does not exist yet, as in "Making an entry" in
/// `doc/design/central-cache.md`, with one call per module:
///
/// ```text
/// sac2c -t <target> <options> -o <cache>/tmp/<entry> -T <dir1> -L <dir1> … <file>
/// ```
///
/// `<options>` are those of the build without the ones that only change the
/// output, and `<dir1>`, … the build entries of every module that it uses,
/// directly or indirectly, sorted by name. The call runs in the empty
/// directory `tmp/<entry>.cwd`. Afterwards, the tree of the module must
/// exist, or the build fails with [`BuildError::NoTree`]. Then `build.toml`,
/// with the inputs of the build key, is written in the entry.
///
/// Up to `jobs` calls run at once, and a module starts only when every
/// module that it uses is built. When a call fails, no new call starts, and
/// the result is [`BuildError::CompileFailed`] with the call and its output,
/// once the running calls have ended. The failed module's entry is not
/// made.
///
/// The use of every build entry is recorded in its `.compiled`, and that of
/// the source entry of each package with a module in the cache in its
/// `.used`, also when the entry already existed.
pub fn build_in_cache(
    inputs: &GraphInputs<'_>,
    graph: &ModuleGraph,
    locations: &BTreeMap<ModuleId, Location>,
    sac2c: &Sac2c,
    cache: &Cache,
    output: &Output,
    jobs: NonZeroUsize,
) -> Result<(), BuildError> {
    let builds: BTreeMap<&ModuleId, &CacheBuild> = locations
        .iter()
        .filter_map(|(id, location)| match location {
            Location::Cache(build) => Some((id, build)),
            Location::Target => None,
        })
        .collect();
    let mut sources: Vec<Entry> = Vec::new();
    record_sources(inputs, locations, cache, &mut sources)?;
    let dependencies: BTreeMap<&ModuleId, BTreeSet<&ModuleId>> = builds
        .keys()
        .map(|&id| (id, modules_used(graph, id).collect()))
        .collect();
    run_jobs(&dependencies, jobs, |&id| {
        build_module(
            inputs, graph, locations, id, builds[id], sac2c, cache, output, "",
        )
    })
}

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
    /// Where each module of the graph is built, from [`locations`].
    pub locations: &'a BTreeMap<ModuleId, Location>,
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
    /// A module in the cache, by the path of its build entry, which several
    /// builds may need.
    Cache(PathBuf),
    /// A module or executable in `target/`, of the build with this index.
    Target(usize, Unit),
}

/// Builds everything that `builds` need: the modules in the cache that are
/// missing, as [`build_in_cache`] does, and the modules and executables in
/// `target/` whose [fingerprint](super::fingerprint::Fingerprint) changed. A module that
/// several builds need with the same build key is built once.
///
/// A unit in `target/` is built in place, in
/// `target/<target>/<profile>/modules/<package>/<Module>/`, or
/// `target/<target>/<profile>/bin/<executable>` for an executable:
///
/// ```text
/// sac2c -t <target> <options> -o <out> -T <dir1> -L <dir1> … <file>
/// ```
///
/// `<options>` include those that only change the output. The call runs in
/// `target/<target>/<profile>/work/<n>/`, which is emptied first, with `<n>`
/// from 1 to `jobs`, one for each call that runs at the same time. Its
/// fingerprint is removed before the call and written after it succeeds,
/// next to the result of `sac2c -M`. What `sac2c` wrote is printed as one
/// block after the call, but only for units in `target/`.
///
/// Each unit that is compiled prints `Compiling <name> (<package>)`, with
/// the target and the profile if there are several builds, and each build
/// prints `Finished` with the time since `start` at which its last unit
/// was done. All builds share `jobs`, and a failure stops all of them, as
/// in [`build_in_cache`].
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

    let job_of = |index: usize, id: &ModuleId| match &builds[index].locations[id] {
        Location::Cache(cached) => Job::Cache(cached.dir.clone()),
        Location::Target => Job::Target(index, Unit::Module(id.clone())),
    };
    let mut in_cache: BTreeMap<PathBuf, (usize, &ModuleId, &CacheBuild)> = BTreeMap::new();
    let mut dependencies: BTreeMap<Job, BTreeSet<Job>> = BTreeMap::new();
    for (index, build) in builds.iter().enumerate() {
        for (id, location) in build.locations {
            if let Location::Cache(cached) = location {
                if in_cache.contains_key(&cached.dir)
                    || is_skipped(build, &Unit::Module(id.clone()))
                {
                    continue;
                }
                in_cache.insert(cached.dir.clone(), (index, id, cached));
                let needs = modules_used(build.graph, id)
                    .map(|used| job_of(index, used))
                    .collect();
                dependencies.insert(Job::Cache(cached.dir.clone()), needs);
            }
        }
        for (unit, fingerprint) in &fingerprints[index] {
            let path = fingerprint_path(build.inputs.build_dir, unit);
            if is_skipped(build, unit)
                || stored_fingerprint(&path).as_deref() == Some(fingerprint.value.as_str())
            {
                continue;
            }
            let needs = modules_of(used_by(build.graph, unit))
                .map(|used| job_of(index, used))
                .collect();
            dependencies.insert(Job::Target(index, unit.clone()), needs);
        }
    }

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
    run_jobs(&dependencies, jobs, |job| {
        let index = match job {
            Job::Cache(dir) => {
                let (index, id, cached) = in_cache[dir];
                let build = &builds[index];
                build_module(
                    &build.inputs,
                    build.graph,
                    build.locations,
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
                let slot = lock(&slots)
                    .pop_first()
                    .expect("no more jobs run at once than there are slots");
                let build = &builds[*index];
                let work_dir = build.inputs.build_dir.join("work").join(slot.to_string());
                let result = build_in_target(
                    build,
                    unit,
                    &fingerprints[*index][unit],
                    &work_dir,
                    sac2c,
                    output,
                    &label(*index),
                );
                lock(&slots).insert(slot);
                result?;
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

/// Locks `mutex`, also after a panic of a job, which [`run_jobs`] passes on.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
    let (file, dirs) = call_inputs(build, unit);
    let (name, package_name) = match unit {
        Unit::Module(id) => (id.module.as_str(), &id.package),
        Unit::Executable(name) => (name.as_str(), &inputs.project.name),
    };
    output.status(
        "Compiling",
        format!(
            "{name} ({}){label}",
            describe_package(inputs.lock, package_name)
        ),
    );
    let used = used_by(build.graph, unit);
    let names: BTreeSet<ModuleName> = used
        .iter()
        .map(|used| match used {
            Used::Module(id) => id.module.clone(),
            Used::Found(name) => name.clone(),
        })
        .collect();
    let identity = inputs.identity.hash();
    let fingerprint_file = fingerprint_path(inputs.build_dir, unit);
    if let Some(parent) = fingerprint_file.parent() {
        file_access::create_dir_all(parent)?;
    }
    let text = |value| fingerprint_text(value, identity.as_str(), &fingerprint.source, &names);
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
    let target = inputs.identity.target();
    let mut arguments = vec![OsString::from("-t"), OsString::from(target.as_str())];
    for given in inputs.options {
        arguments.extend(given.words());
    }
    arguments.push(OsString::from("-o"));
    arguments.push(out.clone().into_os_string());
    for dir in dirs {
        for option in ["-T", "-L"] {
            arguments.push(OsString::from(option));
            arguments.push(dir.clone().into_os_string());
        }
    }
    arguments.push(file.clone().into_os_string());
    let words: Vec<&OsStr> = arguments.iter().map(OsString::as_os_str).collect();
    let result = sac2c.run(&words, work_dir)?;
    let mut said = String::from_utf8_lossy(&result.stdout).into_owned();
    said.push_str(&String::from_utf8_lossy(&result.stderr));
    if !result.status.success() {
        return Err(BuildError::CompileFailed {
            unit: describe_unit(inputs, unit),
            command: describe(&arguments),
            status: result.status,
            output: said,
        });
    }
    if let Unit::Module(id) = unit {
        let tree = out
            .join(&inputs.found.tree_dir)
            .join(format!("lib{}{}", id.module, inputs.found.tree_suffix));
        if !file_access::exists(&tree)? {
            return Err(BuildError::NoTree {
                module: id.module.clone(),
                file,
                tree,
            });
        }
    }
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

/// Builds the module `id` in its build entry `build`, if the entry does not
/// exist yet, and records its use. When it compiles, it prints `Compiling
/// <module> (<package>)<label>`.
#[expect(clippy::too_many_arguments, reason = "the inputs of one call of sac2c")]
fn build_module(
    inputs: &GraphInputs<'_>,
    graph: &ModuleGraph,
    locations: &BTreeMap<ModuleId, Location>,
    id: &ModuleId,
    build: &CacheBuild,
    sac2c: &Sac2c,
    cache: &Cache,
    output: &Output,
    label: &str,
) -> Result<(), BuildError> {
    let package = &inputs.packages[&id.package];
    let file = package.dir.join(package.modules[&id.module].as_str());
    let commit = repository(inputs, id).map_or("", |repository| &repository.commit.as_str()[..8]);
    let activity = format!("compiles {} of {} {commit}…", id.module, id.package);
    cache.make_entry(&build.entry, &activity, output, |tmp| {
        output.status(
            "Compiling",
            format!(
                "{} ({}){label}",
                id.module,
                describe_package(inputs.lock, &id.package)
            ),
        );
        file_access::create_dir_all(&tmp.entry)?;
        let target = inputs.identity.target();
        let mut arguments = vec![OsString::from("-t"), OsString::from(target.as_str())];
        for given in inputs.options {
            if given.option().class != OptionClass::OutputOnly {
                arguments.extend(given.words());
            }
        }
        arguments.push(OsString::from("-o"));
        arguments.push(tmp.entry.clone().into_os_string());
        let used = graph.modules.get(id).cloned().unwrap_or_default();
        for dependency in indirect_uses(graph, &used) {
            let Some(Location::Cache(dependency)) = locations.get(&dependency) else {
                panic!("{dependency} is used by a module in the cache, but is not in it");
            };
            for option in ["-T", "-L"] {
                arguments.push(OsString::from(option));
                arguments.push(dependency.dir.clone().into_os_string());
            }
        }
        arguments.push(file.clone().into_os_string());
        let words: Vec<&OsStr> = arguments.iter().map(OsString::as_os_str).collect();
        let result = sac2c.run(&words, &tmp.cwd)?;
        if !result.status.success() {
            let mut text = String::from_utf8_lossy(&result.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&result.stderr));
            return Err(BuildError::CompileFailed {
                unit: format!("module {} in package {}", id.module, id.package),
                command: describe(&arguments),
                status: result.status,
                output: text,
            });
        }
        let tree = tmp
            .entry
            .join(&inputs.found.tree_dir)
            .join(format!("lib{}{}", id.module, inputs.found.tree_suffix));
        if !file_access::exists(&tree)? {
            return Err(BuildError::NoTree {
                module: id.module.clone(),
                file: file.clone(),
                tree,
            });
        }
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
        Ok(())
    })?;
    cache.record_use(&build.entry, Use::Compiled)?;
    Ok(())
}

/// Runs `job` for every node of `dependencies`, each only after the nodes
/// that it depends on, which `dependencies` gives, are done, and up to
/// `jobs` at once, each in its own thread. When a job fails, no new job
/// starts, and the error of the first failure is returned once the running
/// jobs have ended. Nodes are started in their order when several are
/// ready, so one job at a time runs them in a fixed order.
///
/// A dependency that is not a node of `dependencies` counts as done.
pub(super) fn run_jobs<N, E>(
    dependencies: &BTreeMap<N, BTreeSet<N>>,
    jobs: NonZeroUsize,
    job: impl Fn(&N) -> Result<(), E> + Sync,
) -> Result<(), E>
where
    N: Ord + Sync,
    E: Send,
{
    let mut waiting: BTreeMap<&N, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<&N, Vec<&N>> = BTreeMap::new();
    let mut ready: BTreeSet<&N> = BTreeSet::new();
    for (node, needs) in dependencies {
        let needs: Vec<&N> = needs
            .iter()
            .filter(|need| dependencies.contains_key(*need))
            .collect();
        for &need in &needs {
            dependents.entry(need).or_default().push(node);
        }
        if needs.is_empty() {
            ready.insert(node);
        } else {
            waiting.insert(node, needs.len());
        }
    }
    thread::scope(|scope| {
        let (sender, receiver) = mpsc::channel();
        let mut running = 0;
        let mut failure = None;
        loop {
            while failure.is_none() && running < jobs.get() {
                let Some(node) = ready.pop_first() else {
                    break;
                };
                let sender = sender.clone();
                let job = &job;
                scope.spawn(move || {
                    let result = panic::catch_unwind(AssertUnwindSafe(|| job(node)));
                    // The receiver lives until every job has ended.
                    let _ = sender.send((node, result));
                });
                running += 1;
            }
            if running == 0 {
                break;
            }
            let (node, result) = receiver
                .recv()
                .expect("the loop holds a sender, so the channel stays open");
            running -= 1;
            match result {
                Ok(Ok(())) => {
                    for &dependent in dependents.get(node).into_iter().flatten() {
                        let count = waiting
                            .get_mut(dependent)
                            .expect("a dependent waits for its dependencies");
                        *count -= 1;
                        if *count == 0 {
                            waiting.remove(dependent);
                            ready.insert(dependent);
                        }
                    }
                }
                Ok(Err(error)) => {
                    if failure.is_none() {
                        failure = Some(error);
                    }
                }
                Err(payload) => panic::resume_unwind(payload),
            }
        }
        failure.map_or(Ok(()), Err)
    })
}

/// The package of `id` from the index or from Git, or `None` for the
/// project and a path dependency.
fn repository<'a>(inputs: &GraphInputs<'a>, id: &ModuleId) -> Option<&'a Repository> {
    match &inputs.lock.packages.get(&id.package)?.kind {
        PackageKind::Repository(repository) => Some(repository),
        PackageKind::Project | PackageKind::RelativePath(_) | PackageKind::AbsolutePath(_) => None,
    }
}

/// The modules of packages that the module `id` uses directly.
fn modules_used<'a>(graph: &'a ModuleGraph, id: &ModuleId) -> impl Iterator<Item = &'a ModuleId> {
    graph
        .modules
        .get(id)
        .into_iter()
        .flatten()
        .filter_map(|used| match used {
            Used::Module(id) => Some(id),
            Used::Found(_) => None,
        })
}

/// The modules of `graph`, each after the modules that it uses. The graph
/// has no cycles.
pub(super) fn dependencies_first(graph: &ModuleGraph) -> Vec<ModuleId> {
    /// Adds `id` to `order` after the modules that it uses.
    fn visit<'a>(
        graph: &'a ModuleGraph,
        id: &'a ModuleId,
        done: &mut BTreeSet<&'a ModuleId>,
        order: &mut Vec<ModuleId>,
    ) {
        if !done.insert(id) {
            return;
        }
        for used in modules_used(graph, id) {
            visit(graph, used, done, order);
        }
        order.push(id.clone());
    }

    let mut done = BTreeSet::new();
    let mut order = Vec::new();
    for id in graph.modules.keys() {
        visit(graph, id, &mut done, &mut order);
    }
    order
}
