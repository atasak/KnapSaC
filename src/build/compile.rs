//! Compiling the modules of a build (see "Where a module is built" and "The
//! calls of `sac2c`" in `doc/design/building-and-running.md`).
//!
//! [`locations`] decides for each module of the [module graph](ModuleGraph)
//! where it is built, with the build key of each module in the cache, and
//! [`build_in_cache`] builds the modules in the cache that are missing, each
//! in its own build entry, up to `--jobs` calls of `sac2c` at once, a module
//! only after the modules that it uses.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::num::NonZeroUsize;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

use super::BuildError;
use super::graph::{GraphInputs, ModuleGraph, ModuleId, Used, describe};
use crate::cache::keys::{PackageKey, RepoKey, ShortHash};
use crate::cache::{Cache, Entry, Use};
use crate::file_access;
use crate::manifest::identifiers::ModuleName;
use crate::manifest::lock_file::{PackageKind, Repository};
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
    for id in builds.keys() {
        if let Some(repository) = repository(inputs, id) {
            let source = Entry::source(&RepoKey::new(&repository.git), &repository.commit);
            if !sources.contains(&source) {
                cache.record_use(&source, Use::Used)?;
                sources.push(source);
            }
        }
    }
    let dependencies: BTreeMap<&ModuleId, BTreeSet<&ModuleId>> = builds
        .keys()
        .map(|&id| (id, modules_used(graph, id).collect()))
        .collect();
    run_jobs(&dependencies, jobs, |&id| {
        build_module(
            inputs, graph, locations, id, builds[id], sac2c, cache, output,
        )
    })
}

/// Builds the module `id` in its build entry `build`, if the entry does not
/// exist yet, and records its use.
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
) -> Result<(), BuildError> {
    let package = &inputs.packages[&id.package];
    let file = package.dir.join(package.modules[&id.module].as_str());
    let commit = repository(inputs, id).map_or("", |repository| &repository.commit.as_str()[..8]);
    let activity = format!("compiles {} of {} {commit}…", id.module, id.package);
    cache.make_entry(&build.entry, &activity, output, |tmp| {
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
fn dependencies_first(graph: &ModuleGraph) -> Vec<ModuleId> {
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
