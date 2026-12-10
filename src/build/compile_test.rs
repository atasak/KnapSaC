use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::build::c_files::{CFile, CFiles, CopiedObject};
use crate::build::compile::{Build, build_all, compile_c_files};
use crate::build::graph::{GraphInputs, ModuleGraph, ModuleId, Unit, module_graph, project_units};
use crate::build::location::{CacheBuild, Location, locations};
use sha2::{Digest, Sha256};

use crate::build::{BuildError, BuildIdentity, FORMAT};
use crate::cache::Cache;
use crate::cache::keys::PackageKey;
use crate::file_access;
use crate::file_access::FileAccessError;
use crate::file_access::git::git_command;
use crate::git::{Git, run_git};
use crate::manifest::configuration::{Configuration, Package};
use crate::manifest::identifiers::{ModuleName, PackageName};
use crate::manifest::lock_file::{LockFile, PackageKind};
use crate::output::Output;
use crate::resolution::choice::{Keep, choose_versions};
use crate::resolution::modules::{BuildPackage, check_modules};
use crate::sac2c::arguments::Arguments;
use crate::sac2c::command_line::{CommandKind, GivenOption, split};
use crate::sac2c::{FoundModules, Sac2c, Target};
use crate::testing::{TestDir, no_index, no_output};

/// Writes `contents` to `path`, with any missing parents.
fn write(path: &Path, contents: &str) {
    file_access::create_dir_all(path.parent().unwrap()).unwrap();
    file_access::write(path, contents).unwrap();
}

fn id(package: &str, module: &str) -> ModuleId {
    ModuleId {
        package: PackageName::new(package).unwrap(),
        module: ModuleName::new(module).unwrap(),
    }
}

fn one() -> NonZeroUsize {
    NonZeroUsize::MIN
}

/// A test directory with a stand-in for `sac2c`, which finds the standard
/// library's `StdIO` itself, and the project `matrix` in `matrix/`.
struct Setup {
    dir: TestDir,
    output: Output,
    sac2c: Sac2c,
    project_dir: PathBuf,
}

/// Everything that a build of the project needs, with its module graph.
struct Prepared {
    project: Package,
    lock: LockFile,
    packages: BTreeMap<PackageName, BuildPackage>,
    found: FoundModules,
    identity: BuildIdentity,
    options: Vec<GivenOption>,
    project_dir: PathBuf,
    build_dir: PathBuf,
    graph: ModuleGraph,
}

impl Prepared {
    fn inputs(&self) -> GraphInputs<'_> {
        GraphInputs {
            project_dir: &self.project_dir,
            project: &self.project,
            lock: &self.lock,
            packages: &self.packages,
            found: &self.found,
            identity: &self.identity,
            options: &self.options,
            build_dir: &self.build_dir,
        }
    }
}

impl Setup {
    fn new() -> Self {
        let dir = TestDir::new();
        let lib = dir.dir("lib");
        write(&lib.join("tree/host/seq/libStdIOTree.so"), "tree");
        let sac2c = dir.sac2c(&[
            ("TREE_OUTPUTDIR", ""),
            ("TREEPATH", lib.to_str().unwrap()),
            ("TARGET_ENV", "host"),
            ("SBI", "seq"),
            ("VARIANT", ""),
            ("TREE_DLLEXT", ".so"),
        ]);
        dir.file("sac2c-version", "sac2c 2.1.0-PuurGeluk\n");
        dir.file("sac2c-prsc", "CC: gcc\n");
        let project_dir = dir.dir("matrix");
        Setup {
            dir,
            output: no_output(),
            sac2c: Sac2c::new(sac2c, None),
            project_dir,
        }
    }

    /// Writes the files of a package in `dir`, each a path relative to it
    /// and its contents.
    fn files(&self, dir: &Path, files: &[(&str, &str)]) {
        for (path, contents) in files {
            write(&dir.join(path), contents);
        }
    }

    /// A bare remote with `files`, tagged `v<version>`, which allows fetches
    /// with a filter.
    fn remote(&self, name: &str, version: &str, files: &[(&str, &str)]) -> PathBuf {
        let remote = self.dir.bare_remote(name, files);
        run_git(git_command().arg("--git-dir").arg(&remote).args([
            "config",
            "uploadpack.allowFilter",
            "true",
        ]))
        .unwrap();
        self.dir.tag(&remote, &format!("v{version}"), false);
        remote
    }

    fn cache_dir(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    fn cache(&self) -> Cache {
        Cache::open(&self.cache_dir(), &self.output).unwrap()
    }

    /// Chooses the versions, and makes the module graph of every unit of
    /// the project for `target` with the options of `words`.
    fn prepare(&self, target: &str, words: &[&str]) -> Prepared {
        let file = self.project_dir.join("KnapSaC.toml");
        let text = file_access::read_to_string(&file).unwrap();
        let project: Package = Configuration::parse(&text, &file).unwrap().package.unwrap();
        let git = Git::new(&self.output);
        let cache = self.cache();
        let lock = choose_versions(
            &self.project_dir,
            &project,
            Keep::Nothing,
            &git,
            &cache,
            &no_index(),
            &self.output,
        )
        .unwrap();
        let packages = check_modules(
            &self.project_dir,
            &project,
            &lock,
            &git,
            &cache,
            &self.output,
        )
        .unwrap();
        let words: Vec<OsString> = words.iter().map(OsString::from).collect();
        let options = split(&words, CommandKind::Build, &|_| false, &self.project_dir)
            .unwrap()
            .options;
        let target = Target::new(target).unwrap();
        let work = self.dir.join("work");
        let version = self.sac2c.version(&work, &no_output()).unwrap();
        let configuration = self
            .sac2c
            .configuration(&target, &work, &no_output())
            .unwrap();
        let found = self
            .sac2c
            .found_modules(&target, &work, &no_output())
            .unwrap();
        let identity = BuildIdentity::new(&target, &options, &version, &configuration, &found);
        let build_dir = self
            .project_dir
            .join("target")
            .join(target.as_str())
            .join("default");
        let mut prepared = Prepared {
            project,
            lock,
            packages,
            found,
            identity,
            options,
            project_dir: self.project_dir.clone(),
            build_dir,
            graph: ModuleGraph::default(),
        };
        let roots = project_units(&prepared.project, &prepared.packages);
        prepared.graph = module_graph(
            &prepared.inputs(),
            &roots,
            &self.sac2c,
            &cache,
            &self.output,
        )
        .unwrap();
        // Only the calls of the build are of interest.
        let _ = file_access::remove_file(&self.dir.join("sac2c-calls.log"));
        let _ = file_access::remove_file(&self.dir.join("sac2c.log"));
        prepared
    }

    /// Builds the modules of `prepared` in the cache, with up to `jobs`
    /// calls at once, and returns where each module is built. It calls
    /// [`build_all`] with one build, whose graph holds only the modules in
    /// the cache, so that nothing is built in `target/`.
    fn build(
        &self,
        prepared: &Prepared,
        jobs: NonZeroUsize,
    ) -> Result<BTreeMap<ModuleId, Location>, BuildError> {
        let cache = self.cache();
        let inputs = prepared.inputs();
        let locations = locations(&inputs, &prepared.graph, &cache);
        let mut graph = prepared.graph.clone();
        graph
            .modules
            .retain(|id, _| matches!(locations[id], Location::Cache(_)));
        graph.executables.clear();
        // No module of these tests has C files.
        let c_files: BTreeMap<Unit, CFiles> = graph
            .modules
            .keys()
            .map(|id| (Unit::Module(id.clone()), CFiles::default()))
            .collect();
        let build = Build {
            inputs,
            graph: &graph,
            locations: &locations,
            c_files: &c_files,
            headers: &BTreeMap::new(),
            outputs: &BTreeMap::new(),
            profile: None,
            skip: None,
        };
        build_all(
            &[build],
            &self.sac2c,
            &cache,
            &self.output,
            jobs,
            Instant::now(),
        )?;
        Ok(locations)
    }

    /// The calls of `sac2c` that compile, since the last call of this
    /// function, each with its arguments.
    fn compiles(&self) -> Vec<String> {
        let log = self.dir.join("sac2c-calls.log");
        let text = file_access::read_to_string(&log).unwrap_or_default();
        let _ = file_access::remove_file(&log);
        text.lines()
            .filter(|line| line.contains(" -o "))
            .map(String::from)
            .collect()
    }
}

/// The build of `id` in the cache, from `locations`.
fn cached<'a>(locations: &'a BTreeMap<ModuleId, Location>, id: &ModuleId) -> &'a CacheBuild {
    match &locations[id] {
        Location::Cache(build) => build,
        Location::Target => panic!("{id} is not built in the cache"),
    }
}

/// The `KnapSaC.toml` of the package `name` with the library `src` and the
/// lines of `rest` after it.
fn toml(name: &str, rest: &str) -> String {
    format!("[package]\nname = \"{name}\"\n\n[library]\ndirs = \"src\"\n\n{rest}")
}

/// The project of the design's example: `matrix` with `Matrix` and, in a
/// subdirectory, `Solve`, the executable `bench`, the dependency `fft` with
/// `Fft`, `Twiddle` and `Plot`, and the path dependency `utils` with `Utils`.
/// `twiddle` is the contents of `Twiddle.sac`, and `matrix` that of
/// `Matrix.sac`.
fn example_with(setup: &Setup, twiddle: &str, matrix: &str) {
    let fft = setup.remote(
        "fft",
        "0.3.2",
        &[
            ("KnapSaC.toml", &toml("fft", "")),
            ("src/Fft.sac", "module Fft;\nuse Twiddle: all;\n"),
            ("src/Twiddle.sac", twiddle),
            ("src/Plot.sac", "module Plot;\nuse StdIO: all;\n"),
        ],
    );
    let utils = setup.dir.dir("utils");
    setup.files(
        &utils,
        &[
            ("KnapSaC.toml", &toml("utils", "")),
            ("src/Utils.sac", "module Utils;\nuse StdIO: all;\n"),
        ],
    );
    write(
        &setup.project_dir.join("KnapSaC.toml"),
        &format!(
            "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src/linalg\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n\n[dependencies]\nfft = {{ git = \"{}\", version = \"0.3\" }}\nutils = {{ relative-path = \"../utils\" }}\n",
            fft.display()
        ),
    );
    setup.files(
        &setup.project_dir,
        &[
            ("src/linalg/Matrix.sac", matrix),
            (
                "src/linalg/solve/Solve.sac",
                "module Solve;\nuse Matrix: all;\n",
            ),
            ("src/bench.sac", "use Solve: all;\nuse StdIO: all;\n"),
        ],
    );
}

/// The design's example.
fn example(setup: &Setup) {
    example_with(
        setup,
        "module Twiddle;\n",
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n",
    );
}

#[test]
fn the_calls_of_the_design_s_example() {
    let setup = Setup::new();
    example(&setup);
    let prepared = setup.prepare("seq", &["-v", "3"]);
    let locations = setup.build(&prepared, one()).unwrap();

    // `Twiddle` and `Fft` are built in the cache, the rest in `target/`,
    // and `Plot` not at all.
    for target in [
        id("matrix", "Matrix"),
        id("matrix", "Solve"),
        id("utils", "Utils"),
    ] {
        assert_eq!(locations[&target], Location::Target, "{target}");
    }
    assert_eq!(locations.len(), 5, "{locations:?}");
    let twiddle = cached(&locations, &id("fft", "Twiddle"));
    let fft = cached(&locations, &id("fft", "Fft"));

    let cache = setup.cache_dir();
    let tmp = cache.join("tmp");
    let src = prepared.packages[&PackageName::new("fft").unwrap()]
        .dir
        .join("src");
    let t = &twiddle.dir;
    // `-v 3` only changes the output, so it is not passed to the cache.
    assert_eq!(
        setup.compiles(),
        [
            format!(
                "-t seq -o {} {}/Twiddle.sac",
                tmp.join(twiddle.entry.path()).display(),
                src.display()
            ),
            format!(
                "-t seq -o {} -T {} -L {} {}/Fft.sac",
                tmp.join(fft.entry.path()).display(),
                t.display(),
                t.display(),
                src.display()
            ),
        ]
    );
    let entry = twiddle.entry.path().to_string_lossy().into_owned();
    assert!(entry.starts_with("build/fft-"), "{entry}");
    assert!(entry.contains("/Twiddle/"), "{entry}");
    assert_eq!(*t, cache.join(&entry));

    // Each call ran in the empty `tmp/<entry>.cwd`, which is gone.
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    for build in [twiddle, fft] {
        let cwd = tmp.join(format!("{}.cwd", build.entry.path().display()));
        assert!(
            log.contains(&format!("{}\nSAC_TREE_PATH unset\n", cwd.display())),
            "{log}"
        );
        assert!(!file_access::exists(&cwd).unwrap());
        assert!(!file_access::exists(&tmp.join(build.entry.path())).unwrap());
    }

    // The entries hold the tree and the module library, and record their
    // use, as does the source entry.
    assert!(file_access::exists(&t.join("tree/host/seq/libTwiddleTree.so")).unwrap());
    assert!(file_access::exists(&t.join("host/seq/libTwiddleMod.so")).unwrap());
    assert!(file_access::exists(&fft.dir.join("tree/host/seq/libFftTree.so")).unwrap());
    for build in [twiddle, fft] {
        let compiled = cache.join(format!("{}.compiled", build.entry.path().display()));
        assert!(file_access::exists(&compiled).unwrap());
    }
    let sources = file_access::read_dir(&cache.join("src")).unwrap();
    let commits = file_access::read_dir(&sources[0]).unwrap();
    assert!(commits.iter().any(|path| {
        path.extension()
            .is_some_and(|extension| extension == "used")
    }));
}

#[test]
fn a_build_entry_holds_build_toml_with_the_inputs_of_its_build_key() {
    let setup = Setup::new();
    example(&setup);
    let tree = setup.dir.path().join("lib/tree/host/seq/libStdIOTree.so");
    let modified = SystemTime::UNIX_EPOCH + Duration::new(1_796_342_399, 250_000_000);
    fs::File::options()
        .write(true)
        .open(&tree)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    // `-v 3` only changes the output, so it is left out.
    let prepared = setup.prepare("seq", &["-O", "3", "-v", "3", "-checkc"]);
    let locations = setup.build(&prepared, one()).unwrap();

    let fft_name = PackageName::new("fft").unwrap();
    let PackageKind::Repository(repository) = &prepared.lock.packages[&fft_name].kind else {
        panic!("fft does not come from a repository");
    };
    let package = PackageKey::new(&fft_name, &repository.git);
    let configuration: String = Sha256::digest(b"CC: gcc\n")
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let file = |module: &str, uses: &str| {
        format!(
            "format = {FORMAT}\npackage-key = \"{}\"\ncommit = \"{}\"\ndir = \".\"\nmodule = \"{module}\"\ntarget = \"seq\"\noptions = [\"-O 3\", \"-checkc\"]\nsac2c-version = \"\"\"\nsac2c 2.1.0-PuurGeluk\n\"\"\"\nconfiguration = \"{configuration}\"\n\n[[tree]]\npath = \"{}\"\nsize = 4\nmodified = 2026-12-03T23:59:59.25Z\n\n[uses]\n{uses}",
            package.as_str(),
            repository.commit.as_str(),
            tree.display(),
        )
    };
    let twiddle = cached(&locations, &id("fft", "Twiddle"));
    let fft = cached(&locations, &id("fft", "Fft"));
    assert_eq!(
        file_access::read_to_string(&twiddle.dir.join("build.toml")).unwrap(),
        file("Twiddle", "")
    );
    assert_eq!(
        file_access::read_to_string(&fft.dir.join("build.toml")).unwrap(),
        file("Fft", &format!("Twiddle = \"{}\"\n", twiddle.key.as_str()))
    );
}

#[test]
fn an_existing_entry_is_reused_and_its_use_is_still_recorded() {
    let setup = Setup::new();
    example(&setup);
    let prepared = setup.prepare("seq", &[]);
    let first = setup.build(&prepared, one()).unwrap();
    assert_eq!(setup.compiles().len(), 2);

    let cache = setup.cache_dir();
    let twiddle = cached(&first, &id("fft", "Twiddle"));
    let compiled = cache.join(format!("{}.compiled", twiddle.entry.path().display()));
    let source_dir = file_access::read_dir(&cache.join("src")).unwrap().remove(0);
    let used = file_access::read_dir(&source_dir)
        .unwrap()
        .into_iter()
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension == "used")
        })
        .unwrap();
    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    for path in [&compiled, &used] {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
    }

    let second = setup.build(&prepared, one()).unwrap();
    assert_eq!(second, first);
    assert_eq!(setup.compiles(), Vec::<String>::new());
    for path in [&compiled, &used] {
        let modified = file_access::metadata(path).unwrap().modified().unwrap();
        assert!(modified > long_ago, "{}", path.display());
    }
}

#[test]
fn a_failed_build_leaves_no_entry_and_nothing_in_tmp() {
    let setup = Setup::new();
    example_with(
        &setup,
        "module Twiddle;\n#compile-error Twiddle is broken\n",
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n",
    );
    let prepared = setup.prepare("seq", &[]);
    let error = setup.build(&prepared, one()).unwrap_err();
    let BuildError::CompileFailed {
        unit,
        command,
        status,
        output,
    } = &error
    else {
        panic!("{error:?}");
    };
    assert_eq!(unit, "module Twiddle in package fft");
    assert!(command.starts_with("sac2c -t seq -o /"), "{command}");
    assert!(command.ends_with("/src/Twiddle.sac"), "{command}");
    assert_eq!(status.code(), Some(1));
    assert_eq!(output, "#compile-error Twiddle is broken\n");
    assert_eq!(error.details(), ["#compile-error Twiddle is broken"]);
    assert!(
        error
            .to_string()
            .starts_with("module Twiddle in package fft cannot be compiled: `sac2c -t seq -o /"),
        "{error}"
    );

    // `Fft` waits for `Twiddle`, so it never started.
    let compiles = setup.compiles();
    assert_eq!(compiles.len(), 1, "{compiles:?}");

    let cache = setup.cache();
    let locations = locations(&prepared.inputs(), &prepared.graph, &cache);
    let twiddle = cached(&locations, &id("fft", "Twiddle"));
    let tmp = setup.cache_dir().join("tmp");
    let entry = twiddle.entry.path().display();
    for path in [
        twiddle.dir.clone(),
        tmp.join(format!("{entry}")),
        tmp.join(format!("{entry}.cwd")),
        setup.cache_dir().join(format!("{entry}.compiled")),
    ] {
        assert!(!file_access::exists(&path).unwrap(), "{}", path.display());
    }
}

#[test]
fn a_call_that_compiles_a_c_file_with_a_path_outside_the_test_directory_is_refused_before_sac2c_runs()
 {
    let setup = Setup::new();
    let work = setup.dir.dir("work");
    let src = setup.dir.dir("src");
    write(&src.join("twiddle.c"), "int twiddle;\n");
    let outside = Path::new("/knapsac-outside");
    let base = Arguments::new(&Target::new("seq").unwrap());
    let unit = Unit::Module(id("fft", "Twiddle"));
    let c_files = |object: &str, source: PathBuf, include_dirs: Vec<PathBuf>| CFiles {
        compile: vec![CFile {
            object: PathBuf::from(object),
            source,
        }],
        copy: Vec::new(),
        include_dirs,
        library_dirs: Vec::new(),
        warnings: Vec::new(),
    };
    let up = "../".repeat(work.components().count());
    for c_files in [
        // The C file.
        c_files("twiddle.o", outside.join("twiddle.c"), vec![src.clone()]),
        // The object.
        c_files(
            &format!("{up}knapsac-outside/twiddle.o"),
            src.join("twiddle.c"),
            vec![src.clone()],
        ),
        // An include directory.
        c_files(
            "twiddle.o",
            src.join("twiddle.c"),
            vec![src.clone(), outside.to_path_buf()],
        ),
        // A directory of libraries.
        CFiles {
            library_dirs: vec![outside.to_path_buf()],
            ..c_files("twiddle.o", src.join("twiddle.c"), vec![src.clone()])
        },
    ] {
        let error = compile_c_files(
            &setup.sac2c,
            &base,
            &c_files,
            &unit,
            "module Twiddle in package fft",
            &work,
            &setup.output,
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                BuildError::FileAccess(FileAccessError::Outside { .. })
            ),
            "{error:?}"
        );
    }
    assert!(!file_access::exists(&setup.dir.join("sac2c-calls.log")).unwrap());
    // Inside, the same call runs.
    let c_files = c_files("twiddle.o", src.join("twiddle.c"), vec![src.clone()]);
    compile_c_files(
        &setup.sac2c,
        &base,
        &c_files,
        &unit,
        "module Twiddle in package fft",
        &work,
        &setup.output,
    )
    .unwrap();
    assert!(file_access::exists(&work.join("twiddle.o")).unwrap());
    assert!(file_access::exists(&work.join("twiddle.i")).unwrap());
}

#[test]
fn a_copy_of_an_object_with_a_path_outside_the_test_directory_is_refused() {
    let setup = Setup::new();
    let work = setup.dir.dir("work");
    let out = setup.dir.dir("out");
    write(&out.join("twiddle.o"), "object");
    let outside = Path::new("/knapsac-outside");
    let base = Arguments::new(&Target::new("seq").unwrap());
    let unit = Unit::Module(id("fft", "Twiddle"));
    let c_files = |object: &str, source: PathBuf| CFiles {
        copy: vec![CopiedObject {
            object: PathBuf::from(object),
            source,
        }],
        ..CFiles::default()
    };
    let up = "../".repeat(work.components().count());
    for c_files in [
        // The source.
        c_files("twiddle.o", outside.join("twiddle.o")),
        // The destination.
        c_files(
            &format!("{up}knapsac-outside/twiddle.o"),
            out.join("twiddle.o"),
        ),
    ] {
        let error = compile_c_files(
            &setup.sac2c,
            &base,
            &c_files,
            &unit,
            "module Twiddle in package fft",
            &work,
            &setup.output,
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                BuildError::FileAccess(FileAccessError::Outside { .. })
            ),
            "{error:?}"
        );
    }
    assert!(file_access::read_dir(&work).unwrap().is_empty());
    // Inside, the object is copied.
    let c_files = c_files("c/twiddle.o", out.join("twiddle.o"));
    compile_c_files(
        &setup.sac2c,
        &base,
        &c_files,
        &unit,
        "module Twiddle in package fft",
        &work,
        &setup.output,
    )
    .unwrap();
    assert_eq!(
        file_access::read(&work.join("c/twiddle.o")).unwrap(),
        b"object"
    );
    assert!(!file_access::exists(&setup.dir.join("sac2c-calls.log")).unwrap());
}

#[test]
fn a_leftover_cwd_with_a_file_in_it_is_removed_before_the_entry_is_built() {
    let setup = Setup::new();
    example(&setup);
    let prepared = setup.prepare("seq", &[]);
    let cache = setup.cache();
    let locations = locations(&prepared.inputs(), &prepared.graph, &cache);
    let twiddle = cached(&locations, &id("fft", "Twiddle"));
    let cwd = setup
        .cache_dir()
        .join("tmp")
        .join(format!("{}.cwd", twiddle.entry.path().display()));
    write(&cwd.join("leftover.o"), "object");
    drop(cache);

    setup.build(&prepared, one()).unwrap();
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    assert!(
        log.contains(&format!("{}\nSAC_TREE_PATH unset\n", cwd.display())),
        "the directory was empty during the call: {log}"
    );
    assert!(!log.contains("leftover.o"), "{log}");
    assert!(!file_access::exists(&cwd).unwrap());
}

#[test]
fn a_file_that_declares_another_module_is_an_error() {
    let setup = Setup::new();
    example_with(
        &setup,
        "module Twirl;\n#compile-warning Twirl is not Twiddle\n",
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n",
    );
    let prepared = setup.prepare("seq", &[]);
    let error = setup.build(&prepared, one()).unwrap_err();
    let BuildError::NoTree {
        module,
        file,
        tree,
        output,
    } = &error
    else {
        panic!("{error:?}");
    };
    // What `sac2c` wrote is printed as for a failed compile.
    assert_eq!(output, "Twirl is not Twiddle\n");
    assert_eq!(
        error.details(),
        [
            "Twirl is not Twiddle",
            "Check that the file declares the module with the name of the file."
        ]
    );
    assert_eq!(module.as_str(), "Twiddle");
    assert!(file.ends_with("src/Twiddle.sac"), "{}", file.display());
    assert!(
        tree.ends_with("tree/host/seq/libTwiddleTree.so"),
        "{}",
        tree.display()
    );
    assert!(
        error
            .to_string()
            .starts_with("sac2c did not make the tree of module Twiddle from `/"),
        "{error}"
    );
    let cache = setup.cache();
    let locations = locations(&prepared.inputs(), &prepared.graph, &cache);
    let twiddle = cached(&locations, &id("fft", "Twiddle"));
    assert!(!file_access::exists(&twiddle.dir).unwrap());
}

#[test]
fn a_module_that_uses_a_path_dependency_is_not_built_in_the_cache() {
    let setup = Setup::new();
    let twiddle_remote = setup.remote(
        "twiddle-remote",
        "0.1.0",
        &[
            ("KnapSaC.toml", &toml("twiddle", "")),
            ("src/Twiddle.sac", "module Twiddle;\n"),
        ],
    );
    let fft = setup.remote(
        "fft",
        "0.3.2",
        &[
            (
                "KnapSaC.toml",
                &toml(
                    "fft",
                    &format!(
                        "[dependencies]\ntwiddle = {{ git = \"{}\", version = \"0.1\" }}\n",
                        twiddle_remote.display()
                    ),
                ),
            ),
            ("src/Fft.sac", "module Fft;\nuse Twiddle: all;\n"),
            ("src/Window.sac", "module Window;\n"),
        ],
    );
    // The project replaces `twiddle` with a local copy.
    let twiddle = setup.dir.dir("twiddle");
    setup.files(
        &twiddle,
        &[
            ("KnapSaC.toml", &toml("twiddle", "")),
            ("src/Twiddle.sac", "module Twiddle;\n"),
        ],
    );
    write(
        &setup.project_dir.join("KnapSaC.toml"),
        &format!(
            "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n\n[dependencies]\nfft = {{ git = \"{}\", version = \"0.3\" }}\ntwiddle = {{ relative-path = \"../twiddle\" }}\n",
            fft.display()
        ),
    );
    setup.files(
        &setup.project_dir,
        &[(
            "src/Matrix.sac",
            "module Matrix;\nuse Fft: all;\nuse Window: all;\n",
        )],
    );
    let prepared = setup.prepare("seq", &[]);
    let locations = setup.build(&prepared, one()).unwrap();
    assert_eq!(locations[&id("twiddle", "Twiddle")], Location::Target);
    assert_eq!(locations[&id("fft", "Fft")], Location::Target);
    cached(&locations, &id("fft", "Window"));
    let compiles = setup.compiles();
    assert_eq!(compiles.len(), 1, "{compiles:?}");
    assert!(compiles[0].ends_with("/src/Window.sac"), "{compiles:?}");
}

#[test]
fn with_two_jobs_independent_modules_run_at_once_and_a_module_waits_for_those_that_it_uses() {
    let setup = Setup::new();
    // `Matrix` also uses `Plot`, which uses no module of a package.
    example_with(
        &setup,
        "module Twiddle;\n",
        "module Matrix;\nuse Fft: all;\nuse Plot: all;\nimport Utils: {f};\n",
    );
    let prepared = setup.prepare("seq", &[]);
    setup.dir.file("sac2c-delay", "0.5\n");
    setup
        .build(&prepared, NonZeroUsize::new(2).unwrap())
        .unwrap();
    let log = file_access::read_to_string(&setup.dir.join("sac2c-compiles.log")).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    let position = |event: &str, module: &str| {
        let suffix = format!("/src/{module}.sac");
        lines
            .iter()
            .position(|line| line.starts_with(event) && line.ends_with(&suffix))
            .unwrap_or_else(|| panic!("{event} {module}: {log}"))
    };
    assert_eq!(lines.len(), 6, "{log}");
    // `Plot` and `Twiddle` both start before either ends.
    assert!(position("start ", "Plot") < 2, "{log}");
    assert!(position("start ", "Twiddle") < 2, "{log}");
    // `Fft` starts only after `Twiddle` ends.
    assert!(
        position("start ", "Fft") > position("end ", "Twiddle"),
        "{log}"
    );
}

#[test]
fn another_target_or_option_gives_another_entry() {
    let setup = Setup::new();
    example(&setup);
    let twiddle =
        |locations: &BTreeMap<ModuleId, Location>| cached(locations, &id("fft", "Twiddle")).clone();
    let seq = setup.build(&setup.prepare("seq", &[]), one()).unwrap();
    assert_eq!(setup.compiles().len(), 2);

    // An option that only changes the output gives the same entries.
    let verbose = setup.build(&setup.prepare("seq", &["-v3"]), one()).unwrap();
    assert_eq!(twiddle(&verbose), twiddle(&seq));
    assert_eq!(setup.compiles(), Vec::<String>::new());

    let optimized = setup
        .build(&setup.prepare("seq", &["-O", "3"]), one())
        .unwrap();
    assert_ne!(twiddle(&optimized).key, twiddle(&seq).key);
    let compiles = setup.compiles();
    assert_eq!(compiles.len(), 2, "{compiles:?}");
    assert!(compiles[0].starts_with("-t seq -O 3 -o /"), "{compiles:?}");

    let threads = setup.build(&setup.prepare("mt_pth", &[]), one()).unwrap();
    assert_ne!(twiddle(&threads).key, twiddle(&seq).key);
    assert_ne!(twiddle(&threads).key, twiddle(&optimized).key);
    let compiles = setup.compiles();
    assert_eq!(compiles.len(), 2, "{compiles:?}");
    assert!(compiles[0].starts_with("-t mt_pth -o /"), "{compiles:?}");

    // `Fft`'s key changes with that of `Twiddle`.
    for other in [&optimized, &threads] {
        assert_ne!(
            cached(other, &id("fft", "Fft")).key,
            cached(&seq, &id("fft", "Fft")).key
        );
    }
}

#[test]
fn two_processes_that_need_the_same_module_build_it_once() {
    let setup = Setup::new();
    example(&setup);
    let prepared = setup.prepare("seq", &[]);
    setup.dir.file("sac2c-delay", "0.5\n");
    let results: Vec<_> = thread::scope(|scope| {
        let builds: Vec<_> = (0..2)
            .map(|_| scope.spawn(|| setup.build(&prepared, one())))
            .collect();
        builds
            .into_iter()
            .map(|build| build.join().unwrap())
            .collect()
    });
    let first = results[0].as_ref().unwrap();
    assert_eq!(results[1].as_ref().unwrap(), first);
    let compiles = setup.compiles();
    assert_eq!(compiles.len(), 2, "{compiles:?}");
    assert!(compiles[0].ends_with("/src/Twiddle.sac"), "{compiles:?}");
    assert!(compiles[1].ends_with("/src/Fft.sac"), "{compiles:?}");
}
