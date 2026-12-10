//! Tests of `knapsac build`, and of what it shares with `knapsac debug`:
//! the settings file, the targets, the check of the project's directory
//! and the warning for another release of `sac2c` (see
//! "Targets", "Paths" and "The settings file" in
//! `doc/design/building-and-running.md`). The library's tests of `knapsac
//! build` use a stand-in for `sac2c`; here, the tests whose names start
//! with `with_the_real_sac2c` use the installed `sac2c`, and are skipped
//! without it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use knapsac::file_access::git::git_command;
use knapsac::file_access::{self, WARNING};
use knapsac::git::run_git;
use knapsac::output::shell_words;
use knapsac::sac2c::options::RELEASE;
use knapsac::testing::TestDir;

const CONFIGURATION: &str = "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n\n[profile.release]\nsac2c = [\"-O3\"]\n";

/// A test directory with a project in `project_dir`, and a stand-in for
/// `sac2c` that gives `version` for `sac2c -V`.
struct Fixture {
    dir: TestDir,
    project_dir: PathBuf,
    sac2c: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        Self::with_project("matrix", &format!("sac2c {RELEASE}-PuurGeluk\n"))
    }

    fn with_project(name: &str, version: &str) -> Self {
        let dir = TestDir::new();
        let project_dir = dir.dir(name);
        file_access::write(&project_dir.join("KnapSaC.toml"), CONFIGURATION).unwrap();
        file_access::create_dir(&project_dir.join("src")).unwrap();
        file_access::write(&project_dir.join("src/Matrix.sac"), "module Matrix;\n").unwrap();
        let sac2c = dir.sac2c(&[
            ("TREE_OUTPUTDIR", ""),
            ("TREEPATH", ""),
            ("TARGET_ENV", "host"),
            ("SBI", "seq"),
            ("VARIANT", ""),
            ("TREE_DLLEXT", ".so"),
        ]);
        dir.file("sac2c-version", version);
        dir.file("sac2c-prsc", "CC: gcc\n");
        Fixture {
            dir,
            project_dir,
            sac2c,
        }
    }

    /// Runs the program in the project's directory with `args`, the
    /// stand-in for `sac2c`, and the environment variables `env`, without
    /// `KNAPSAC_SETTINGS`, `KNAPSAC_SAC2C` and `SAC_TREE_PATH` otherwise.
    fn knapsac(&self, args: &[&str], env: &[(&str, &Path)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_knapsac"));
        command
            .args(args)
            .arg("--sac2c")
            .arg(&self.sac2c)
            .current_dir(&self.project_dir)
            .env("KNAPSAC_TEST_DIR", self.dir.path())
            .env("NO_COLOR", "1")
            .env_remove("KNAPSAC_SETTINGS")
            .env_remove("KNAPSAC_SAC2C")
            .env_remove("SAC_TREE_PATH");
        for (name, value) in env {
            command.env(name, value);
        }
        command.output().expect("the program starts")
    }

    /// The working directory of the first call of `sac2c`, from its log.
    fn first_work_dir(&self) -> PathBuf {
        let log = file_access::read_to_string(&self.dir.join("sac2c.log")).unwrap();
        PathBuf::from(log.lines().next().unwrap())
    }

    /// The directory `target/<target>/<profile>/work/1` of the project.
    fn work_dir(&self, target: &str, profile: &str) -> PathBuf {
        self.project_dir
            .join("target")
            .join(target)
            .join(profile)
            .join("work/1")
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

/// Checks that `knapsac build` succeeded.
fn assert_built(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    assert!(
        stderr(output).contains("Finished target "),
        "{}",
        stderr(output)
    );
}

/// Checks that `knapsac debug` called `sac2c` on its unit, which succeeded.
fn assert_debugged(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    assert!(stderr(output).contains("Running "), "{}", stderr(output));
}

#[test]
fn without_t_or_settings_the_target_is_default_sbi() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["build"], &[]);
    assert_built(&output);
    assert_eq!(
        fixture.first_work_dir(),
        fixture.work_dir("default_sbi", "default")
    );
    // The call ran in an empty directory, which is removed afterwards.
    assert!(!file_access::exists(&fixture.work_dir("default_sbi", "default")).unwrap());
    assert!(file_access::exists(&fixture.project_dir.join("target/build.lock")).unwrap());
}

#[test]
fn the_settings_give_the_target_and_t_takes_precedence() {
    let fixture = Fixture::new();
    fixture
        .dir
        .file("settings.toml", "jobs = 3\ntarget = \"mt_pth\"\n");
    let output = fixture.knapsac(&["build"], &[]);
    assert_built(&output);
    assert_eq!(
        fixture.first_work_dir(),
        fixture.work_dir("mt_pth", "default")
    );
    file_access::remove_file(&fixture.dir.join("sac2c.log")).unwrap();
    let output = fixture.knapsac(&["debug", "Matrix", "-t", "seq"], &[]);
    assert_debugged(&output);
    assert_eq!(fixture.first_work_dir(), fixture.work_dir("seq", "default"));
}

#[test]
fn knapsac_settings_gives_another_file() {
    let fixture = Fixture::new();
    fixture.dir.file("settings.toml", "target = \"mt_pth\"\n");
    let other = fixture.dir.file("other.toml", "target = \"cuda\"\n");
    let output = fixture.knapsac(
        &["debug", "Matrix", "--profile", "release"],
        &[("KNAPSAC_SETTINGS", &other)],
    );
    assert_debugged(&output);
    assert_eq!(
        fixture.first_work_dir(),
        fixture.work_dir("cuda", "release")
    );
    // A missing file means the defaults.
    file_access::remove_file(&fixture.dir.join("sac2c.log")).unwrap();
    let missing = fixture.dir.join("missing.toml");
    let output = fixture.knapsac(&["build"], &[("KNAPSAC_SETTINGS", &missing)]);
    assert_built(&output);
    assert_eq!(
        fixture.first_work_dir(),
        fixture.work_dir("default_sbi", "default")
    );
}

#[test]
fn knapsac_settings_must_be_absolute() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(
        &["build"],
        &[("KNAPSAC_SETTINGS", Path::new("settings.toml"))],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: KNAPSAC_SETTINGS is `settings.toml`, which is not an absolute path\n"
    );
}

#[test]
fn an_unknown_field_or_an_invalid_target_in_the_settings_is_an_error() {
    let fixture = Fixture::new();
    let path = fixture
        .dir
        .file("settings.toml", "jobs = 2\ntargets = \"seq\"\n");
    let output = fixture.knapsac(&["build"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!(
            "error: `{}`, line 2: invalid `targets`\n  it is not a field of the settings file\n",
            path.display()
        )
    );
    for name in ["../x", "a/b"] {
        file_access::write(&path, format!("target = \"{name}\"\n")).unwrap();
        // Also with `-t`: the file is checked when it is read.
        let output = fixture.knapsac(&["build", "-t", "seq"], &[]);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            stderr(&output),
            format!(
                "error: `{}`, line 1: invalid `target`\n  `{name}` is not a valid target: a target's name consists of ASCII letters, digits and `_`, and is at most 64 characters long\n",
                path.display()
            )
        );
    }
    assert!(!file_access::exists(&fixture.dir.join("sac2c.log")).unwrap());
}

#[test]
fn an_invalid_target_of_t_is_a_wrong_command_line() {
    let fixture = Fixture::new();
    let long = "a".repeat(65);
    for name in ["../x", "a/b", long.as_str()] {
        let output = fixture.knapsac(&["build", "-t", "seq", "-t", name], &[]);
        assert_eq!(output.status.code(), Some(2), "{name}");
        assert_eq!(
            stderr(&output),
            format!(
                "error: `{name}` is not a valid target: a target's name consists of ASCII letters, digits and `_`, and is at most 64 characters long\n"
            )
        );
    }
    assert!(!file_access::exists(&fixture.dir.join("sac2c.log")).unwrap());
}

#[test]
fn run_and_debug_take_one_target() {
    let fixture = Fixture::new();
    for command in ["run", "debug"] {
        let output = fixture.knapsac(&[command, "-t", "seq", "-target", "cuda"], &[]);
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(
            stderr(&output),
            format!(
                "error: knapsac {command} takes one target, but -t is given 2 times\n  To build several targets at once, use `knapsac build`.\n"
            )
        );
    }
    let output = fixture.knapsac(&["build", "-t", "seq", "-target", "cuda"], &[]);
    assert_built(&output);
    assert_eq!(fixture.first_work_dir(), fixture.work_dir("seq", "default"));
}

#[test]
fn a_project_directory_with_a_space_is_refused() {
    let fixture = Fixture::with_project("my matrix", &format!("sac2c {RELEASE}\n"));
    let output = fixture.knapsac(&["build"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!(
            "error: the project's directory `{}` contains the character ' ', which `sac2c` cannot pass to the linker\n  Move the project to a directory without it.\n",
            fixture.project_dir.display()
        )
    );
    assert!(!file_access::exists(&fixture.project_dir.join("target")).unwrap());
}

#[test]
fn another_release_of_sac2c_gives_a_warning_once() {
    let fixture = Fixture::with_project("matrix", "sac2c 9.9.9-Next\nbuild-type: RELEASE\n");
    let output = fixture.knapsac(&["build", "-t", "seq", "-t", "mt_pth"], &[]);
    assert_built(&output);
    let warning = format!(
        "warning: sac2c 9.9.9 is installed, but this KnapSaC knows the options of sac2c {RELEASE}\n"
    );
    assert_eq!(
        stderr(&output).matches(&warning).count(),
        1,
        "{}",
        stderr(&output)
    );
    // Not for a development build of the same release.
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["build"], &[]);
    assert!(!stderr(&output).contains("warning:"), "{}", stderr(&output));
}

#[test]
fn a_failed_sac2c_v_is_an_error() {
    let fixture = Fixture::new();
    file_access::remove_file(&fixture.dir.join("sac2c-version")).unwrap();
    let output = fixture.knapsac(&["build"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("error: `sac2c -V` failed with exit code 1"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn verbose_prints_every_call_of_sac2c() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["--verbose", "build", "-t", "seq"], &[]);
    assert_built(&output);
    let sac2c = fixture.sac2c.as_os_str();
    let project = &fixture.project_dir;
    let file = project.join("src/Matrix.sac");
    let out = project.join("target/seq/default/modules/matrix/Matrix");
    let line = |words: &[&OsStr]| {
        let words = std::iter::once(sac2c).chain(words.iter().copied());
        format!("Running {}\n", shell_words(words))
    };
    let text = stderr(&output);
    for expected in [
        line(&["-V"].map(OsStr::new)),
        line(&["-t", "seq", "-prsc"].map(OsStr::new)),
        line(&["-t", "seq", "-C", "TREE_OUTPUTDIR"].map(OsStr::new)),
        line(&[
            OsStr::new("-t"),
            OsStr::new("seq"),
            OsStr::new("-M"),
            file.as_os_str(),
        ]),
        line(&[
            OsStr::new("-t"),
            OsStr::new("seq"),
            OsStr::new("-o"),
            out.as_os_str(),
            file.as_os_str(),
        ]),
    ] {
        assert!(text.contains(&expected), "{expected}in:\n{text}");
    }
    // Without `--verbose`, no call is printed.
    file_access::write(&file, "module Matrix;\n// changed\n").unwrap();
    let output = fixture.knapsac(&["build", "-t", "seq"], &[]);
    assert_built(&output);
    assert!(!stderr(&output).contains("Running"), "{}", stderr(&output));
}

#[test]
fn the_calls_about_sac2c_itself_run_in_a_build_that_the_command_makes() {
    let fixture = Fixture::new();
    // No library, and one executable with the profile `release`.
    file_access::write(
        &fixture.project_dir.join("KnapSaC.toml"),
        "[package]\nname = \"matrix\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\nprofile = \"release\"\n\n[profile.release]\nsac2c = [\"-O3\"]\n",
    )
    .unwrap();
    file_access::remove_file(&fixture.project_dir.join("src/Matrix.sac")).unwrap();
    file_access::write(
        &fixture.project_dir.join("src/bench.sac"),
        "int main() { return 0; }\n",
    )
    .unwrap();
    let output = fixture.knapsac(&["build", "-t", "seq"], &[]);
    assert_built(&output);
    assert_eq!(fixture.first_work_dir(), fixture.work_dir("seq", "release"));
    assert!(
        file_access::exists(&fixture.project_dir.join("target/seq/release/bin/bench")).unwrap()
    );
    assert!(!file_access::exists(&fixture.project_dir.join("target/seq/default")).unwrap());
}

/// The installed `sac2c`, or `None` with a message if there is none.
fn installed_sac2c() -> Option<PathBuf> {
    let found = file_access::find_program(
        OsStr::new("sac2c"),
        &std::env::var_os("PATH").unwrap_or_default(),
    );
    if found.is_none() {
        eprintln!("skipped: sac2c is not installed, or not in PATH");
    }
    found
}

#[test]
fn with_the_real_sac2c_a_program_uses_its_dependencies_modules_not_those_where_knapsac_runs() {
    let Some(sac2c) = installed_sac2c() else {
        return;
    };
    let dir = TestDir::new();
    let utils = dir.dir("utils");
    file_access::write(
        &utils.join("KnapSaC.toml"),
        "[package]\nname = \"utils\"\n\n[library]\ndirs = \"src\"\n",
    )
    .unwrap();
    file_access::create_dir(&utils.join("src")).unwrap();
    let module = |value: u32| {
        format!("module Utils;\nexport all;\n\nint one()\n{{\n    return {value};\n}}\n")
    };
    file_access::write(&utils.join("src/Utils.sac"), module(1)).unwrap();
    let project_dir = dir.dir("matrix");
    file_access::write(
        &project_dir.join("KnapSaC.toml"),
        "[package]\nname = \"matrix\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n\n[dependencies]\nutils = { relative-path = \"../utils\" }\n",
    )
    .unwrap();
    file_access::create_dir(&project_dir.join("src")).unwrap();
    file_access::write(
        &project_dir.join("src/bench.sac"),
        "use StdIO: all;\nuse Utils: all;\n\nint main()\n{\n    printf(\"%d\\n\", one());\n    return 0;\n}\n",
    )
    .unwrap();

    // Another module `Utils`, built into the directory where KnapSaC runs,
    // where `sac2c` would find it first if it ran there.
    let decoy = dir.dir("decoy");
    file_access::write(&decoy.join("Utils.sac"), module(2)).unwrap();
    let status = Command::new(&sac2c)
        .arg("-o")
        .arg(&project_dir)
        .arg(decoy.join("Utils.sac"))
        .current_dir(&decoy)
        .env_remove("SAC_TREE_PATH")
        .status()
        .expect("sac2c starts");
    assert!(status.success(), "the other Utils cannot be built");

    let output = Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(["build", "-t", "seq", "--sac2c"])
        .arg(&sac2c)
        .current_dir(&project_dir)
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env("NO_COLOR", "1")
        .env_remove("KNAPSAC_SETTINGS")
        .env_remove("KNAPSAC_SAC2C")
        .env_remove("SAC_TREE_PATH")
        .output()
        .expect("the program starts");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let bench = project_dir.join("target/seq/default/bin/bench");
    let ran = Command::new(&bench)
        .current_dir(&project_dir)
        .output()
        .expect("the program starts");
    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "1\n");
}

#[test]
fn with_the_real_sac2c_a_program_calls_a_c_function_through_a_module_with_a_header() {
    let Some(sac2c) = installed_sac2c() else {
        return;
    };
    let dir = TestDir::new();
    let project_dir = dir.dir("matrix");
    file_access::write(
        &project_dir.join("KnapSaC.toml"),
        "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"lib\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n",
    )
    .unwrap();
    let lib = project_dir.join("lib");
    file_access::create_dir(&lib).unwrap();
    file_access::write(
        &lib.join("Twice.sac"),
        "module Twice;\nexport all;\n\nexternal int twice(int x);\n    #pragma linkname \"twice\"\n    #pragma linkobj \"c/twice.o\"\n    #pragma header \"twice.h\"\n",
    )
    .unwrap();
    file_access::create_dir(&lib.join("c")).unwrap();
    file_access::write(
        &lib.join("c/twice.c"),
        "#include \"twice.h\"\n\nlong twice(long x)\n{\n    return TWICE(x);\n}\n",
    )
    .unwrap();
    // The generated C of `Twice` and of `bench` includes the header too, and
    // declares `twice` itself with SaC's `int`, which is C's `long`.
    file_access::write(
        &lib.join("c/twice.h"),
        "#define TWICE(x) (2 * (x))\nlong twice(long x);\n",
    )
    .unwrap();
    file_access::create_dir(&project_dir.join("src")).unwrap();
    file_access::write(
        &project_dir.join("src/bench.sac"),
        "use Array: {-};\nuse Twice: all;\n\nint main()\n{\n    return twice(21) - 42;\n}\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(["build", "-t", "seq", "--sac2c"])
        .arg(&sac2c)
        .current_dir(&project_dir)
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env("NO_COLOR", "1")
        .env_remove("KNAPSAC_SETTINGS")
        .env_remove("KNAPSAC_SAC2C")
        .env_remove("SAC_TREE_PATH")
        .output()
        .expect("the program starts");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let bench = project_dir.join("target/seq/default/bin/bench");
    let ran = Command::new(&bench)
        .current_dir(&project_dir)
        .output()
        .expect("the program starts");
    assert_eq!(ran.status.code(), Some(0), "{ran:?}");
}

#[test]
fn with_the_real_sac2c_a_program_calls_a_c_function_that_a_build_script_compiled_with_its_own_flag()
{
    let Some(sac2c) = installed_sac2c() else {
        return;
    };
    let dir = TestDir::new();
    let project_dir = dir.dir("matrix");
    file_access::write(
        &project_dir.join("KnapSaC.toml"),
        "[package]\nname = \"matrix\"\nbuild = \"build.sh\"\n\n[library]\ndirs = \"lib\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n",
    )
    .unwrap();
    file_access::write(
        &project_dir.join("build.sh"),
        "set -e\nmkdir -p \"$KNAPSAC_OUT_DIR/c\"\n\"$@\" -Xp -DFACTOR=2 -cc ccmod -o \"$KNAPSAC_OUT_DIR/c/twice.o\" \"$KNAPSAC_PACKAGE_DIR/lib/c/twice.c\"\n",
    )
    .unwrap();
    let lib = project_dir.join("lib");
    file_access::create_dir(&lib).unwrap();
    file_access::write(
        &lib.join("Twice.sac"),
        "module Twice;\nexport all;\n\nexternal int twice(int x);\n    #pragma linkname \"twice\"\n    #pragma linkobj \"c/twice.o\"\n",
    )
    .unwrap();
    // Without the flag of the build script, the C file does not compile, so
    // KnapSaC must not compile it itself.
    file_access::create_dir(&lib.join("c")).unwrap();
    file_access::write(
        &lib.join("c/twice.c"),
        "long twice(long x)\n{\n    return FACTOR * x;\n}\n",
    )
    .unwrap();
    file_access::create_dir(&project_dir.join("src")).unwrap();
    file_access::write(
        &project_dir.join("src/bench.sac"),
        "use Array: {-};\nuse Twice: all;\n\nint main()\n{\n    return twice(21) - 42;\n}\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(["build", "-t", "seq", "--sac2c"])
        .arg(&sac2c)
        .current_dir(&project_dir)
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env("NO_COLOR", "1")
        .env_remove("KNAPSAC_SETTINGS")
        .env_remove("KNAPSAC_SAC2C")
        .env_remove("SAC_TREE_PATH")
        .output()
        .expect("the program starts");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let bench = project_dir.join("target/seq/default/bin/bench");
    let ran = Command::new(&bench)
        .current_dir(&project_dir)
        .output()
        .expect("the program starts");
    assert_eq!(ran.status.code(), Some(0), "{ran:?}");
}

/// The lines of a build script that compile `c/twice.c` of its package into
/// `twice.o` in its working directory, which then make the library `twice`.
const TWICE_OBJECT: &str =
    "set -e\n\"$@\" -cc ccmod -o \"$PWD/twice.o\" \"$KNAPSAC_PACKAGE_DIR/c/twice.c\"\n";

/// The lines of a build script that make the shared library `twice` from
/// `twice.o`, without the path where it is made.
const TWICE_SHARED: &str = "case \"$(uname)\" in\n  Darwin) cc -dynamiclib -install_name @rpath/libtwice.dylib -o \"$KNAPSAC_OUT_DIR/libtwice.dylib\" twice.o ;;\n  *) cc -shared -o \"$KNAPSAC_OUT_DIR/libtwice.so\" twice.o ;;\nesac\n";

/// With the installed `sac2c`, builds and runs the program `bench` of the
/// project `matrix`, which calls the C function `twice` through the module
/// `Twice` of the package `twice` with `#pragma linkwith "twice"`. The
/// build script of `twice` makes the library with the lines of `library`
/// after [`TWICE_OBJECT`]. `twice` is a path dependency, or with `from_git`
/// a package from Git, whose script runs into a script entry in the cache.
fn build_and_run_with_a_library_of_a_build_script(library: &str, from_git: bool) {
    let Some(sac2c) = installed_sac2c() else {
        return;
    };
    let dir = TestDir::new();
    let script = format!("{TWICE_OBJECT}{library}");
    let files = [
        (
            "KnapSaC.toml",
            "[package]\nname = \"twice\"\nbuild = \"build.sh\"\n\n[library]\ndirs = \"lib\"\n",
        ),
        ("build.sh", script.as_str()),
        (
            "lib/Twice.sac",
            "module Twice;\nexport all;\n\nexternal int twice(int x);\n    #pragma linkname \"twice\"\n    #pragma linkwith \"twice\"\n",
        ),
        ("c/twice.c", "long twice(long x)\n{\n    return 2 * x;\n}\n"),
    ];
    let dependency = if from_git {
        let remote = dir.bare_remote("twice", &files);
        run_git(git_command().arg("--git-dir").arg(&remote).args([
            "config",
            "uploadpack.allowFilter",
            "true",
        ]))
        .unwrap();
        dir.tag(&remote, "v0.1.0", false);
        format!("{{ git = \"{}\", version = \"0.1\" }}", remote.display())
    } else {
        let twice = dir.dir("twice");
        for (path, contents) in files {
            let path = twice.join(path);
            file_access::create_dir_all(path.parent().unwrap()).unwrap();
            file_access::write(&path, contents).unwrap();
        }
        "{ relative-path = \"../twice\" }".to_string()
    };
    let project_dir = dir.dir("matrix");
    file_access::write(
        &project_dir.join("KnapSaC.toml"),
        format!(
            "[package]\nname = \"matrix\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n\n[dependencies]\ntwice = {dependency}\n"
        ),
    )
    .unwrap();
    file_access::create_dir(&project_dir.join("src")).unwrap();
    file_access::write(
        &project_dir.join("src/bench.sac"),
        "use Array: {-};\nuse Twice: all;\n\nint main()\n{\n    return twice(21) - 42;\n}\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(["build", "-t", "seq", "--sac2c"])
        .arg(&sac2c)
        .current_dir(&project_dir)
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env("NO_COLOR", "1")
        .env_remove("KNAPSAC_SETTINGS")
        .env_remove("KNAPSAC_SAC2C")
        .env_remove("SAC_TREE_PATH")
        .output()
        .expect("the program starts");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    if from_git {
        assert!(file_access::exists(&dir.path().join("cache/script")).unwrap());
    }
    let bench = project_dir.join("target/seq/default/bin/bench");
    let ran = Command::new(&bench)
        .current_dir(&project_dir)
        .output()
        .expect("the program starts");
    assert_eq!(ran.status.code(), Some(0), "{ran:?}");
}

#[test]
fn with_the_real_sac2c_a_program_calls_a_c_function_from_a_static_library_of_a_build_script() {
    build_and_run_with_a_library_of_a_build_script(
        "ar rcs \"$KNAPSAC_OUT_DIR/libtwice.a\" twice.o\n",
        false,
    );
}

#[test]
fn with_the_real_sac2c_a_program_calls_a_c_function_from_a_shared_library_of_a_build_script() {
    build_and_run_with_a_library_of_a_build_script(TWICE_SHARED, false);
}

#[test]
fn with_the_real_sac2c_a_program_calls_a_c_function_from_a_shared_library_in_a_script_entry() {
    build_and_run_with_a_library_of_a_build_script(TWICE_SHARED, true);
}
