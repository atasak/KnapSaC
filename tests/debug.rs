//! Tests of `knapsac debug` (see "`knapsac debug`" in
//! `doc/design/building-and-running.md`), with a stand-in for `sac2c`.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use knapsac::file_access::git::git_command;
use knapsac::file_access::{self, WARNING};
use knapsac::git::run_git;
use knapsac::sac2c::options::RELEASE;
use knapsac::testing::TestDir;

/// A test directory with a stand-in for `sac2c`, the package `fft` in a
/// remote, with `Fft`, which uses `Twiddle`, and the project `matrix` with
/// the library `Matrix` and the executables `bench`, which uses `Fft` and
/// has the profile `release`, and `solve`, which uses `Matrix`.
struct Fixture {
    dir: TestDir,
    project_dir: PathBuf,
    sac2c: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = TestDir::new();
        let sac2c = dir.sac2c(&[
            ("TREE_OUTPUTDIR", ""),
            ("TREEPATH", ""),
            ("TARGET_ENV", "host"),
            ("SBI", "seq"),
            ("VARIANT", ""),
            ("TREE_DLLEXT", ".so"),
        ]);
        dir.file("sac2c-version", &format!("sac2c {RELEASE}-PuurGeluk\n"));
        dir.file("sac2c-prsc", "CC: gcc\n");
        let fft = dir.bare_remote(
            "fft",
            &[
                (
                    "KnapSaC.toml",
                    "[package]\nname = \"fft\"\n\n[library]\ndirs = \"src\"\n",
                ),
                ("src/Fft.sac", "module Fft;\nuse Twiddle: all;\n"),
                ("src/Twiddle.sac", "module Twiddle;\n"),
            ],
        );
        run_git(git_command().arg("--git-dir").arg(&fft).args([
            "config",
            "uploadpack.allowFilter",
            "true",
        ]))
        .unwrap();
        dir.tag(&fft, "v0.3.2", false);
        let project_dir = dir.dir("matrix");
        file_access::write(
            &project_dir.join("KnapSaC.toml"),
            format!(
                "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src/linalg\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\nprofile = \"release\"\n\n[[executable]]\nname = \"solve\"\nmain = \"src/solve.sac\"\n\n[dependencies]\nfft = {{ git = \"{}\", version = \"0.3\" }}\n\n[profile.release]\nsac2c = [\"-O3\"]\n",
                fft.display()
            ),
        )
        .unwrap();
        file_access::create_dir_all(&project_dir.join("src/linalg")).unwrap();
        file_access::write(
            &project_dir.join("src/linalg/Matrix.sac"),
            "module Matrix;\n",
        )
        .unwrap();
        file_access::write(
            &project_dir.join("src/bench.sac"),
            "use Fft: all;\n#program echo bench\n",
        )
        .unwrap();
        let fixture = Fixture {
            dir,
            project_dir,
            sac2c,
        };
        fixture.solve("");
        fixture
    }

    /// Writes `src/solve.sac`, which uses `Matrix`, with `lines` added.
    fn solve(&self, lines: &str) {
        file_access::write(
            &self.project_dir.join("src/solve.sac"),
            format!("use Matrix: all;\n#program echo solve\n{lines}"),
        )
        .unwrap();
    }

    /// The command `knapsac <args>` in the project's directory, with the
    /// stand-in for `sac2c`, without `KNAPSAC_SETTINGS`, `KNAPSAC_SAC2C`,
    /// `KNAPSAC_HOME` and `SAC_TREE_PATH`.
    fn command(&self, args: &[&str]) -> Command {
        for dir in [self.project_dir.as_path(), self.dir.path()] {
            let found = git_command()
                .arg("-C")
                .arg(dir)
                .args(["rev-parse", "--show-toplevel"])
                .output()
                .unwrap();
            assert!(
                !found.status.success(),
                "a repository around {}",
                dir.display()
            );
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_knapsac"));
        command
            .arg("--sac2c")
            .arg(&self.sac2c)
            .args(args)
            .current_dir(&self.project_dir)
            .env("KNAPSAC_TEST_DIR", self.dir.path())
            .env("NO_COLOR", "1")
            .env_remove("KNAPSAC_SETTINGS")
            .env_remove("KNAPSAC_SAC2C")
            .env_remove("KNAPSAC_HOME")
            .env_remove("SAC_TREE_PATH");
        command
    }

    /// Runs `knapsac <args>` in the project's directory.
    fn knapsac(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("the program starts")
    }

    /// Starts `knapsac <args>` in the project's directory, with its output
    /// thrown away.
    fn spawn(&self, args: &[&str]) -> Child {
        self.command(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the program starts")
    }

    /// The calls of `sac2c` so far, each with its arguments.
    fn calls(&self) -> Vec<String> {
        file_access::read_to_string(&self.dir.join("sac2c-calls.log"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    /// The last call of `sac2c`.
    fn last_call(&self) -> String {
        self.calls().pop().expect("a call of sac2c")
    }

    /// The directory `target/default_sbi/<profile>` of the project.
    fn build_dir(&self, profile: &str) -> PathBuf {
        self.project_dir.join("target/default_sbi").join(profile)
    }

    /// The directory of a module of the project in `target/`.
    fn module_dir(&self, module: &str) -> PathBuf {
        self.build_dir("default")
            .join("modules/matrix")
            .join(module)
    }

    /// The build entries of the module `module` of `fft` in the cache.
    fn entries(&self, module: &str) -> Vec<PathBuf> {
        let build = self.dir.path().join("cache/build");
        let Ok(packages) = file_access::read_dir(&build) else {
            return Vec::new();
        };
        packages
            .into_iter()
            .flat_map(|package| file_access::read_dir(&package.join(module)).unwrap_or_default())
            .filter(|path| file_access::metadata(path).unwrap().is_dir())
            .collect()
    }
}

/// Standard error without the warning of a build without `real-directories`.
fn stderr(output: &Output) -> String {
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    stderr
        .strip_prefix(&format!("{WARNING}\n"))
        .unwrap_or_else(|| panic!("no warning first: {stderr}"))
        .to_string()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn exists(path: &Path) -> bool {
    file_access::exists(path).unwrap()
}

/// Whether the file `path` holds a fingerprint, and not only the result of
/// `sac2c -M`, which the scan keeps there.
fn has_fingerprint(path: &Path) -> bool {
    file_access::read_to_string(path).is_ok_and(|text| text.contains("fingerprint = "))
}

/// Checks that `output` is a success, which printed the directory `dir` and
/// the call of `sac2c` with `arguments`.
fn assert_called(fixture: &Fixture, output: &Output, dir: &Path, arguments: &str) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    assert_eq!(fixture.last_call(), arguments);
    let text = stderr(output);
    assert!(
        text.contains(&format!("Directory {}\n", dir.display())),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "Running {} {arguments}\n",
            fixture.sac2c.display()
        )),
        "{text}"
    );
}

/// Waits until `condition` holds, for at most 20 seconds.
fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out waiting until {what}"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

/// Waits for `child` to end, for at most 20 seconds, and kills it after
/// that.
fn wait_for(child: &mut Child, what: &str) -> ExitStatus {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if start.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            panic!("{what} did not end");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn debug_calls_sac2c_on_a_module_of_the_project_in_its_own_directory() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["debug", "Matrix"]);
    let dir = fixture.build_dir("default").join("debug/matrix/Matrix");
    let file = fixture.project_dir.join("src/linalg/Matrix.sac");
    assert_called(
        &fixture,
        &output,
        &dir,
        &format!("-t default_sbi -o {} {}", dir.display(), file.display()),
    );
    // The output is kept, but nothing is recorded as built.
    assert!(exists(&dir.join("host/seq/libMatrixMod.so")));
    assert!(!exists(&fixture.module_dir("Matrix")));
    assert!(!has_fingerprint(
        &fixture
            .build_dir("default")
            .join("fingerprints/modules/matrix/Matrix.toml")
    ));
    // `knapsac build` builds it.
    let output = fixture.knapsac(&["build"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(exists(&fixture.module_dir("Matrix")));
}

#[test]
fn debug_calls_sac2c_on_an_executable_after_what_it_uses() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["debug", "solve"]);
    let dir = fixture.build_dir("default").join("debug/exec/solve");
    let file = fixture.project_dir.join("src/solve.sac");
    let matrix = fixture.module_dir("Matrix");
    assert_called(
        &fixture,
        &output,
        &dir,
        &format!(
            "-t default_sbi -T {m} -L {m} -o {}/solve {}",
            dir.display(),
            file.display(),
            m = matrix.display()
        ),
    );
    assert!(exists(&dir.join("solve")));
    // `Matrix` is built, `solve` is not.
    assert!(exists(&matrix));
    let build_dir = fixture.build_dir("default");
    assert!(!exists(&build_dir.join("bin/solve")));
    assert!(!has_fingerprint(
        &build_dir.join("fingerprints/bin/solve.toml")
    ));

    // `exec/<name>` is the same, with the executable's profile.
    let output = fixture.knapsac(&["debug", "exec/bench"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let dir = fixture.build_dir("release").join("debug/exec/bench");
    let call = fixture.last_call();
    let end = format!(
        " -O3 -o {}/bench {}",
        dir.display(),
        fixture.project_dir.join("src/bench.sac").display()
    );
    assert!(call.starts_with("-t default_sbi -T "), "{call}");
    assert!(call.ends_with(&end), "{call}");
    assert_eq!(call.matches(" -T ").count(), 2, "{call}");
    assert!(exists(&dir.join("bench")));
}

#[test]
fn debug_of_an_executable_with_another_profile_leaves_no_default_directory() {
    let fixture = Fixture::new();
    // `bench` uses only `Fft` of the cache, and has the profile `release`.
    let output = fixture.knapsac(&["debug", "bench"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let log = file_access::read_to_string(&fixture.dir.join("sac2c.log")).unwrap();
    let first = log.lines().next().unwrap();
    assert_eq!(
        Path::new(first),
        fixture.build_dir("release").join("work/1")
    );
    assert!(!exists(&fixture.build_dir("default")));
}

#[test]
fn a_debug_option_in_the_profile_is_refused_with_a_message_for_debug() {
    let fixture = Fixture::new();
    let toml = fixture.project_dir.join("KnapSaC.toml");
    let text = file_access::read_to_string(&toml).unwrap();
    file_access::write(
        &toml,
        text.replace("sac2c = [\"-O3\"]", "sac2c = [\"-d\", \"nocleanup\"]"),
    )
    .unwrap();
    let output = fixture.knapsac(&["debug", "bench"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).ends_with(
            "error: [profile.release] in KnapSaC.toml: -d exists only in a debug build of sac2c, so knapsac debug does not accept it in a profile: what the unit uses is built as knapsac build builds it, without --debug\n  To pass it only to the call on the unit, use `knapsac debug <unit> -d …`.\n"
        ),
        "{}",
        stderr(&output)
    );
    // On the command line, it is passed to the call on the unit.
    file_access::write(&toml, &text).unwrap();
    let output = fixture.knapsac(&["debug", "bench", "-d", "nocleanup"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        fixture.last_call().contains(" -O3 -d nocleanup -o "),
        "{}",
        fixture.last_call()
    );
}

#[test]
fn package_and_module_names_a_module_of_a_dependency() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["debug", "fft/Fft"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let dir = fixture.build_dir("default").join("debug/fft/Fft");
    let twiddle = fixture.entries("Twiddle");
    assert_eq!(twiddle.len(), 1, "{twiddle:?}");
    let call = fixture.last_call();
    let start = format!(
        "-t default_sbi -T {t} -L {t} -o {} ",
        dir.display(),
        t = twiddle[0].display()
    );
    assert!(call.starts_with(&start), "{call}");
    assert!(call.ends_with("/src/Fft.sac"), "{call}");
    assert!(exists(&dir.join("host/seq/libFftMod.so")));
    // `Fft` gets no build entry.
    assert!(fixture.entries("Fft").is_empty());
}

#[test]
fn a_name_of_both_an_executable_and_a_module_is_an_error() {
    let fixture = Fixture::new();
    file_access::write(
        &fixture.project_dir.join("src/linalg/bench.sac"),
        "module bench;\n",
    )
    .unwrap();
    let output = fixture.knapsac(&["debug", "bench"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).ends_with(
            "\nerror: bench is both an executable and a module of matrix\n  For the executable, use `knapsac debug exec/bench`.\n  For the module, use `knapsac debug matrix/bench`.\n"
        ),
        "{}",
        stderr(&output)
    );
    let output = fixture.knapsac(&["debug", "exec/bench"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let executable = fixture.build_dir("release").join("debug/exec/bench");
    assert!(
        fixture.last_call().ends_with("/src/bench.sac"),
        "{}",
        fixture.last_call()
    );
    let output = fixture.knapsac(&["debug", "matrix/bench"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let module = fixture.build_dir("default").join("debug/matrix/bench");
    assert!(
        fixture.last_call().ends_with("/src/linalg/bench.sac"),
        "{}",
        fixture.last_call()
    );
    assert!(exists(&executable.join("bench")));
    assert!(exists(&module.join("host/seq/libbenchMod.so")));
}

#[test]
fn the_options_go_only_to_the_unit_s_call() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["debug", "exec/bench", "-d", "nocleanup", "-b", "3"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let mut calls = fixture.calls();
    let last = calls.pop().unwrap();
    assert!(last.contains(" -O3 -d nocleanup -b 3 -o "), "{last}");
    // The dependencies are built with the profile's options only.
    let builds: Vec<&String> = calls.iter().filter(|call| call.contains(" -o ")).collect();
    assert_eq!(builds.len(), 2, "{calls:#?}");
    for call in calls {
        let words: Vec<&str> = call.split(' ').collect();
        for word in ["-d", "nocleanup", "-b"] {
            assert!(!words.contains(&word), "{word}: {call}");
        }
    }
    // `-install` is refused.
    let output = fixture.knapsac(&["debug", "solve", "-install"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("-install"), "{}", stderr(&output));
}

#[test]
fn knapsac_passes_no_o_when_one_is_given() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["debug", "solve", "-o", "out"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let call = fixture.last_call();
    assert!(
        call.ends_with(&format!(
            " -o out {}",
            fixture.project_dir.join("src/solve.sac").display()
        )),
        "{call}"
    );
    assert_eq!(call.matches("-o ").count(), 1, "{call}");
    // It is relative to the directory of the call.
    let dir = fixture.build_dir("default").join("debug/exec/solve");
    assert!(exists(&dir.join("out")));
}

#[test]
fn the_directory_is_emptied_before_the_call_and_kept_after_it() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["debug", "solve"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let dir = fixture.build_dir("default").join("debug/exec/solve");
    file_access::write(&dir.join("old"), "").unwrap();
    file_access::create_dir(&dir.join("old-dir")).unwrap();
    let output = fixture.knapsac(&["debug", "solve"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(!exists(&dir.join("old")));
    assert!(!exists(&dir.join("old-dir")));
    assert!(exists(&dir.join("solve")));
    // `sac2c` found it empty.
    let log = file_access::read_to_string(&fixture.dir.join("sac2c.log")).unwrap();
    let expected = format!("{}\nSAC_TREE_PATH unset\n", dir.display());
    assert!(log.ends_with(&expected), "{log}");
}

#[test]
fn command_only_prints_the_call_without_making_it() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["debug", "solve", "--command-only"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let dir = fixture.build_dir("default").join("debug/exec/solve");
    let matrix = fixture.module_dir("Matrix");
    assert_eq!(
        stdout(&output),
        format!(
            "cd {}\n{} -t default_sbi -T {m} -L {m} -o {}/solve {}\n",
            dir.display(),
            fixture.sac2c.display(),
            dir.display(),
            fixture.project_dir.join("src/solve.sac").display(),
            m = matrix.display()
        )
    );
    // What it uses is built, but `sac2c` is not called on it.
    assert!(exists(&matrix));
    let calls = fixture.calls();
    assert!(
        !calls
            .iter()
            .any(|call| call.contains(" -o ") && call.ends_with("/src/solve.sac")),
        "{calls:#?}"
    );
    assert!(file_access::read_dir(&dir).unwrap().is_empty());
}

/// Gives `Matrix` the C file `c/matrix.c`, and returns the arguments
/// `-Xp -I<dir>` of its include directories.
fn matrix_with_a_c_file(fixture: &Fixture) -> String {
    let linalg = fixture.project_dir.join("src/linalg");
    file_access::write(
        &linalg.join("Matrix.sac"),
        "module Matrix;\n#pragma linkobj \"c/matrix.o\"\n",
    )
    .unwrap();
    file_access::create_dir(&linalg.join("c")).unwrap();
    file_access::write(&linalg.join("c/matrix.c"), "int matrix;\n").unwrap();
    format!(
        "-Xp -I{} -Xp -I{}",
        linalg.join("c").display(),
        linalg.display()
    )
}

#[test]
fn command_only_leaves_the_objects_of_the_unit_in_its_directory() {
    let fixture = Fixture::new();
    let include = matrix_with_a_c_file(&fixture);
    let output = fixture.knapsac(&["debug", "Matrix", "--command-only"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let dir = fixture.build_dir("default").join("debug/matrix/Matrix");
    let file = fixture.project_dir.join("src/linalg/Matrix.sac");
    assert_eq!(
        stdout(&output),
        format!(
            "cd {}\n{} -t default_sbi {include} -o {} {}\n",
            dir.display(),
            fixture.sac2c.display(),
            dir.display(),
            file.display()
        )
    );
    assert_eq!(
        fixture.last_call(),
        format!(
            "-t default_sbi {include} -cc ccmod -o {}/c/matrix.o {}",
            dir.display(),
            fixture.project_dir.join("src/linalg/c/matrix.c").display()
        )
    );
    let mut files = file_access::read_dir(&dir.join("c")).unwrap();
    files.sort();
    assert_eq!(files, [dir.join("c/matrix.i"), dir.join("c/matrix.o")]);
    assert_eq!(file_access::read_dir(&dir).unwrap(), [dir.join("c")]);
}

#[test]
fn debug_copies_an_object_that_the_build_script_made_into_the_unit_s_directory() {
    let fixture = Fixture::new();
    let toml = fixture.project_dir.join("KnapSaC.toml");
    let text = file_access::read_to_string(&toml).unwrap();
    file_access::write(
        &toml,
        text.replace(
            "name = \"matrix\"\n",
            "name = \"matrix\"\nbuild = \"build.sh\"\n",
        ),
    )
    .unwrap();
    // The object in the output is a link, and its C file is not compiled.
    file_access::write(
        &fixture.project_dir.join("build.sh"),
        "echo object > \"$KNAPSAC_OUT_DIR/real.o\"\nln -s real.o \"$KNAPSAC_OUT_DIR/matrix.o\"\n",
    )
    .unwrap();
    let linalg = fixture.project_dir.join("src/linalg");
    file_access::write(
        &linalg.join("Matrix.sac"),
        "module Matrix;\n#pragma linkobj \"matrix.o\"\n",
    )
    .unwrap();
    file_access::write(&linalg.join("matrix.c"), "int matrix;\n").unwrap();
    let dir = fixture.build_dir("default").join("debug/matrix/Matrix");
    let copy = dir.join("matrix.o");

    let output = fixture.knapsac(&["debug", "Matrix", "--command-only"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        file_access::read_dir(&dir).unwrap(),
        std::slice::from_ref(&copy)
    );
    assert!(file_access::symlink_metadata(&copy).unwrap().is_file());
    assert_eq!(file_access::read_to_string(&copy).unwrap(), "object\n");
    let calls = fixture.calls();
    assert!(
        !calls.iter().any(|call| call.contains(" -cc ")),
        "{calls:#?}"
    );

    let output = fixture.knapsac(&["debug", "Matrix"]);
    assert_called(
        &fixture,
        &output,
        &dir,
        &format!(
            "-t default_sbi -Xp -I{} -o {} {}",
            linalg.display(),
            dir.display(),
            linalg.join("Matrix.sac").display()
        ),
    );
    assert!(file_access::symlink_metadata(&copy).unwrap().is_file());
}

#[test]
fn debug_passes_the_output_of_a_build_script_with_a_library_with_e_after_the_options() {
    let fixture = Fixture::new();
    let toml = fixture.project_dir.join("KnapSaC.toml");
    let text = file_access::read_to_string(&toml).unwrap();
    file_access::write(
        &toml,
        text.replace(
            "name = \"matrix\"\n",
            "name = \"matrix\"\nbuild = \"build.sh\"\n",
        ),
    )
    .unwrap();
    file_access::write(
        &fixture.project_dir.join("build.sh"),
        "echo archive > \"$KNAPSAC_OUT_DIR/libblas.a\"\n",
    )
    .unwrap();
    let linalg = fixture.project_dir.join("src/linalg");
    file_access::write(
        &linalg.join("Matrix.sac"),
        "module Matrix;\n#pragma linkwith \"blas\"\n",
    )
    .unwrap();
    let dir = fixture.build_dir("default").join("debug/matrix/Matrix");
    let out = fixture.build_dir("default").join("script/matrix");
    let output = fixture.knapsac(&["debug", "Matrix", "-g"]);
    assert_called(
        &fixture,
        &output,
        &dir,
        &format!(
            "-t default_sbi -g -Xp -I{} -E {} -o {} {}",
            linalg.display(),
            out.display(),
            dir.display(),
            linalg.join("Matrix.sac").display()
        ),
    );
}

#[test]
fn debug_passes_the_include_directories_after_the_options_and_prints_the_header_warnings_first() {
    let fixture = Fixture::new();
    let include = matrix_with_a_c_file(&fixture);
    // `utils`, with a header `matrix.h` as `Matrix` has.
    let utils = fixture.dir.dir("utils");
    file_access::write(
        &utils.join("KnapSaC.toml"),
        "[package]\nname = \"utils\"\n\n[library]\ndirs = \"src\"\n",
    )
    .unwrap();
    file_access::create_dir(&utils.join("src")).unwrap();
    file_access::write(
        &utils.join("src/Utils.sac"),
        "module Utils;\n#pragma linkobj \"utils.o\"\n",
    )
    .unwrap();
    file_access::write(&utils.join("src/utils.c"), "int utils;\n").unwrap();
    file_access::write(&utils.join("src/matrix.h"), "int utils;\n").unwrap();
    let linalg = fixture.project_dir.join("src/linalg");
    file_access::write(&linalg.join("c/matrix.h"), "int matrix;\n").unwrap();
    let toml = fixture.project_dir.join("KnapSaC.toml");
    let text = file_access::read_to_string(&toml).unwrap();
    file_access::write(
        &toml,
        text.replace(
            "\n\n[profile.release]",
            "\nutils = { relative-path = \"../utils\" }\n\n[profile.release]",
        ),
    )
    .unwrap();
    fixture.solve("use Utils: all;\n");

    let output = fixture.knapsac(&["debug", "solve", "-d", "nocleanup"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let dir = fixture.build_dir("default").join("debug/exec/solve");
    let matrix = fixture.module_dir("Matrix");
    let utils_dir = fixture.build_dir("default").join("modules/utils/Utils");
    let all = format!("{include} -Xp -I{}", utils.join("src").display());
    assert_called(
        &fixture,
        &output,
        &dir,
        &format!(
            "-t default_sbi -T {m} -L {m} -T {u} -L {u} -d nocleanup {all} -o {}/solve {}",
            dir.display(),
            fixture.project_dir.join("src/solve.sac").display(),
            m = matrix.display(),
            u = utils_dir.display()
        ),
    );
    let warning = format!(
        "warning: executable solve in package matrix gets two headers matrix.h, and uses the first\n  {} (matrix)\n  {} (utils)\n",
        linalg.join("c/matrix.h").display(),
        utils.join("src/matrix.h").display()
    );
    let text = stderr(&output);
    let printed = text.find(&warning).unwrap_or_else(|| panic!("{text}"));
    assert!(printed < text.find("Directory ").unwrap(), "{text}");
}

#[test]
fn a_build_waits_until_the_call_of_sac2c_ends() {
    let fixture = Fixture::new();
    let go = fixture.dir.join("go");
    fixture.solve(&format!("#compile-wait {}\n", go.display()));
    let started = fixture.dir.join("go.started");
    let mut debug = fixture.spawn(&["debug", "solve"]);
    wait_until("sac2c starts", || exists(&started));
    // The build's standard error, which says that it waits.
    let log = fixture.dir.join("build.stderr");
    let file = std::fs::File::create(&log).unwrap();
    let mut build = fixture
        .command(&["build"])
        .stdout(Stdio::null())
        .stderr(file)
        .spawn()
        .expect("the program starts");
    wait_until("the build waits", || {
        file_access::read_to_string(&log)
            .unwrap()
            .contains("Waiting for another KnapSaC process that uses this project\n")
    });
    assert!(
        build.try_wait().unwrap().is_none(),
        "the build did not wait"
    );
    assert!(debug.try_wait().unwrap().is_none(), "knapsac debug ended");
    file_access::write(&go, "").unwrap();
    assert!(wait_for(&mut debug, "knapsac debug").success());
    assert!(wait_for(&mut build, "knapsac build").success());
}

#[test]
fn knapsac_exits_with_sac2c_s_exit_code() {
    let fixture = Fixture::new();
    fixture.solve("#compile-exit 3\n");
    let output = fixture.knapsac(&["debug", "solve"]);
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert!(!stderr(&output).contains("error"), "{}", stderr(&output));

    fixture.solve("#compile-signal SEGV\n");
    let output = fixture.knapsac(&["debug", "solve"]);
    assert_eq!(output.status.code(), Some(139), "{}", stderr(&output));
    assert!(
        stderr(&output).ends_with("\nerror: sac2c was killed by signal 11 (SIGSEGV)\n"),
        "{}",
        stderr(&output)
    );
}
