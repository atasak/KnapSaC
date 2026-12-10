use std::collections::BTreeMap;
use std::path::PathBuf;

use super::graph_test::{Setup, id, toml, write};
use crate::build::BuildError;
use crate::build::c_files::{CFile, CFiles, Warning, c_files};
use crate::build::graph::{Unit, module_graph, project_units};
use crate::manifest::identifiers::ExecutableName;
use crate::sac2c::found::sac2c_headers;
use crate::testing::no_output;

/// The C files of every unit, and the directory of each package by its name.
type Found = (BTreeMap<Unit, CFiles>, BTreeMap<String, PathBuf>);

/// The C files of every unit of the project for `target`, with the directory
/// of each package.
fn c_files_for(setup: &Setup, target: &str) -> Result<Found, BuildError> {
    setup.with_inputs_for(target, &[], |inputs, cache, configuration| {
        let roots = project_units(inputs.project, inputs.packages);
        let graph = module_graph(inputs, &roots, &setup.sac2c, cache, &no_output())?;
        let headers = sac2c_headers(configuration)?;
        let dirs = inputs
            .packages
            .iter()
            .map(|(name, package)| (name.to_string(), package.dir.clone()))
            .collect();
        Ok((c_files(inputs, &graph, &headers)?, dirs))
    })
}

/// [`c_files_for`] the target `seq`.
fn found(setup: &Setup) -> Result<Found, BuildError> {
    c_files_for(setup, "seq")
}

fn module(package: &str, name: &str) -> Unit {
    Unit::Module(id(package, name))
}

/// The project `matrix`, with `rest` after its `[library]`, and `files`.
fn matrix(setup: &Setup, rest: &str, files: &[(&str, &str)]) {
    setup.project(&toml("matrix", rest));
    setup.files(&setup.project_dir, files);
}

/// The project of the design's example with C files: `fft`, from Git, with
/// `Twiddle`, which links `twiddle.o` from `src/twiddle.c`, next to
/// `src/twiddle.h`, and `Fft`, which uses it and links `c/fft.o`; and
/// `matrix` with `Matrix`, which uses `Fft`, `Solve` in a subdirectory, which
/// uses `Matrix` and only links the library `lapack`, and the executable
/// `bench`, which uses `Solve`.
fn example(setup: &Setup) {
    let fft = setup.remote(
        "fft",
        "0.3.2",
        &[
            ("KnapSaC.toml", &toml("fft", "")),
            (
                "src/Twiddle.sac",
                "module Twiddle;\n#pragma linkobj \"twiddle.o\"\n",
            ),
            ("src/twiddle.c", "int twiddle;\n"),
            ("src/twiddle.h", "int twiddle;\n"),
            (
                "src/Fft.sac",
                "module Fft;\nuse Twiddle: all;\n#pragma linkobj \"c/fft.o\"\n",
            ),
            ("src/c/fft.c", "int fft;\n"),
        ],
    );
    matrix(
        setup,
        &format!(
            "[[executable]]\nname = \"bench\"\nmain = \"bench/bench.sac\"\n\n[dependencies]\nfft = {{ git = \"{}\", version = \"0.3\" }}\n",
            fft.display()
        ),
        &[
            ("src/Matrix.sac", "module Matrix;\nuse Fft: all;\n"),
            (
                "src/solve/Solve.sac",
                "module Solve;\nuse Matrix: all;\n#pragma linkwith \"lapack\"\n",
            ),
            ("bench/bench.sac", "use Solve: all;\n"),
        ],
    );
}

#[test]
fn the_c_files_and_include_directories_of_the_example() {
    let setup = Setup::new();
    example(&setup);
    let (found, dirs) = found(&setup).unwrap();
    let fft = dirs["fft"].join("src");
    let solve = setup.project_dir.join("src/solve");

    assert_eq!(
        found[&module("fft", "Twiddle")],
        CFiles {
            compile: vec![CFile {
                object: "twiddle.o".into(),
                source: fft.join("twiddle.c"),
            }],
            include_dirs: vec![fft.clone()],
            copy: Vec::new(),
            library_dirs: Vec::new(),
            warnings: Vec::new(),
        }
    );
    // An object in a subdirectory: its directory, then that of the SaC
    // file, then those of `Twiddle`, which is already there.
    assert_eq!(
        found[&module("fft", "Fft")],
        CFiles {
            compile: vec![CFile {
                object: "c/fft.o".into(),
                source: fft.join("c/fft.c"),
            }],
            include_dirs: vec![fft.join("c"), fft.clone()],
            copy: Vec::new(),
            library_dirs: Vec::new(),
            warnings: Vec::new(),
        }
    );
    // `Matrix` has no C files, but gets those of `Fft` and of `Twiddle`,
    // which it uses indirectly.
    assert_eq!(
        found[&module("matrix", "Matrix")],
        CFiles {
            compile: Vec::new(),
            include_dirs: vec![fft.join("c"), fft.clone()],
            copy: Vec::new(),
            library_dirs: Vec::new(),
            warnings: Vec::new(),
        }
    );
    // A SaC file with only a library: its directory, in the order of the
    // modules' names, Fft, Matrix, Solve and Twiddle.
    let with_solve = vec![fft.join("c"), fft.clone(), solve.clone()];
    assert_eq!(found[&module("matrix", "Solve")].include_dirs, with_solve);
    assert!(found[&module("matrix", "Solve")].compile.is_empty());
    let bench = Unit::Executable(ExecutableName::new("bench").unwrap());
    assert_eq!(found[&bench].include_dirs, with_solve);

    // The same from the scan entry and the fingerprint files.
    setup.scans();
    assert_eq!(self::found(&setup).unwrap().0, found);
    assert_eq!(setup.scans(), Vec::<String>::new());
}

#[test]
fn an_object_inside_ifdef_counts_only_for_its_target() {
    let setup = Setup::new();
    matrix(
        &setup,
        "",
        &[
            (
                "src/Matrix.sac",
                "module Matrix;\n#ifdef SAC_TARGET_cuda\n#pragma linkobj \"c/gpu.o\"\n#endif\n",
            ),
            ("src/c/gpu.c", "int gpu;\n"),
        ],
    );
    let (seq, _) = c_files_for(&setup, "seq").unwrap();
    assert_eq!(seq[&module("matrix", "Matrix")], CFiles::default());
    let (cuda, _) = c_files_for(&setup, "cuda").unwrap();
    let src = setup.project_dir.join("src");
    assert_eq!(
        cuda[&module("matrix", "Matrix")],
        CFiles {
            compile: vec![CFile {
                object: "c/gpu.o".into(),
                source: src.join("c/gpu.c"),
            }],
            include_dirs: vec![src.join("c"), src],
            copy: Vec::new(),
            library_dirs: Vec::new(),
            warnings: Vec::new(),
        }
    );
}

#[test]
fn a_checked_in_object_and_an_absolute_path_are_left_to_sac2c() {
    let setup = Setup::new();
    matrix(
        &setup,
        "",
        &[
            (
                "src/Matrix.sac",
                "module Matrix;\n#pragma linkobj \"/usr/lib/crt.o\"\n#pragma linkobj \"lib/vendor.o\"\n#pragma linkobj \"../other/old.o\"\n",
            ),
            ("src/lib/vendor.o", "object"),
            ("src/lib/vendor.h", "int vendor;\n"),
            ("other/old.o", "object"),
        ],
    );
    let (found, _) = found(&setup).unwrap();
    let src = setup.project_dir.join("src");
    // The directories of the objects in the order of their paths, then
    // that of the SaC file.
    assert_eq!(
        found[&module("matrix", "Matrix")],
        CFiles {
            compile: Vec::new(),
            include_dirs: vec![src.join("../other"), src.join("lib"), src],
            copy: Vec::new(),
            library_dirs: Vec::new(),
            warnings: Vec::new(),
        }
    );
}

#[test]
fn an_object_with_neither_a_c_file_nor_the_object_is_an_error() {
    let setup = Setup::new();
    matrix(
        &setup,
        "",
        &[(
            "src/linalg/Matrix.sac",
            "module Matrix;\n#pragma linkobj \"twiddle.o\"\n",
        )],
    );
    let error = found(&setup).unwrap_err();
    assert!(
        matches!(&error, BuildError::NoObject { object, .. } if object == "twiddle.o"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "module Matrix in package matrix links twiddle.o, which is not there"
    );
    assert_eq!(
        error.details(),
        [
            "Neither src/linalg/twiddle.c nor src/linalg/twiddle.o exists.",
            "Add src/linalg/twiddle.c, or correct the #pragma linkobj in src/linalg/Matrix.sac."
        ]
    );

    // An object that does not end in `.o` has no C file.
    write(
        &setup.project_dir.join("src/linalg/Matrix.sac"),
        "module Matrix;\n#pragma linkobj \"fast.a\"\n",
    );
    let error = found(&setup).unwrap_err();
    assert_eq!(
        error.details(),
        [
            "src/linalg/fast.a does not exist.",
            "Add src/linalg/fast.a, or correct the #pragma linkobj in src/linalg/Matrix.sac."
        ]
    );
}

#[test]
fn an_object_with_dot_dot_and_a_c_file_is_an_error() {
    let setup = Setup::new();
    matrix(
        &setup,
        "",
        &[
            (
                "src/linalg/Matrix.sac",
                "module Matrix;\n#pragma linkobj \"../c/twiddle.o\"\n",
            ),
            ("src/c/twiddle.c", "int twiddle;\n"),
        ],
    );
    let error = found(&setup).unwrap_err();
    assert!(
        matches!(&error, BuildError::ObjectOutside { object, .. } if object == "../c/twiddle.o"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "module Matrix in package matrix links ../c/twiddle.o, whose C file is not below the directory of its SaC file"
    );
    assert_eq!(
        error.details(),
        [
            "The object of src/linalg/../c/twiddle.c would be made outside the working directory.",
            "Move the C file next to src/linalg/Matrix.sac or into a directory below it."
        ]
    );
}

#[test]
fn two_headers_with_the_same_name_in_one_package_are_an_error() {
    let setup = Setup::new();
    matrix(
        &setup,
        "",
        &[
            (
                "src/Matrix.sac",
                "module Matrix;\n#pragma linkobj \"matrix.o\"\n",
            ),
            ("src/matrix.c", "int matrix;\n"),
            ("src/twiddle.h", "int twiddle;\n"),
            // Not an include directory.
            ("src/linalg/twiddle.h", "int twiddle;\n"),
            ("src/linalg/solve.c", "int solve;\n"),
        ],
    );
    found(&setup).unwrap();

    write(
        &setup.project_dir.join("src/Matrix.sac"),
        "module Matrix;\n#pragma linkobj \"matrix.o\"\n#pragma linkobj \"linalg/solve.o\"\n",
    );
    let error = found(&setup).unwrap_err();
    assert!(
        matches!(&error, BuildError::TwoHeaders { name, .. } if name == "twiddle.h"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "module Matrix in package matrix gets two headers twiddle.h"
    );
    let src = setup.project_dir.join("src");
    assert_eq!(
        error.details(),
        [
            src.join("twiddle.h").display().to_string(),
            src.join("linalg/twiddle.h").display().to_string(),
            "Rename one of them.".to_string(),
        ]
    );
}

#[test]
fn two_headers_with_the_same_name_in_two_packages_are_a_warning() {
    let setup = Setup::new();
    let utils = setup.dir.dir("utils");
    setup.files(
        &utils,
        &[
            ("KnapSaC.toml", &toml("utils", "")),
            (
                "src/Utils.sac",
                "module Utils;\n#pragma linkobj \"utils.o\"\n",
            ),
            ("src/utils.c", "int utils;\n"),
            ("src/twiddle.h", "int twiddle;\n"),
        ],
    );
    matrix(
        &setup,
        "[dependencies]\nutils = { relative-path = \"../utils\" }\n",
        &[
            (
                "src/Matrix.sac",
                "module Matrix;\nuse Utils: all;\n#pragma linkobj \"matrix.o\"\n",
            ),
            ("src/matrix.c", "int matrix;\n"),
            ("src/twiddle.h", "int twiddle;\n"),
        ],
    );
    let (found, _) = found(&setup).unwrap();
    let ours = setup.project_dir.join("src/twiddle.h");
    let theirs = utils.join("src/twiddle.h");
    assert_eq!(
        found[&module("matrix", "Matrix")].warnings,
        [Warning {
            message:
                "module Matrix in package matrix gets two headers twiddle.h, and uses the first"
                    .to_string(),
            details: vec![
                format!("{} (matrix)", ours.display()),
                format!("{} (utils)", theirs.display()),
            ],
        }]
    );
    assert!(found[&module("utils", "Utils")].warnings.is_empty());
}

#[test]
fn a_header_with_the_name_of_one_of_sac2c_is_an_error() {
    let setup = Setup::new();
    let include = setup.dir.dir("include").join("sac2c");
    write(&include.join("sac.h"), "/* sac2c */\n");
    write(&include.join("sacinterface.h"), "/* sac2c */\n");
    write(
        &setup.dir.join("sac2c-prsc"),
        &format!(
            "\nConfiguration for target 'seq`:\n\nCC              :=  \"gcc\"\nSACINCLUDES     :=  \"-I{} -I relative\"\n",
            include.display()
        ),
    );
    matrix(
        &setup,
        "",
        &[
            ("src/Matrix.sac", "module Matrix;\n#pragma linkwith \"m\"\n"),
            ("src/matrix.h", "int matrix;\n"),
        ],
    );
    found(&setup).unwrap();

    write(&setup.project_dir.join("src/sac.h"), "int mine;\n");
    let error = found(&setup).unwrap_err();
    assert!(
        matches!(&error, BuildError::HidesSac2cHeader { name, .. } if name == "sac.h"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "module Matrix in package matrix has a header sac.h, which hides that of sac2c"
    );
    assert_eq!(
        error.details(),
        [
            setup.project_dir.join("src/sac.h").display().to_string(),
            include.join("sac.h").display().to_string(),
            "Rename src/sac.h.".to_string(),
        ]
    );
}
