use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::build::graph::{ModuleId, Unit};
use crate::commands::debug::{DebugError, UnitName, UnitNameError, choose_unit};
use crate::manifest::configuration::{Configuration, Package, PackagePath};
use crate::manifest::identifiers::{ExecutableName, ModuleName, PackageName};
use crate::resolution::modules::BuildPackage;

fn package_name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

fn module(package: &str, module: &str) -> Unit {
    Unit::Module(ModuleId {
        package: package_name(package),
        module: ModuleName::new(module).unwrap(),
    })
}

fn executable(name: &str) -> Unit {
    Unit::Executable(ExecutableName::new(name).unwrap())
}

/// The `[package]` of a `KnapSaC.toml` with `text`.
fn parse(text: &str) -> Package {
    Configuration::parse(text, Path::new("KnapSaC.toml"))
        .unwrap()
        .package
        .unwrap()
}

/// The project `matrix` with the executables `executables`, and the
/// packages of its build: `matrix` with the modules `modules`, and `fft`
/// with `Fft` and `Twiddle`.
fn setup(executables: &[&str], modules: &[&str]) -> (Package, BTreeMap<PackageName, BuildPackage>) {
    let mut text = String::from("[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n");
    for name in executables {
        text.push_str(&format!(
            "\n[[executable]]\nname = \"{name}\"\nmain = \"src/{name}.sac\"\n"
        ));
    }
    let project = parse(&text);
    let fft = parse("[package]\nname = \"fft\"\n\n[library]\ndirs = \"src\"\n");
    let modules_of = |names: &[&str]| {
        names
            .iter()
            .map(|name| {
                (
                    ModuleName::new(name).unwrap(),
                    PackagePath::new(&format!("src/{name}.sac")).unwrap(),
                )
            })
            .collect()
    };
    let mut packages = BTreeMap::new();
    packages.insert(
        package_name("matrix"),
        BuildPackage {
            dir: PathBuf::from("/matrix"),
            package: project.clone(),
            modules: modules_of(modules),
        },
    );
    packages.insert(
        package_name("fft"),
        BuildPackage {
            dir: PathBuf::from("/fft"),
            package: fft,
            modules: modules_of(&["Fft", "Twiddle"]),
        },
    );
    (project, packages)
}

fn choose(
    project: &Package,
    packages: &BTreeMap<PackageName, BuildPackage>,
    name: Option<&str>,
) -> Result<Unit, DebugError> {
    let name: Option<UnitName> = name.map(|name| name.parse().unwrap());
    choose_unit(project, packages, name.as_ref())
}

#[test]
fn a_unit_name_is_package_and_module_exec_and_name_or_a_bare_name() {
    assert_eq!(
        "fft/Twiddle".parse::<UnitName>().unwrap(),
        UnitName::Module(package_name("fft"), ModuleName::new("Twiddle").unwrap())
    );
    assert_eq!(
        "exec/bench".parse::<UnitName>().unwrap(),
        UnitName::Executable(ExecutableName::new("bench").unwrap())
    );
    // `exec` is not a package name, so `exec/Matrix` is not a module.
    assert!(matches!(
        "exec/Matrix".parse::<UnitName>(),
        Err(UnitNameError::Name(_))
    ));
    assert_eq!(
        "Matrix".parse::<UnitName>().unwrap(),
        UnitName::Name("Matrix".to_string())
    );
    assert_eq!(
        "bench".parse::<UnitName>().unwrap(),
        UnitName::Name("bench".to_string())
    );
    assert!(matches!(
        "a-B".parse::<UnitName>(),
        Err(UnitNameError::Neither(name)) if name == "a-B"
    ));
    assert!("fft/a-b".parse::<UnitName>().is_err());
    assert!("Fft/Twiddle".parse::<UnitName>().is_err());
}

#[test]
fn a_bare_name_is_an_executable_or_a_module_of_the_project() {
    let (project, packages) = setup(&["bench", "solve"], &["Matrix", "bench"]);
    assert_eq!(
        choose(&project, &packages, Some("solve")).unwrap(),
        executable("solve")
    );
    assert_eq!(
        choose(&project, &packages, Some("Matrix")).unwrap(),
        module("matrix", "Matrix")
    );
    // Not a module of a dependency.
    let error = choose(&project, &packages, Some("Fft")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the project has no executable or module `Fft`"
    );
    assert_eq!(
        error.details(),
        [
            "Its executables are: bench, solve",
            "Its modules are: Matrix, bench"
        ]
    );
    // Both an executable and a module.
    let error = choose(&project, &packages, Some("bench")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "bench is both an executable and a module of matrix"
    );
    assert_eq!(
        error.details(),
        [
            "For the executable, use `knapsac debug exec/bench`.",
            "For the module, use `knapsac debug matrix/bench`."
        ]
    );
    assert_eq!(
        choose(&project, &packages, Some("exec/bench")).unwrap(),
        executable("bench")
    );
    assert_eq!(
        choose(&project, &packages, Some("matrix/bench")).unwrap(),
        module("matrix", "bench")
    );
}

#[test]
fn package_and_module_is_a_module_of_any_package_of_the_build() {
    let (project, packages) = setup(&["bench"], &["Matrix"]);
    assert_eq!(
        choose(&project, &packages, Some("fft/Twiddle")).unwrap(),
        module("fft", "Twiddle")
    );
    let error = choose(&project, &packages, Some("fft/Plot")).unwrap_err();
    assert_eq!(error.to_string(), "package `fft` has no module `Plot`");
    assert_eq!(error.details(), ["Its modules are: Fft, Twiddle"]);
    let error = choose(&project, &packages, Some("blas/Blas")).unwrap_err();
    assert_eq!(error.to_string(), "the project uses no package `blas`");
    assert!(error.details().is_empty());
    let error = choose(&project, &packages, Some("exec/solve")).unwrap_err();
    assert_eq!(error.to_string(), "the project has no executable `solve`");
    assert_eq!(error.details(), ["Its executables are: bench"]);
}

#[test]
fn without_a_name_the_unit_is_the_only_executable() {
    let (project, packages) = setup(&["bench"], &["Matrix"]);
    assert_eq!(
        choose(&project, &packages, None).unwrap(),
        executable("bench")
    );

    let (project, packages) = setup(&["bench", "solve"], &["Matrix"]);
    let error = choose(&project, &packages, None).unwrap_err();
    assert!(matches!(error, DebugError::SeveralExecutables { .. }));
    assert_eq!(error.details(), ["Its executables are: bench, solve"]);

    let (project, packages) = setup(&[], &["Matrix"]);
    let error = choose(&project, &packages, None).unwrap_err();
    assert!(matches!(error, DebugError::NoExecutable { .. }));
    assert_eq!(error.details(), ["Its modules are: Matrix"]);

    let (project, packages) = setup(&[], &[]);
    let error = choose(&project, &packages, Some("Matrix")).unwrap_err();
    assert_eq!(
        error.details(),
        ["It has no executables.", "It has no modules."]
    );
}
