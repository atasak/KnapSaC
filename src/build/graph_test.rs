use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::build::graph::{
    GraphInputs, Links, ModuleGraph, ModuleId, Unit, Used, module_graph, project_units,
};
use crate::build::{BuildError, BuildIdentity};
use crate::cache::Cache;
use crate::file_access;
use crate::file_access::git::git_command;
use crate::git::{Git, run_git};
use crate::manifest::configuration::{Configuration, Package, PackagePath};
use crate::manifest::identifiers::{ExecutableName, ModuleName, PackageName};
use crate::output::Output;
use crate::resolution::choice::{Keep, choose_versions};
use crate::resolution::modules::check_modules;
use crate::sac2c::command_line::{CommandKind, split};
use crate::sac2c::{Sac2c, Sac2cError, Target};
use crate::testing::{TestDir, no_index, no_output};

/// Writes `contents` to `path`, with any missing parents.
pub(super) fn write(path: &Path, contents: &str) {
    file_access::create_dir_all(path.parent().unwrap()).unwrap();
    file_access::write(path, contents).unwrap();
}

fn package(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

fn module(name: &str) -> ModuleName {
    ModuleName::new(name).unwrap()
}

pub(super) fn id(package_name: &str, module_name: &str) -> ModuleId {
    ModuleId {
        package: package(package_name),
        module: module(module_name),
    }
}

/// A use of a module of a package.
fn uses(package_name: &str, module_name: &str) -> Used {
    Used::Module(id(package_name, module_name))
}

/// A test directory with a stand-in for `sac2c` for the target `seq`, which
/// finds the standard library's `StdIO` itself, and the project `matrix` in
/// `matrix/`.
pub(super) struct Setup {
    pub(super) dir: TestDir,
    output: Output,
    pub(super) sac2c: Sac2c,
    pub(super) project_dir: PathBuf,
}

impl Setup {
    pub(super) fn new() -> Self {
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
    pub(super) fn files(&self, dir: &Path, files: &[(&str, &str)]) {
        for (path, contents) in files {
            write(&dir.join(path), contents);
        }
    }

    /// A bare remote with `files`, tagged `v<version>`, which allows fetches
    /// with a filter.
    pub(super) fn remote(&self, name: &str, version: &str, files: &[(&str, &str)]) -> PathBuf {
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

    /// Writes the project's `KnapSaC.toml`.
    pub(super) fn project(&self, toml: &str) {
        write(&self.project_dir.join("KnapSaC.toml"), toml);
    }

    pub(super) fn cache_dir(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    /// The directory of the build, `target/seq/default/`.
    pub(super) fn build_dir(&self) -> PathBuf {
        self.project_dir.join("target/seq/default")
    }

    /// The module graph of the project for the target `seq` with the options
    /// of `words`, from `roots`, or from every unit of the project.
    pub(super) fn graph_from(
        &self,
        words: &[&str],
        roots: Option<Vec<Unit>>,
    ) -> Result<ModuleGraph, BuildError> {
        self.with_inputs(words, |inputs, cache, _| {
            let roots = roots.unwrap_or_else(|| project_units(inputs.project, inputs.packages));
            module_graph(inputs, &roots, &self.sac2c, cache, &self.output)
        })
    }

    /// Calls `f` with what the module graph of the project for the target
    /// `seq` with the options of `words` is made from, the cache and the
    /// output of `sac2c -t seq -prsc`.
    pub(super) fn with_inputs<T>(
        &self,
        words: &[&str],
        f: impl FnOnce(&GraphInputs<'_>, &Cache, &[u8]) -> T,
    ) -> T {
        self.with_inputs_for("seq", words, f)
    }

    /// [`Setup::with_inputs`] for the target `target`, with the same build
    /// directory.
    pub(super) fn with_inputs_for<T>(
        &self,
        target: &str,
        words: &[&str],
        f: impl FnOnce(&GraphInputs<'_>, &Cache, &[u8]) -> T,
    ) -> T {
        let file = self.project_dir.join("KnapSaC.toml");
        let text = file_access::read_to_string(&file).unwrap();
        let project: Package = Configuration::parse(&text, &file).unwrap().package.unwrap();
        let git = Git::new(&self.output);
        let cache = Cache::open(&self.cache_dir(), &self.output).unwrap();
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
        let build_dir = self.build_dir();
        let inputs = GraphInputs {
            project_dir: &self.project_dir,
            project: &project,
            lock: &lock,
            packages: &packages,
            found: &found,
            identity: &identity,
            options: &options,
            build_dir: &build_dir,
        };
        f(&inputs, &cache, &configuration)
    }

    /// The module graph of every unit of the project.
    fn graph(&self, words: &[&str]) -> Result<ModuleGraph, BuildError> {
        self.graph_from(words, None)
    }

    /// The calls of `sac2c -M` since the last call of this function, each
    /// with its arguments.
    pub(super) fn scans(&self) -> Vec<String> {
        let log = self.dir.join("sac2c-calls.log");
        let text = file_access::read_to_string(&log).unwrap_or_default();
        let _ = file_access::remove_file(&log);
        text.lines()
            .filter(|line| line.contains(" -M "))
            .map(String::from)
            .collect()
    }

    /// The scan entries in the cache, relative to `scan/`.
    pub(super) fn scan_entries(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut dirs = vec![self.cache_dir().join("scan")];
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = file_access::read_dir(&dir) else {
                continue;
            };
            for path in entries {
                if file_access::metadata(&path).unwrap().is_dir() {
                    dirs.push(path);
                } else {
                    let relative = path.strip_prefix(self.cache_dir().join("scan"));
                    found.push(relative.unwrap().to_path_buf());
                }
            }
        }
        found.sort();
        found
    }
}

/// The `KnapSaC.toml` of the package `name` with the library `src` and the
/// lines of `rest` after it.
pub(super) fn toml(name: &str, rest: &str) -> String {
    format!("[package]\nname = \"{name}\"\n\n[library]\ndirs = \"src\"\n\n{rest}")
}

/// The project of the design's example: `matrix` with `Matrix` and, in a
/// subdirectory, `Solve`, the executable `bench`, the dependency `fft` with
/// `Fft`, `Twiddle` and `Plot`, and the path dependency `utils` with `Utils`.
/// `plot` is the contents of `Plot.sac`.
fn example(setup: &Setup, plot: &str) -> PathBuf {
    let fft = setup.remote(
        "fft",
        "0.3.2",
        &[
            ("KnapSaC.toml", &toml("fft", "")),
            ("src/Fft.sac", "module Fft;\nuse Twiddle: all;\n"),
            ("src/Twiddle.sac", "module Twiddle;\n"),
            ("src/Plot.sac", plot),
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
    setup.project(&format!(
        "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src/linalg\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n\n[dependencies]\nfft = {{ git = \"{}\", version = \"0.3\" }}\nutils = {{ relative-path = \"../utils\" }}\n",
        fft.display()
    ));
    setup.files(
        &setup.project_dir,
        &[
            (
                "src/linalg/Matrix.sac",
                "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n",
            ),
            (
                "src/linalg/solve/Solve.sac",
                "module Solve;\nuse Matrix: all;\n",
            ),
            ("src/bench.sac", "use Solve: all;\nuse StdIO: all;\n"),
        ],
    );
    fft
}

#[test]
fn the_graph_of_the_design_s_example() {
    let setup = Setup::new();
    example(&setup, "module Plot;\nuse StdIO: all;\n");
    let graph = setup.graph(&[]).unwrap();

    let expected: BTreeMap<ModuleId, BTreeSet<Used>> = [
        (id("fft", "Fft"), BTreeSet::from([uses("fft", "Twiddle")])),
        (id("fft", "Twiddle"), BTreeSet::new()),
        (
            id("matrix", "Matrix"),
            BTreeSet::from([uses("fft", "Fft"), uses("utils", "Utils")]),
        ),
        (
            id("matrix", "Solve"),
            BTreeSet::from([uses("matrix", "Matrix")]),
        ),
        (
            id("utils", "Utils"),
            BTreeSet::from([Used::Found(module("StdIO"))]),
        ),
    ]
    .into();
    // `Plot` is used by nothing, so it is not in the graph.
    assert_eq!(graph.modules, expected);
    let bench = ExecutableName::new("bench").unwrap();
    assert_eq!(
        graph.executables,
        BTreeMap::from([(
            bench,
            BTreeSet::from([uses("matrix", "Solve"), Used::Found(module("StdIO"))])
        )])
    );

    // `Solve` is found by its name alone, in a subdirectory of the library.
    let p = setup.project_dir.display();
    let scans = setup.scans();
    for file in [
        format!("{p}/src/linalg/Matrix.sac"),
        format!("{p}/src/linalg/solve/Solve.sac"),
        format!("{p}/src/bench.sac"),
        format!("{}/src/Utils.sac", setup.dir.join("utils").display()),
    ] {
        assert!(
            scans.contains(&format!("-t seq -M {file}")),
            "{file}: {scans:?}"
        );
    }
    // The scan entry of `fft` has all three modules, also `Plot`.
    assert_eq!(scans.len(), 7, "{scans:?}");
    for name in ["Fft", "Plot", "Twiddle"] {
        let suffix = format!("/src/{name}.sac");
        assert!(
            scans
                .iter()
                .any(|scan| scan.starts_with("-t seq -M ") && scan.ends_with(&suffix)),
            "{name}: {scans:?}"
        );
    }
    let entries = setup.scan_entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    let entry = file_access::read_to_string(&setup.cache_dir().join("scan").join(&entries[0]));
    assert_eq!(
        entry.unwrap(),
        "[Fft]\nuses = [\"Twiddle\"]\nobjects = []\nlibraries = []\n\n[Plot]\nuses = [\"StdIO\"]\nobjects = []\nlibraries = []\n\n[Twiddle]\nuses = []\nobjects = []\nlibraries = []\n"
    );
    assert!(
        entries[0].to_string_lossy().starts_with("fft-"),
        "the package key: {entries:?}"
    );

    // The calls in the project ran in `work/1/`, and those of the scan entry
    // in its `.cwd`, and both are removed.
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    let work = setup.build_dir().join("work/1");
    assert!(log.contains(&format!("{}\n", work.display())), "{log}");
    let cwd = setup
        .cache_dir()
        .join("tmp/scan")
        .join(format!("{}.cwd", entries[0].display()));
    assert!(log.contains(&format!("{}\n", cwd.display())), "{log}");
    assert!(!file_access::exists(&work).unwrap());
    assert!(!file_access::exists(&cwd).unwrap());

    // The results in `target/` are kept next to the fingerprints.
    let fingerprints = setup.build_dir().join("fingerprints");
    for path in [
        "modules/matrix/Matrix.toml",
        "modules/matrix/Solve.toml",
        "modules/utils/Utils.toml",
        "bin/bench.toml",
    ] {
        assert!(
            file_access::exists(&fingerprints.join(path)).unwrap(),
            "{path}"
        );
    }
    let solve = file_access::read_to_string(&fingerprints.join("modules/matrix/Solve.toml"));
    assert!(
        solve
            .unwrap()
            .ends_with("\nuses = [\"Matrix\"]\nobjects = []\nlibraries = []\n"),
        "the modules from -M"
    );
    assert!(!file_access::exists(&fingerprints.join("modules/fft")).unwrap());
}

#[test]
fn objects_and_libraries_are_kept_in_a_scan_entry_and_a_fingerprint_file() {
    let setup = Setup::new();
    let fft = setup.remote(
        "fft",
        "0.3.2",
        &[
            ("KnapSaC.toml", &toml("fft", "")),
            (
                "src/Twiddle.sac",
                "module Twiddle;\n#pragma linkobj \"twiddle.o\"\n#pragma linkobj \"c/fast.o\"\n#pragma linkwith \"m\"\n",
            ),
        ],
    );
    setup.project(&toml(
        "matrix",
        &format!(
            "[dependencies]\nfft = {{ git = \"{}\", version = \"0.3\" }}\n",
            fft.display()
        ),
    ));
    setup.files(
        &setup.project_dir,
        &[(
            "src/Matrix.sac",
            "module Matrix;\nuse Twiddle: all;\n#pragma linkwith \"lapack\"\n#pragma linkwith \"blas\"\n",
        )],
    );
    let graph = setup.graph(&[]).unwrap();
    let links = |unit: Unit| graph.links[&unit].clone();
    assert_eq!(
        links(Unit::Module(id("fft", "Twiddle"))),
        Links {
            objects: vec!["c/fast.o".to_string(), "twiddle.o".to_string()],
            libraries: vec!["m".to_string()],
        }
    );
    assert_eq!(
        links(Unit::Module(id("matrix", "Matrix"))),
        Links {
            objects: Vec::new(),
            libraries: vec!["blas".to_string(), "lapack".to_string()],
        }
    );

    let entry = setup
        .cache_dir()
        .join("scan")
        .join(&setup.scan_entries()[0]);
    assert_eq!(
        file_access::read_to_string(&entry).unwrap(),
        "[Twiddle]\nuses = []\nobjects = [\"c/fast.o\", \"twiddle.o\"]\nlibraries = [\"m\"]\n"
    );
    let fingerprint = setup
        .build_dir()
        .join("fingerprints/modules/matrix/Matrix.toml");
    let text = file_access::read_to_string(&fingerprint).unwrap();
    assert!(
        text.ends_with(
            "\nuses = [\"Twiddle\"]\nobjects = []\nlibraries = [\"blas\", \"lapack\"]\n"
        ),
        "{text}"
    );

    // Both are read back without calling `sac2c -M`.
    setup.scans();
    assert_eq!(setup.graph(&[]).unwrap(), graph);
    assert_eq!(setup.scans(), Vec::<String>::new());
}

#[test]
fn only_what_the_roots_need_is_scanned() {
    let setup = Setup::new();
    example(&setup, "module Plot;\n");
    let bench = Unit::Executable(ExecutableName::new("bench").unwrap());
    let roots = vec![Unit::Module(id("utils", "Utils"))];
    let graph = setup.graph_from(&[], Some(roots)).unwrap();
    assert_eq!(
        graph.modules.keys().collect::<Vec<_>>(),
        [&id("utils", "Utils")]
    );
    assert!(graph.executables.is_empty());
    let scans = setup.scans();
    assert_eq!(scans.len(), 1, "{scans:?}");
    assert!(setup.scan_entries().is_empty());

    let graph = setup.graph_from(&[], Some(vec![bench])).unwrap();
    assert_eq!(graph.modules.len(), 5);
    assert_eq!(graph.executables.len(), 1);
}

#[test]
fn a_scan_entry_and_an_unchanged_file_are_not_scanned_again() {
    let setup = Setup::new();
    example(&setup, "module Plot;\n");
    let first = setup.graph(&[]).unwrap();
    assert_eq!(setup.scans().len(), 7);
    let entries = setup.scan_entries();

    let second = setup.graph(&[]).unwrap();
    assert_eq!(second, first);
    assert_eq!(setup.scans(), Vec::<String>::new());
    assert_eq!(setup.scan_entries(), entries);

    // A changed file is scanned again, and only that one.
    let utils = setup.dir.join("utils").join("src/Utils.sac");
    write(&utils, "module Utils;\n");
    let third = setup.graph(&[]).unwrap();
    assert_eq!(setup.scans(), [format!("-t seq -M {}", utils.display())]);
    assert_eq!(third.modules[&id("utils", "Utils")], BTreeSet::new());

    // A file changed back is scanned again too, because its result was
    // replaced.
    write(&utils, "module Utils;\nuse StdIO: all;\n");
    assert_eq!(setup.graph(&[]).unwrap(), first);
    assert_eq!(setup.scans().len(), 1);
}

#[test]
fn another_option_scans_everything_again_but_one_that_only_changes_the_output_does_not() {
    let setup = Setup::new();
    example(&setup, "module Plot;\n");
    setup.graph(&[]).unwrap();
    setup.scans();

    setup.graph(&["-v", "3", "-printstart", "1"]).unwrap();
    assert_eq!(setup.scans(), Vec::<String>::new());
    assert_eq!(setup.scan_entries().len(), 1);

    setup.graph(&["-v3", "-DFOO", "-O", "3"]).unwrap();
    let scans = setup.scans();
    assert_eq!(scans.len(), 7, "{scans:?}");
    for scan in &scans {
        assert!(scan.starts_with("-t seq -DFOO -O 3 -M /"), "{scan}");
    }
    assert_eq!(setup.scan_entries().len(), 2);
}

#[test]
fn a_package_called_bin_with_a_module_named_like_an_executable_does_not_clash() {
    let setup = Setup::new();
    let bin = setup.dir.dir("bin");
    setup.files(
        &bin,
        &[
            ("KnapSaC.toml", &toml("bin", "")),
            ("src/bench.sac", "module bench;\nuse StdIO: all;\n"),
        ],
    );
    setup.project(
        "[package]\nname = \"matrix\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/main.sac\"\n\n[dependencies]\nbin = { relative-path = \"../bin\" }\n",
    );
    setup.files(&setup.project_dir, &[("src/main.sac", "use bench: all;\n")]);
    let graph = setup.graph(&[]).unwrap();
    assert_eq!(
        graph.modules,
        BTreeMap::from([(
            id("bin", "bench"),
            BTreeSet::from([Used::Found(module("StdIO"))])
        )])
    );
    let fingerprints = setup.build_dir().join("fingerprints");
    let module_file = file_access::read_to_string(&fingerprints.join("modules/bin/bench.toml"));
    let executable_file = file_access::read_to_string(&fingerprints.join("bin/bench.toml"));
    assert!(module_file.unwrap().contains("\nuses = [\"StdIO\"]\n"));
    assert!(executable_file.unwrap().contains("\nuses = [\"bench\"]\n"));
}

#[test]
fn a_failed_scan_in_a_scan_entry_is_an_error_only_when_the_module_is_used() {
    let setup = Setup::new();
    example(&setup, "module Plot;\n#error Plot needs a display\n");
    // Nothing uses `Plot`.
    setup.graph(&[]).unwrap();
    let entries = setup.scan_entries();
    let entry = file_access::read_to_string(&setup.cache_dir().join("scan").join(&entries[0]));
    let entry = entry.unwrap();
    assert!(
        entry.contains(
            "[Plot]\nexit-code = 1\noutput = \"\"\"\n#error Plot needs a display\n\"\"\"\n"
        ),
        "the failure is recorded: {entry}"
    );
    setup.scans();

    // Now `Matrix` uses `Plot`.
    let matrix = setup.project_dir.join("src/linalg/Matrix.sac");
    write(&matrix, "module Matrix;\nuse Fft: all;\nuse Plot: all;\n");
    let check = |error: BuildError| {
        let BuildError::ScanFailed {
            unit,
            command,
            exit_code,
            output,
        } = &error
        else {
            panic!("{error:?}");
        };
        assert_eq!(unit, "module Plot in package fft");
        assert!(command.starts_with("sac2c -t seq -M /"), "{command}");
        assert!(command.ends_with("/src/Plot.sac"), "{command}");
        assert_eq!(*exit_code, 1);
        assert_eq!(output, "#error Plot needs a display\n");
        assert_eq!(error.details(), ["#error Plot needs a display"]);
        assert!(
            error
                .to_string()
                .starts_with("module Plot in package fft cannot be scanned: `sac2c -t seq -M /"),
            "{error}"
        );
        assert!(error.to_string().ends_with("` failed with exit code 1"));
    };
    check(setup.graph(&[]).unwrap_err());
    // Only `Matrix.sac` was scanned again.
    assert_eq!(setup.scans(), [format!("-t seq -M {}", matrix.display())]);
    // A later graph gives the same error without calling `sac2c`.
    check(setup.graph(&[]).unwrap_err());
    assert_eq!(setup.scans(), Vec::<String>::new());
}

#[test]
fn a_scan_stopped_by_a_signal_is_an_error_at_once_and_makes_no_scan_entry() {
    let setup = Setup::new();
    example(&setup, "module Plot;\n#signal\n");
    for _ in 0..2 {
        let error = setup.graph(&[]).unwrap_err();
        let BuildError::Sac2c(Sac2cError::Failed {
            command, status, ..
        }) = &error
        else {
            panic!("{error:?}");
        };
        assert!(command.ends_with("/src/Plot.sac"), "{command}");
        assert_eq!(status.code(), None);
        assert!(setup.scan_entries().is_empty());
        let tmp = file_access::read_dir(&setup.cache_dir().join("tmp/scan")).unwrap_or_default();
        let leftovers: Vec<_> = tmp
            .iter()
            .flat_map(|dir| file_access::read_dir(dir).unwrap())
            .flat_map(|dir| file_access::read_dir(&dir).unwrap())
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        // Each command calls `sac2c -M` again.
        let scans = setup.scans();
        assert!(
            scans.iter().any(|scan| scan.ends_with("/src/Plot.sac")),
            "{scans:?}"
        );
    }
}

#[test]
fn a_failed_scan_in_target_is_an_error_at_once() {
    let setup = Setup::new();
    example(&setup, "module Plot;\n");
    let utils = setup.dir.join("utils").join("src/Utils.sac");
    write(&utils, "module Utils;\n#error broken\n");
    for _ in 0..2 {
        let error = setup.graph(&[]).unwrap_err();
        assert!(
            matches!(&error, BuildError::ScanFailed { unit, exit_code: 1, output, .. }
                if unit == "module Utils in package utils" && output == "#error broken\n"),
            "{error:?}"
        );
        let fingerprint = setup
            .build_dir()
            .join("fingerprints/modules/utils/Utils.toml");
        assert!(!file_access::exists(&fingerprint).unwrap());
        assert!(
            setup
                .scans()
                .contains(&format!("-t seq -M {}", utils.display()))
        );
    }
}

/// The project `matrix` with the module `Solve` in the path dependency
/// `solvers`, which uses the modules in `solve`, and the path dependency
/// `blas` with the module `Blas`.
fn solvers(setup: &Setup, solve: &str) {
    for (name, module_name) in [("solvers", "Solve"), ("blas", "Blas")] {
        let dir = setup.dir.dir(name);
        let contents = if name == "solvers" {
            format!("module Solve;\n{solve}")
        } else {
            "module Blas;\n".to_string()
        };
        setup.files(
            &dir,
            &[
                ("KnapSaC.toml", &toml(name, "")),
                (&format!("src/{module_name}.sac"), &contents),
            ],
        );
    }
    setup.project(&toml(
        "matrix",
        "[dependencies]\nsolvers = { relative-path = \"../solvers\" }\nblas = { relative-path = \"../blas\" }\n",
    ));
    setup.files(
        &setup.project_dir,
        &[("src/Matrix.sac", "module Matrix;\nuse Solve: all;\n")],
    );
}

#[test]
fn a_module_of_a_package_that_is_not_declared_is_an_error() {
    let setup = Setup::new();
    solvers(&setup, "use Blas: all;\n");
    let error = setup.graph(&[]).unwrap_err();
    assert!(
        matches!(&error, BuildError::NotDeclared { module, package, .. }
            if module.as_str() == "Blas" && package.as_str() == "solvers"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "module Solve in package solvers uses Blas, which solvers does not declare"
    );
    assert_eq!(
        error.details(),
        [
            "Blas is in package blas (matrix → blas)",
            "Add blas to the [dependencies] of solvers."
        ]
    );
}

#[test]
fn a_module_that_no_package_provides_is_an_error() {
    let setup = Setup::new();
    solvers(&setup, "use Lapack: all;\n");
    let error = setup.graph(&[]).unwrap_err();
    assert!(
        matches!(&error, BuildError::NotProvided { module, .. } if module.as_str() == "Lapack"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "module Solve in package solvers uses Lapack, which no package provides"
    );
    assert_eq!(
        error.details(),
        [
            "src/Solve.sac",
            "No dependency of solvers has a module Lapack, and sac2c does not find one."
        ]
    );

    // An executable names itself so.
    setup.project(&format!(
        "{}[[executable]]\nname = \"bench\"\nmain = \"bin/bench.sac\"\n",
        toml("matrix", "")
    ));
    setup.files(
        &setup.project_dir,
        &[("bin/bench.sac", "use Lapack: all;\n")],
    );
    let roots = vec![Unit::Executable(ExecutableName::new("bench").unwrap())];
    let error = setup.graph_from(&[], Some(roots)).unwrap_err();
    assert_eq!(
        error.to_string(),
        "executable bench in package matrix uses Lapack, which no package provides"
    );
    assert_eq!(error.details()[0], "bin/bench.sac");
}

/// The project `matrix` with the modules `Matrix`, which uses `Utils`, and
/// `Base`, whose file is `base`, and the path dependency `utils`, which
/// depends on `matrix`, with `Utils`, which uses `Base`.
fn packages_in_a_cycle(setup: &Setup, base: &str) {
    let utils = setup.dir.dir("utils");
    setup.files(
        &utils,
        &[
            (
                "KnapSaC.toml",
                &toml(
                    "utils",
                    "[dependencies]\nmatrix = { relative-path = \"../matrix\" }\n",
                ),
            ),
            ("src/Utils.sac", "module Utils;\nuse Base: all;\n"),
        ],
    );
    setup.project(&toml(
        "matrix",
        "[dependencies]\nutils = { relative-path = \"../utils\" }\n",
    ));
    setup.files(
        &setup.project_dir,
        &[
            ("src/Matrix.sac", "module Matrix;\nuse Utils: all;\n"),
            ("src/Base.sac", base),
        ],
    );
}

#[test]
fn packages_in_a_cycle_without_a_cycle_between_their_modules_are_accepted() {
    let setup = Setup::new();
    packages_in_a_cycle(&setup, "module Base;\n");
    let graph = setup.graph(&[]).unwrap();
    assert_eq!(
        graph.modules,
        BTreeMap::from([
            (id("matrix", "Base"), BTreeSet::new()),
            (
                id("matrix", "Matrix"),
                BTreeSet::from([uses("utils", "Utils")])
            ),
            (
                id("utils", "Utils"),
                BTreeSet::from([uses("matrix", "Base")])
            ),
        ])
    );
}

#[test]
fn a_cycle_between_modules_is_an_error() {
    let setup = Setup::new();
    packages_in_a_cycle(&setup, "module Base;\nuse Matrix: all;\n");
    let error = setup.graph(&[]).unwrap_err();
    assert!(matches!(error, BuildError::Cycle { .. }), "{error:?}");
    assert_eq!(error.to_string(), "modules depend on each other in a cycle");
    assert_eq!(
        error.details(),
        [
            "Base (package matrix) uses Matrix (package matrix)",
            "Matrix (package matrix) uses Utils (package utils)",
            "Utils (package utils) uses Base (package matrix)",
        ]
    );
}

#[test]
fn an_invalid_scan_entry_is_an_error() {
    let setup = Setup::new();
    example(&setup, "module Plot;\n");
    setup.graph(&[]).unwrap();
    let entry = setup
        .cache_dir()
        .join("scan")
        .join(&setup.scan_entries()[0]);
    let empty = "uses = []\nobjects = []\nlibraries = []\n";
    for (text, problem) in [
        (
            format!("[Fft]\n{empty}"),
            "it does not have the module Plot",
        ),
        (
            format!(
                "[Fft]\n{empty}[Plot]\n{empty}[Twiddle]\nuses = [1]\nobjects = []\nlibraries = []\n"
            ),
            "`Twiddle.uses` is not a list of modules",
        ),
        (
            format!(
                "[Fft]\n{empty}[Plot]\n{empty}[Twiddle]\nuses = []\nobjects = [1]\nlibraries = []\n"
            ),
            "`Twiddle.objects` is not a list of strings",
        ),
        (
            format!("[Fft]\n{empty}[Plot]\n{empty}[Twiddle]\nuses = []\nobjects = []\n"),
            "`Twiddle.libraries` is not a list of strings",
        ),
        (
            format!("[Fft]\n{empty}[Plot]\n{empty}[Twiddle]\n{empty}[Other]\n{empty}"),
            "`Other` is not a module of the package",
        ),
        (
            format!("[Fft]\n{empty}[Plot]\nexit-code = 1\n[Twiddle]\n{empty}"),
            "`Plot` has other fields than a scan",
        ),
        (
            format!("[Fft]\n{empty}[Plot]\n{empty}other = 1\n[Twiddle]\n{empty}"),
            "`Plot` has other fields than a scan",
        ),
    ] {
        file_access::write(&entry, text.as_str()).unwrap();
        let error = setup.graph(&[]).unwrap_err();
        assert!(
            matches!(&error, BuildError::InvalidScanEntry { path, problem: found }
                if *path == entry && found == problem),
            "{text}: {error:?}"
        );
    }
}

#[test]
fn the_project_s_units_are_its_modules_and_executables() {
    let setup = Setup::new();
    example(&setup, "module Plot;\n");
    let file = setup.project_dir.join("KnapSaC.toml");
    let text = file_access::read_to_string(&file).unwrap();
    let project = Configuration::parse(&text, &file).unwrap().package.unwrap();
    let mut packages = BTreeMap::new();
    let modules = [
        ("Matrix", "src/linalg/Matrix.sac"),
        ("Solve", "src/linalg/solve/Solve.sac"),
    ]
    .into_iter()
    .map(|(name, path)| (module(name), PackagePath::new(path).unwrap()))
    .collect();
    packages.insert(
        package("matrix"),
        crate::resolution::modules::BuildPackage {
            dir: setup.project_dir.clone(),
            package: project.clone(),
            modules,
        },
    );
    assert_eq!(
        project_units(&project, &packages),
        [
            Unit::Module(id("matrix", "Matrix")),
            Unit::Module(id("matrix", "Solve")),
            Unit::Executable(ExecutableName::new("bench").unwrap()),
        ]
    );
}
