//! `knapsac build` (see "`knapsac build`" in
//! `doc/design/building-and-running.md`), which builds every module of the
//! project's library and every executable, with what they need.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::debug::{UnitName, choose_unit};
use super::run::choose_executable;
use crate::build::c_files::{CFiles, c_files};
use crate::build::compile::{Build, build_all, c_files_for, call_inputs};
use crate::build::graph::{
    GraphInputs, ModuleGraph, ModuleId, Unit, describe_unit, module_graph, project_units,
};
use crate::build::location::{Location, indirect_uses, locations};
use crate::build::script::{script_entry, script_outputs};
use crate::build::{BuildError, BuildIdentity, check_project_dir};
use crate::cache::{Cache, Entry};
use crate::git::Git;
use crate::index::PackageIndex;
use crate::manifest::configuration::Package;
use crate::manifest::identifiers::{ExecutableName, PackageName, ProfileName};
use crate::manifest::lock_file::LockFile;
use crate::output::Output;
use crate::project::{ProjectLock, read_project};
use crate::resolution::locking::lock_versions;
use crate::resolution::modules::{BuildPackage, check_found_modules, check_modules};
use crate::sac2c::command_line::{CommandKind, GivenOption, release_warning};
use crate::sac2c::found::sac2c_headers;
use crate::sac2c::profile::{ProfileChoice, build_options, choose_profile};
use crate::sac2c::{FoundModules, Sac2c, Target};

/// What `knapsac build` is given, from the command line, the settings and
/// the environment.
#[derive(Debug, Clone, Copy)]
pub struct BuildRequest<'a> {
    /// The project's directory.
    pub project_dir: &'a Path,
    /// The location of the central cache.
    pub cache_root: &'a Path,
    /// The package index, which is only read if versions are chosen for a
    /// package from it, or if the locked version of one is not in the cache.
    pub index: &'a PackageIndex,
    /// The `sac2c` to run.
    pub sac2c: &'a Sac2c,
    /// The targets, at least one, from
    /// [`choose_targets`](crate::sac2c::command_line::choose_targets).
    pub targets: &'a [Target],
    /// `--profile`, if it is given.
    pub profile: Option<&'a ProfileChoice>,
    /// The options of `sac2c` on the command line, checked.
    pub options: &'a [GivenOption],
    /// `--debug`, which allows the debug options of `sac2c` in a profile.
    pub debug: bool,
    /// The number of calls of `sac2c` at once, from `--jobs` or the
    /// settings.
    pub jobs: NonZeroUsize,
    /// `--locked`: fail instead of changing the lock file.
    pub locked: bool,
}

/// One build of the command: a target and a profile, with what its module
/// graph is made from.
struct Planned {
    target: usize,
    profile: Option<ProfileName>,
    options: Vec<GivenOption>,
    identity: BuildIdentity,
    build_dir: PathBuf,
    roots: Vec<Unit>,
}

/// `knapsac build` of the project in `request.project_dir`.
///
/// It checks the project's directory, takes the
/// [project lock](crate::project::ProjectLock), reads the project, asks
/// `sac2c -V` for its version and warns once for another release, opens the
/// cache with its shared lock, and checks the lock file, which it changes
/// only if it no longer fits, unless `locked`. Then it makes one build for
/// each target and each profile that the library and the executables get,
/// each with its own module graph and its directory
/// `target/<target>/<profile>/`, and builds them all with
/// [`build_all`]. Every check comes before anything is compiled. Both locks
/// are held until it ends. The calls of `sac2c` that ask about itself run in
/// `target/<target>/<profile>/work/1/` of the first build, so that they
/// leave no directory of a build that the command does not make.
pub fn build(request: &BuildRequest<'_>, output: &Output) -> Result<(), crate::Error> {
    build_units(request, Roots::All, output)?;
    Ok(())
}

/// What a command builds.
#[derive(Debug, Clone, Copy)]
pub(super) enum Roots<'a> {
    /// The project's library and every executable, for `knapsac build`.
    All,
    /// The project's library and one executable, for `knapsac run`: the one
    /// with this name, or the project's only one (see [`choose_executable`]).
    One(Option<&'a ExecutableName>),
    /// Only what one unit uses, for `knapsac debug`: the unit with this
    /// name, or the project's only executable (see [`choose_unit`]).
    Debug(Option<&'a UnitName>),
}

/// What [`build_units`] leaves to its command: the program of
/// [`Roots::One`], the unit of [`Roots::Debug`], and both locks, which are
/// still held. Dropping it releases `cache.lock` first, and then
/// `target/build.lock`.
pub(super) struct Built {
    /// The program, for [`Roots::One`].
    pub(super) program: Option<Program>,
    /// The unit, for [`Roots::Debug`].
    pub(super) debug: Option<DebugUnit>,
    /// The cache, with its shared lock.
    pub(super) cache: Cache,
    /// The project lock.
    pub(super) project_lock: ProjectLock,
}

/// The unit of [`Roots::Debug`], once everything that it uses is built.
pub(super) struct DebugUnit {
    /// The unit.
    pub(super) unit: Unit,
    /// Its file.
    pub(super) file: PathBuf,
    /// The directory of its build, `target/<target>/<profile>/`.
    pub(super) build_dir: PathBuf,
    /// The target.
    pub(super) target: Target,
    /// The options of its profile, without those of the command line.
    pub(super) options: Vec<GivenOption>,
    /// The build directories of every module that it uses, directly or
    /// indirectly, for `-T` and `-L`, in their order.
    pub(super) uses: Vec<PathBuf>,
    /// Its C files, include directories and their warnings.
    pub(super) c_files: CFiles,
    /// The unit as messages name it, such as `module Twiddle in package fft`.
    pub(super) description: String,
}

/// The executable of [`Roots::One`], once it is built.
pub(super) struct Program {
    /// Its name.
    pub(super) name: ExecutableName,
    /// The program, `target/<target>/<profile>/bin/<name>`.
    pub(super) path: PathBuf,
    /// The build entries of the modules in the cache that it uses, directly
    /// or indirectly, and the script entries of their packages and of the
    /// packages of the other modules that it uses.
    pub(super) entries: Vec<Entry>,
}

/// Builds `roots`, as [`build`] describes, and keeps the locks. For
/// [`Roots::One`], `request.targets` holds one target, the executable gets
/// its own profile unless `--profile` is given, the other executables are
/// not even scanned, and the options are checked as those of `knapsac run`.
///
/// For [`Roots::Debug`], `request.targets` holds one target too, and only
/// what the unit uses is built, with the profile that the unit gets as in
/// `knapsac run`, but without the options of the command line, which are
/// left to the call of `sac2c` on the unit. The profile is checked as by
/// `knapsac build` without `--debug`, with the message of
/// [`DebugInProfile`](crate::sac2c::command_line::OptionError::DebugInProfile)
/// for a debug option.
pub(super) fn build_units(
    request: &BuildRequest<'_>,
    roots: Roots<'_>,
    output: &Output,
) -> Result<Built, crate::Error> {
    let start = Instant::now();
    let plan = plan(request, roots, output)?;
    let inputs: Vec<GraphInputs<'_>> = plan
        .builds
        .iter()
        .map(|planned| GraphInputs {
            project_dir: request.project_dir,
            project: &plan.project,
            lock: &plan.lock,
            packages: &plan.packages,
            found: &plan.found[planned.target],
            identity: &planned.identity,
            options: &planned.options,
            build_dir: &planned.build_dir,
        })
        .collect();
    let mut graphs: Vec<ModuleGraph> = Vec::new();
    let mut all_locations: Vec<BTreeMap<ModuleId, Location>> = Vec::new();
    let mut all_c_files: Vec<BTreeMap<Unit, CFiles>> = Vec::new();
    let mut all_outputs: Vec<BTreeMap<PackageName, PathBuf>> = Vec::new();
    for (planned, inputs) in plan.builds.iter().zip(&inputs) {
        let graph = module_graph(inputs, &planned.roots, request.sac2c, &plan.cache, output)?;
        all_locations.push(locations(inputs, &graph, &plan.cache));
        all_c_files.push(c_files(inputs, &graph, &plan.headers[planned.target])?);
        all_outputs.push(script_outputs(inputs, &plan.cache));
        graphs.push(graph);
    }
    let builds: Vec<Build<'_>> = plan
        .builds
        .iter()
        .enumerate()
        .map(|(index, planned)| Build {
            inputs: inputs[index],
            graph: &graphs[index],
            locations: &all_locations[index],
            c_files: &all_c_files[index],
            headers: &plan.headers[planned.target],
            outputs: &all_outputs[index],
            profile: planned.profile.as_ref(),
            skip: plan.skip.as_ref(),
        })
        .collect();
    build_all(
        &builds,
        request.sac2c,
        &plan.cache,
        output,
        request.jobs,
        start,
    )?;

    let debug = plan
        .skip
        .as_ref()
        .map(|unit| {
            let (file, uses) = call_inputs(&builds[0], unit);
            Ok::<_, BuildError>(DebugUnit {
                unit: unit.clone(),
                file,
                build_dir: plan.builds[0].build_dir.clone(),
                target: request.targets[0].clone(),
                options: plan.builds[0].options.clone(),
                uses,
                c_files: c_files_for(&builds[0], unit)?.into_owned(),
                description: describe_unit(&inputs[0], unit),
            })
        })
        .transpose()?;
    let program = plan.program.as_ref().map(|name| {
        let index = plan
            .builds
            .iter()
            .position(|planned| planned.roots.contains(&Unit::Executable(name.clone())))
            .expect("the executable is the root of a build");
        let graph = &graphs[index];
        let used = indirect_uses(graph, &graph.executables[name]);
        let mut entries: Vec<Entry> = used
            .iter()
            .filter_map(|id| match &all_locations[index][id] {
                Location::Cache(cached) => Some(cached.entry.clone()),
                Location::Target => None,
            })
            .collect();
        let packages: BTreeSet<&PackageName> = used.iter().map(|id| &id.package).collect();
        entries.extend(
            packages
                .into_iter()
                .filter_map(|package| script_entry(&inputs[index], package)),
        );
        Program {
            name: name.clone(),
            path: plan.builds[index].build_dir.join("bin").join(name.as_str()),
            entries,
        }
    });
    Ok(Built {
        program,
        debug,
        cache: plan.cache,
        project_lock: plan.project_lock,
    })
}

/// What a command builds, once everything is checked, from [`plan`].
struct Plan {
    /// The project.
    project: Package,
    /// The versions chosen for it.
    lock: LockFile,
    /// Every package in `lock`, with its modules.
    packages: BTreeMap<PackageName, BuildPackage>,
    /// The modules that `sac2c` finds itself, for each target.
    found: Vec<FoundModules>,
    /// The files in `sac2c`'s include directories, for each target.
    headers: Vec<BTreeMap<OsString, PathBuf>>,
    /// The builds.
    builds: Vec<Planned>,
    /// The unit of [`Roots::Debug`], which is not built itself.
    skip: Option<Unit>,
    /// The executable of [`Roots::One`].
    program: Option<ExecutableName>,
    /// The cache, with its shared lock.
    cache: Cache,
    /// The project lock.
    project_lock: ProjectLock,
}

/// Everything that [`build_units`] does before it makes the module graphs:
/// it checks the project's directory, takes the project lock, reads the
/// project, chooses the profiles, asks `sac2c` about itself, opens the
/// cache, checks the lock file and the modules, and plans one build for
/// each target and profile.
fn plan(
    request: &BuildRequest<'_>,
    roots: Roots<'_>,
    output: &Output,
) -> Result<Plan, crate::Error> {
    let project_dir = request.project_dir;
    check_project_dir(project_dir)?;
    let project_lock = ProjectLock::take(project_dir, output)?;
    let project = read_project(project_dir)?;
    let (kind, given) = match roots {
        Roots::All => (CommandKind::Build, request.options),
        Roots::One(_) => (CommandKind::Run, request.options),
        Roots::Debug(_) => (CommandKind::Debug, &[][..]),
    };
    let profiles = choose_profiles(&project, request.profile, roots)?;
    // The calls that ask `sac2c` about itself run in the first `work/<n>/`
    // of the first build.
    let first_profile = profiles.all.first().copied().unwrap_or(profiles.library);
    let work_dir = build_dir(project_dir, &request.targets[0], first_profile).join("work/1");
    let sac2c = request.sac2c;
    let version = sac2c.version(&work_dir, output)?;
    if let Some(warning) = release_warning(&version) {
        output.warning(warning, &[]);
    }

    let cache = Cache::open(request.cache_root, output)?;
    let git = Git::new(output);
    let lock = lock_versions(
        &project_lock,
        &project,
        request.locked,
        &git,
        &cache,
        request.index,
        output,
    )?;
    let packages = check_modules(project_dir, &project, &lock, &git, &cache, output)?;
    let mut units = project_units(&project, &packages);
    let mut skip = None;
    if let Roots::Debug(name) = roots {
        let unit = choose_unit(&project, &packages, name)?;
        units = vec![unit.clone()];
        skip = Some(unit);
    }

    let mut found: Vec<FoundModules> = Vec::new();
    let mut headers = Vec::new();
    let mut builds: Vec<Planned> = Vec::new();
    for (index, target) in request.targets.iter().enumerate() {
        let configuration = sac2c.configuration(target, &work_dir, output)?;
        headers.push(sac2c_headers(&configuration)?);
        let modules = sac2c.found_modules(target, &work_dir, output)?;
        check_found_modules(&project, &lock, &packages, &modules)?;
        for &profile in &profiles.all {
            let options =
                build_options(&project, profile, project_dir, given, kind, request.debug)?;
            let identity = BuildIdentity::new(target, &options, &version, &configuration, &modules);
            let roots = units
                .iter()
                .filter(|unit| match unit {
                    Unit::Module(_) => profiles.library == profile,
                    Unit::Executable(name) => profiles
                        .executables
                        .iter()
                        .any(|(executable, chosen)| executable == &name && *chosen == profile),
                })
                .cloned()
                .collect();
            builds.push(Planned {
                target: index,
                profile: profile.cloned(),
                options,
                identity,
                build_dir: build_dir(project_dir, target, profile),
                roots,
            });
        }
        found.push(modules);
    }
    let program = match roots {
        Roots::All | Roots::Debug(_) => None,
        Roots::One(_) => profiles
            .executables
            .first()
            .map(|(name, _)| (*name).clone()),
    };
    Ok(Plan {
        project,
        lock,
        packages,
        found,
        headers,
        builds,
        skip,
        program,
        cache,
        project_lock,
    })
}

/// The profiles of a command's builds, from [`choose_profiles`].
struct Profiles<'a> {
    /// That of the project's library.
    library: Option<&'a ProfileName>,
    /// That of each executable that is built, and of the executable of
    /// [`Roots::Debug`].
    executables: Vec<(&'a ExecutableName, Option<&'a ProfileName>)>,
    /// The profile of each build, each once: the library's first, if it is
    /// built.
    all: Vec<Option<&'a ProfileName>>,
}

/// Chooses the profiles of the builds for `roots`, with `--profile` if
/// `given`.
fn choose_profiles<'a>(
    project: &'a Package,
    given: Option<&'a ProfileChoice>,
    roots: Roots<'_>,
) -> Result<Profiles<'a>, crate::Error> {
    let chosen = match roots {
        Roots::All => project.executables.iter().collect(),
        Roots::One(name) => vec![choose_executable(project, name)?],
        Roots::Debug(_) => Vec::new(),
    };
    let library = choose_profile(project, given, None)?;
    let mut all: Vec<Option<&ProfileName>> = Vec::new();
    if project.library.is_some() && !matches!(roots, Roots::Debug(_)) {
        all.push(library);
    }
    let mut executables = Vec::new();
    for executable in chosen {
        let profile = choose_profile(project, given, Some(executable))?;
        executables.push((&executable.name, profile));
        if !all.contains(&profile) {
            all.push(profile);
        }
    }
    if let Roots::Debug(name) = roots {
        // The profile of the unit, as in `knapsac run`. `choose_unit` checks
        // the name once the packages are known.
        let executable = match name {
            None => match project.executables.as_slice() {
                [only] => Some(only),
                _ => None,
            },
            Some(UnitName::Executable(name)) => project
                .executables
                .iter()
                .find(|executable| &executable.name == name),
            Some(UnitName::Name(name)) => project
                .executables
                .iter()
                .find(|executable| executable.name.as_str() == name),
            Some(UnitName::Module(..)) => None,
        };
        let profile = match executable {
            Some(executable) => {
                let profile = choose_profile(project, given, Some(executable))?;
                executables.push((&executable.name, profile));
                profile
            }
            None => library,
        };
        all.push(profile);
    }
    Ok(Profiles {
        library,
        executables,
        all,
    })
}

/// The directory of a build, `target/<target>/<profile>/`, with `default`
/// for no profile.
fn build_dir(project_dir: &Path, target: &Target, profile: Option<&ProfileName>) -> PathBuf {
    project_dir
        .join("target")
        .join(target.as_str())
        .join(profile.map_or("default", ProfileName::as_str))
}
