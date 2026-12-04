use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use crate::cache::keys::RepoKey;
use crate::cache::{Cache, Entry, Use};
use crate::file_access;
use crate::file_access::git::git_command;
use crate::git::{Git, run_git};
use crate::manifest::configuration::{Configuration, Package};
use crate::manifest::identifiers::PackageName;
use crate::manifest::lock_file::{LockFile, PackageKind};
use crate::output::Output;
use crate::resolution::ResolutionError;
use crate::resolution::choice::{Keep, choose_versions};
use crate::resolution::modules::{BuildPackage, check_found_modules, check_modules};
use crate::sac2c::{FoundModules, Sac2c, Target};
use crate::testing::{TestDir, no_index, no_output};

/// A `KnapSaC.toml` of the package `name` with the library `dirs`, whose
/// `[dependencies]` are `dependencies`, one per line.
fn toml(name: &str, dirs: &str, dependencies: &[String]) -> String {
    format!(
        "[package]\nname = \"{name}\"\n\n[library]\ndirs = \"{dirs}\"\n\n[dependencies]\n{}",
        dependencies
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    )
}

/// A dependency on `name` from the repository `remote` with the requirement
/// `requirement`.
fn requires(name: &str, remote: &Path, requirement: &str) -> String {
    format!(
        "{name} = {{ git = \"{}\", version = \"{requirement}\" }}",
        remote.display()
    )
}

/// Creates a bare remote that allows fetches with a filter, with one empty
/// commit.
fn remote(dir: &TestDir, name: &str) -> PathBuf {
    let remote = dir.bare_remote(name, &[]);
    run_git(git_command().arg("--git-dir").arg(&remote).args([
        "config",
        "uploadpack.allowFilter",
        "true",
    ]))
    .unwrap();
    remote
}

/// Commits `files` on top of `remote`, and tags the commit `v<version>`.
fn release(dir: &TestDir, remote: &Path, version: &str, files: &[(&str, &str)]) {
    dir.new_commit(remote, files);
    dir.tag(remote, &format!("v{version}"), false);
}

/// What a test needs: the test directory with the project `matrix`, whose
/// library is `src` with the module `Matrix`.
struct Setup {
    dir: TestDir,
    output: Output,
    project_dir: PathBuf,
}

impl Setup {
    fn new() -> Self {
        let dir = TestDir::new();
        let project_dir = dir.dir("matrix");
        write(&project_dir.join("src/Matrix.sac"), "module Matrix;");
        Setup {
            dir,
            output: no_output(),
            project_dir,
        }
    }

    /// The project with `dependencies`.
    fn project(&self, dependencies: &[String]) -> Package {
        let file = self.project_dir.join("KnapSaC.toml");
        Configuration::parse(&toml("matrix", "src", dependencies), &file)
            .unwrap()
            .package
            .unwrap()
    }

    fn cache(&self) -> Cache {
        Cache::open(&self.dir.path().join("cache"), &self.output).unwrap()
    }

    /// Chooses the versions of the project `project`.
    fn choose(&self, project: &Package) -> LockFile {
        let git = Git::new(&self.output);
        choose_versions(
            &self.project_dir,
            project,
            Keep::Nothing,
            &git,
            &self.cache(),
            &no_index(),
            &self.output,
        )
        .unwrap()
    }

    /// Checks the modules of the project `project` with the versions `lock`.
    fn check(
        &self,
        project: &Package,
        lock: &LockFile,
    ) -> Result<BTreeMap<PackageName, BuildPackage>, ResolutionError> {
        let git = Git::new(&self.output);
        check_modules(
            &self.project_dir,
            project,
            lock,
            &git,
            &self.cache(),
            &self.output,
        )
    }
}

impl Setup {
    /// The modules that a stand-in for `sac2c` finds, with
    /// `TREE_OUTPUTDIR` `<test dir>/sac2c-trees` and the trees `trees` in
    /// it, and the directory of the trees. A test directory has room for one
    /// stand-in.
    fn found(&self, trees: &[&str]) -> (FoundModules, PathBuf) {
        let output_dir = self.dir.join("sac2c-trees");
        let tree_dir = output_dir.join("tree/host/seq");
        file_access::create_dir_all(&tree_dir).unwrap();
        for tree in trees {
            write(&tree_dir.join(tree), "");
        }
        let sac2c = self.dir.sac2c(&[
            ("TREE_OUTPUTDIR", output_dir.to_str().unwrap()),
            ("TREEPATH", ""),
            ("TARGET_ENV", "host"),
            ("SBI", "seq"),
            ("VARIANT", ""),
            ("TREE_DLLEXT", ".so"),
        ]);
        let found = Sac2c::new(sac2c, None)
            .found_modules(
                &Target::new("seq").unwrap(),
                &self.dir.join("work"),
                &no_output(),
            )
            .unwrap();
        (found, tree_dir)
    }

    /// Checks the modules of the project `project` with the versions `lock`
    /// against those that `sac2c` finds, `found`.
    fn check_found(
        &self,
        project: &Package,
        lock: &LockFile,
        found: &FoundModules,
    ) -> Result<(), ResolutionError> {
        let packages = self.check(project, lock).unwrap();
        check_found_modules(project, lock, &packages, found)
    }
}

/// Writes the file `path`, with its directories.
fn write(path: &Path, contents: &str) {
    file_access::create_dir_all(path.parent().unwrap()).unwrap();
    file_access::write(path, contents).unwrap();
}

fn name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

#[test]
fn a_module_in_two_packages_names_both_with_their_chains() {
    let setup = Setup::new();
    let (fft, solvers, fastfourier) = (
        remote(&setup.dir, "fft"),
        remote(&setup.dir, "solvers"),
        remote(&setup.dir, "fastfourier"),
    );
    release(
        &setup.dir,
        &fft,
        "0.3.2",
        &[
            ("KnapSaC.toml", &toml("fft", "src", &[])),
            ("src/Fft.sac", "module Fft;"),
        ],
    );
    release(
        &setup.dir,
        &fastfourier,
        "1.0.0",
        &[
            ("KnapSaC.toml", &toml("fastfourier", "lib", &[])),
            ("lib/Fft.sac", "module Fft;"),
        ],
    );
    let solvers_toml = toml(
        "solvers",
        "src",
        &[requires("fastfourier", &fastfourier, "1")],
    );
    release(
        &setup.dir,
        &solvers,
        "1.0.0",
        &[
            ("KnapSaC.toml", &solvers_toml),
            ("src/Solve.sac", "module Solve;"),
        ],
    );
    let project = setup.project(&[
        requires("fft", &fft, "0.3"),
        requires("solvers", &solvers, "1"),
    ]);
    let lock = setup.choose(&project);
    let error = setup.check(&project, &lock).unwrap_err();
    assert!(
        matches!(error, ResolutionError::ModuleClash { .. }),
        "{error:?}"
    );
    assert_eq!(error.to_string(), "module Fft is in two packages");
    assert_eq!(
        error.details(),
        [
            "fft 0.3.2, src/Fft.sac            (matrix → fft)",
            "fastfourier 1.0.0, lib/Fft.sac    (matrix → solvers → fastfourier)",
            "A build can use only one module called Fft. You can:",
            "- remove or replace a dependency at the top of a chain: fft or solvers in matrix;",
            "- require another version with \"=\", if one is known not to have this module;",
            "- ask a maintainer to rename the module.",
        ]
    );
}

#[test]
fn modules_that_differ_only_in_case_clash_and_both_forms_are_named() {
    let setup = Setup::new();
    let (fft, fastfourier) = (remote(&setup.dir, "fft"), remote(&setup.dir, "fastfourier"));
    release(
        &setup.dir,
        &fft,
        "0.3.2",
        &[
            ("KnapSaC.toml", &toml("fft", "src", &[])),
            ("src/Fft.sac", "module Fft;"),
        ],
    );
    release(
        &setup.dir,
        &fastfourier,
        "1.0.0",
        &[
            ("KnapSaC.toml", &toml("fastfourier", "src", &[])),
            ("src/FFT.sac", "module FFT;"),
        ],
    );
    let project = setup.project(&[
        requires("fft", &fft, "0.3"),
        requires("fastfourier", &fastfourier, "1"),
    ]);
    let lock = setup.choose(&project);
    let error = setup.check(&project, &lock).unwrap_err();
    assert!(
        matches!(error, ResolutionError::ModuleClash { .. }),
        "{error:?}"
    );
    // Both are direct dependencies, so the lower name comes first.
    assert_eq!(
        error.to_string(),
        "module FFT (also Fft) is in two packages"
    );
    assert_eq!(
        error.details(),
        [
            "fastfourier 1.0.0, src/FFT.sac    (matrix → fastfourier)",
            "fft 0.3.2, src/Fft.sac            (matrix → fft)",
            "A build can use only one module called FFT. You can:",
            "- remove or replace a dependency at the top of a chain: fastfourier or fft in matrix;",
            "- require another version with \"=\", if one is known not to have this module;",
            "- ask a maintainer to rename the module.",
        ]
    );
}

#[test]
fn a_dependency_on_a_package_with_only_an_executable_is_an_error_with_its_chain() {
    let setup = Setup::new();
    let (solvers, tool) = (remote(&setup.dir, "solvers"), remote(&setup.dir, "tool"));
    let tool_toml =
        "[package]\nname = \"tool\"\n\n[[executable]]\nname = \"tool\"\nmain = \"main.sac\"\n";
    release(
        &setup.dir,
        &tool,
        "1.0.0",
        &[
            ("KnapSaC.toml", tool_toml),
            ("main.sac", "int main() { return 0; }"),
        ],
    );
    let solvers_toml = toml("solvers", "src", &[requires("tool", &tool, "1")]);
    release(
        &setup.dir,
        &solvers,
        "1.0.0",
        &[
            ("KnapSaC.toml", &solvers_toml),
            ("src/Solve.sac", "module Solve;"),
        ],
    );
    let project = setup.project(&[requires("solvers", &solvers, "1")]);
    let lock = setup.choose(&project);
    let error = setup.check(&project, &lock).unwrap_err();
    assert!(
        matches!(error, ResolutionError::NoLibrary { .. }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "tool 1.0.0 has no library, so it cannot be a dependency"
    );
    assert_eq!(error.details(), ["matrix → solvers depends on tool"]);
    // The error comes from the `KnapSaC.toml`, before any source code is
    // downloaded.
    assert!(!setup.dir.path().join("cache/src").exists());
}

#[test]
fn a_module_added_to_a_path_dependency_while_the_lock_file_fits_is_found() {
    let setup = Setup::new();
    let utils = setup.dir.dir("utils");
    write(&utils.join("KnapSaC.toml"), &toml("utils", "src", &[]));
    write(&utils.join("src/Utils.sac"), "module Utils;");
    let project = setup.project(&["utils = { relative-path = \"../utils\" }".to_string()]);
    let lock = setup.choose(&project);

    let packages = setup.check(&project, &lock).unwrap();
    assert_eq!(packages[&name("utils")].dir, utils);
    let modules: Vec<String> = packages[&name("utils")]
        .modules
        .keys()
        .map(ToString::to_string)
        .collect();
    assert_eq!(modules, ["Utils"]);
    assert_eq!(packages[&name("matrix")].dir, setup.project_dir);

    // The same lock file, without choosing again.
    write(&utils.join("src/Matrix.sac"), "module Matrix;");
    let error = setup.check(&project, &lock).unwrap_err();
    assert!(
        matches!(error, ResolutionError::ModuleClash { .. }),
        "{error:?}"
    );
    assert_eq!(error.to_string(), "module Matrix is in two packages");
    assert_eq!(
        error.details(),
        [
            "matrix, src/Matrix.sac    (matrix)",
            "utils, src/Matrix.sac     (matrix → utils)",
            "A build can use only one module called Matrix. You can:",
            "- remove or replace a dependency at the top of a chain: utils in matrix;",
            "- ask a maintainer to rename the module.",
        ]
    );
}

#[test]
fn a_module_that_sac2c_finds_is_an_error_with_the_file_that_it_would_load() {
    let setup = Setup::new();
    let mathx = remote(&setup.dir, "mathx");
    release(
        &setup.dir,
        &mathx,
        "2.0.0",
        &[
            ("KnapSaC.toml", &toml("mathx", "src", &[])),
            ("src/Array.sac", "module Array;"),
            ("src/Mathx.sac", "module Mathx;"),
        ],
    );
    let project = setup.project(&[requires("mathx", &mathx, "2")]);
    let lock = setup.choose(&project);
    let (found, tree_dir) = setup.found(&["libArrayTree.so", "libStdIOTree.so"]);
    let error = setup.check_found(&project, &lock, &found).unwrap_err();
    assert!(
        matches!(&error, ResolutionError::FoundBySac2c { module, package, .. }
            if module.as_str() == "Array" && package.as_str() == "mathx"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "module Array in package mathx is also found by sac2c"
    );
    let loads = format!(
        "sac2c would load {}",
        tree_dir.join("libArrayTree.so").display()
    );
    assert_eq!(
        error.details(),
        [
            "mathx 2.0.0, src/Array.sac        (matrix → mathx)",
            loads.as_str(),
            "Ask the maintainer of mathx to rename the module.",
        ]
    );

    // Without the tree, from a stand-in in another test directory, the
    // build is fine.
    let setup_without = Setup::new();
    let (found, _) = setup_without.found(&["libStdIOTree.so"]);
    setup.check_found(&project, &lock, &found).unwrap();
}

#[test]
fn a_module_that_sac2c_finds_is_compared_without_case() {
    let setup = Setup::new();
    let utils = setup.dir.dir("utils");
    write(&utils.join("KnapSaC.toml"), &toml("utils", "src", &[]));
    write(&utils.join("src/array.sac"), "module array;");
    let project = setup.project(&["utils = { relative-path = \"../utils\" }".to_string()]);
    let lock = setup.choose(&project);
    let (found, tree_dir) = setup.found(&["libArrayTree.so"]);
    let error = setup.check_found(&project, &lock, &found).unwrap_err();
    assert_eq!(
        error.to_string(),
        "module array in package utils is also found by sac2c"
    );
    let loads = format!(
        "sac2c would load {}",
        tree_dir.join("libArrayTree.so").display()
    );
    assert_eq!(
        error.details(),
        [
            "utils, src/array.sac        (matrix → utils)",
            loads.as_str(),
            "Ask the maintainer of utils to rename the module.",
        ]
    );
}

#[test]
fn a_module_of_the_project_with_the_name_of_the_compilers_own_module_is_an_error() {
    let setup = Setup::new();
    write(
        &setup.project_dir.join("src/SacPrelude.sac"),
        "module SacPrelude;",
    );
    let project = setup.project(&[]);
    let lock = setup.choose(&project);
    let (found, _) = setup.found(&[]);
    let error = setup.check_found(&project, &lock, &found).unwrap_err();
    assert_eq!(
        error.to_string(),
        "module SacPrelude in package matrix is also found by sac2c"
    );
    assert_eq!(
        error.details(),
        [
            "matrix, src/SacPrelude.sac        (matrix)",
            "sac2c loads its own module sacprelude for every program",
            "Rename the module.",
        ]
    );
}

#[test]
fn the_source_code_of_a_package_from_git_is_downloaded_and_its_use_recorded() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(
        &setup.dir,
        &fft,
        "0.3.2",
        &[
            ("KnapSaC.toml", &toml("fft", "src", &[])),
            ("src/Fft.sac", "module Fft;"),
        ],
    );
    let project = setup.project(&[requires("fft", &fft, "0.3")]);
    let lock = setup.choose(&project);
    let packages = setup.check(&project, &lock).unwrap();
    let PackageKind::Repository(repository) = &lock.packages[&name("fft")].kind else {
        panic!("fft is from Git");
    };
    let entry = Entry::source(&RepoKey::new(&repository.git), &repository.commit);
    let cache = setup.cache();
    assert_eq!(packages[&name("fft")].dir, cache.entry_path(&entry));
    assert!(cache.entry_path(&entry).join("src/Fft.sac").is_file());
    assert!(cache.use_path(&entry, Use::Used).is_file());
}
