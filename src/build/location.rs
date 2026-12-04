//! Where each module of a build is built (see "Where a module is built" in
//! `doc/design/building-and-running.md`): [`locations`] decides it for each
//! module of the [module graph](ModuleGraph), with the build key of each
//! module in the cache.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::graph::{GraphInputs, ModuleGraph, ModuleId, Used};
use crate::cache::keys::{PackageKey, ShortHash};
use crate::cache::{Cache, Entry};
use crate::manifest::lock_file::{PackageKind, Repository};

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

/// The package of `id` from the index or from Git, or `None` for the
/// project and a path dependency.
pub(super) fn repository<'a>(inputs: &GraphInputs<'a>, id: &ModuleId) -> Option<&'a Repository> {
    match &inputs.lock.packages.get(&id.package)?.kind {
        PackageKind::Repository(repository) => Some(repository),
        PackageKind::Project | PackageKind::RelativePath(_) | PackageKind::AbsolutePath(_) => None,
    }
}

/// The modules of packages that the module `id` uses directly.
pub(super) fn modules_used<'a>(
    graph: &'a ModuleGraph,
    id: &ModuleId,
) -> impl Iterator<Item = &'a ModuleId> {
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
