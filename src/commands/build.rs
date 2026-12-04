//! `knapsac build` (see "`knapsac build`" in
//! `doc/design/building-and-running.md`), which builds every module of the
//! project's library and every executable, with what they need.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::debug::{UnitName, choose_unit};
use super::run::choose_executable;
use crate::build::compile::{Build, Location, build_all, call_inputs, indirect_uses, locations};
use crate::build::graph::{GraphInputs, ModuleGraph, ModuleId, Unit, module_graph, project_units};
use crate::build::{BuildIdentity, check_project_dir};
use crate::cache::{Cache, Entry};
use crate::git::Git;
use crate::manifest::identifiers::{ExecutableName, ProfileName};
use crate::output::Output;
use crate::project::{ProjectLock, read_project};
use crate::resolution::locking::lock_versions;
use crate::resolution::modules::{check_found_modules, check_modules};
use crate::sac2c::command_line::{
    CommandKind, GivenOption, ProfileChoice, build_options, choose_profile, release_warning,
};
use crate::sac2c::{FoundModules, Sac2c, Target};

/// What `knapsac build` is given, from the command line, the settings and
/// the environment.
#[derive(Debug, Clone, Copy)]
pub struct BuildRequest<'a> {
    /// The project's directory.
    pub project_dir: &'a Path,
    /// The location of the central cache.
    pub cache_root: &'a Path,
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
}

/// The executable of [`Roots::One`], once it is built.
pub(super) struct Program {
    /// Its name.
    pub(super) name: ExecutableName,
    /// The program, `target/<target>/<profile>/bin/<name>`.
    pub(super) path: PathBuf,
    /// The build entries of the modules in the cache that it uses, directly
    /// or indirectly.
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
    let project_dir = request.project_dir;
    check_project_dir(project_dir)?;
    let project_lock = ProjectLock::take(project_dir, output)?;
    let project = read_project(project_dir)?;
    let (chosen, kind, given) = match roots {
        Roots::All => (
            project.executables.iter().collect(),
            CommandKind::Build,
            request.options,
        ),
        Roots::One(name) => (
            vec![choose_executable(&project, name)?],
            CommandKind::Run,
            request.options,
        ),
        Roots::Debug(_) => (Vec::new(), CommandKind::Debug, &[][..]),
    };
    let library_profile = choose_profile(&project, request.profile, None)?;
    let mut profiles: Vec<Option<&ProfileName>> = Vec::new();
    if project.library.is_some() && !matches!(roots, Roots::Debug(_)) {
        profiles.push(library_profile);
    }
    let mut executable_profiles = Vec::new();
    for executable in chosen {
        let profile = choose_profile(&project, request.profile, Some(executable))?;
        executable_profiles.push((&executable.name, profile));
        if !profiles.contains(&profile) {
            profiles.push(profile);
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
                let profile = choose_profile(&project, request.profile, Some(executable))?;
                executable_profiles.push((&executable.name, profile));
                profile
            }
            None => library_profile,
        };
        profiles.push(profile);
    }
    // The calls that ask `sac2c` about itself run in the first `work/<n>/`
    // of the first build.
    let first_profile = profiles.first().copied().unwrap_or(library_profile);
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
    let mut planned: Vec<Planned> = Vec::new();
    for (index, target) in request.targets.iter().enumerate() {
        let configuration = sac2c.configuration(target, &work_dir, output)?;
        let modules = sac2c.found_modules(target, &work_dir, output)?;
        check_found_modules(&project, &lock, &packages, &modules)?;
        for &profile in &profiles {
            let options =
                build_options(&project, profile, project_dir, given, kind, request.debug)?;
            let identity = BuildIdentity::new(target, &options, &version, &configuration, &modules);
            let roots = units
                .iter()
                .filter(|unit| match unit {
                    Unit::Module(_) => library_profile == profile,
                    Unit::Executable(name) => executable_profiles
                        .iter()
                        .any(|(executable, chosen)| executable == &name && *chosen == profile),
                })
                .cloned()
                .collect();
            planned.push(Planned {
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

    let inputs: Vec<GraphInputs<'_>> = planned
        .iter()
        .map(|plan| GraphInputs {
            project_dir,
            project: &project,
            lock: &lock,
            packages: &packages,
            found: &found[plan.target],
            identity: &plan.identity,
            options: &plan.options,
            build_dir: &plan.build_dir,
        })
        .collect();
    let mut graphs: Vec<ModuleGraph> = Vec::new();
    let mut all_locations: Vec<BTreeMap<ModuleId, Location>> = Vec::new();
    for (plan, inputs) in planned.iter().zip(&inputs) {
        let graph = module_graph(inputs, &plan.roots, sac2c, &cache, output)?;
        all_locations.push(locations(inputs, &graph, &cache));
        graphs.push(graph);
    }
    let builds: Vec<Build<'_>> = planned
        .iter()
        .enumerate()
        .map(|(index, plan)| Build {
            inputs: inputs[index],
            graph: &graphs[index],
            locations: &all_locations[index],
            profile: plan.profile.as_ref(),
            skip: skip.as_ref(),
        })
        .collect();
    build_all(&builds, sac2c, &cache, output, request.jobs, start)?;

    let debug = skip.as_ref().map(|unit| {
        let (file, uses) = call_inputs(&builds[0], unit);
        DebugUnit {
            unit: unit.clone(),
            file,
            build_dir: planned[0].build_dir.clone(),
            target: request.targets[0].clone(),
            options: planned[0].options.clone(),
            uses,
        }
    });
    let program = match roots {
        Roots::All | Roots::Debug(_) => None,
        Roots::One(_) => executable_profiles.first().map(|(name, _)| {
            let index = planned
                .iter()
                .position(|plan| plan.roots.contains(&Unit::Executable((*name).clone())))
                .expect("the executable is the root of a build");
            let graph = &graphs[index];
            let entries = indirect_uses(graph, &graph.executables[*name])
                .into_iter()
                .filter_map(|id| match &all_locations[index][&id] {
                    Location::Cache(cached) => Some(cached.entry.clone()),
                    Location::Target => None,
                })
                .collect();
            Program {
                name: (*name).clone(),
                path: planned[index].build_dir.join("bin").join(name.as_str()),
                entries,
            }
        }),
    };
    Ok(Built {
        program,
        debug,
        cache,
        project_lock,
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
