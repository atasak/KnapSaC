//! Tests of what `knapsac build`, `run` and `debug` do before they build:
//! the settings file, the targets, the check of the project's directory and
//! the warning for another release of `sac2c` (see "Targets", "Paths" and
//! "The settings file" in `doc/design/building-and-running.md`).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use knapsac::file_access::{self, WARNING};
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
        let sac2c = dir.sac2c(&[]);
        dir.file("sac2c-version", version);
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

/// Checks that the command got past everything that this step does, to the
/// temporary end of the command.
fn assert_temporary_end(output: &Output, command: &str) {
    assert_eq!(output.status.code(), Some(1), "{}", stderr(output));
    assert!(
        stderr(output).contains(&format!("error: knapsac {command} does not work yet")),
        "{}",
        stderr(output)
    );
}

#[test]
fn without_t_or_settings_the_target_is_default_sbi() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["build"], &[]);
    assert_temporary_end(&output, "build");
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
    assert_temporary_end(&output, "build");
    assert_eq!(
        fixture.first_work_dir(),
        fixture.work_dir("mt_pth", "default")
    );
    file_access::remove_file(&fixture.dir.join("sac2c.log")).unwrap();
    let output = fixture.knapsac(&["run", "-t", "seq"], &[]);
    assert_temporary_end(&output, "run");
    assert_eq!(fixture.first_work_dir(), fixture.work_dir("seq", "default"));
}

#[test]
fn knapsac_settings_gives_another_file() {
    let fixture = Fixture::new();
    fixture.dir.file("settings.toml", "target = \"mt_pth\"\n");
    let other = fixture.dir.file("other.toml", "target = \"cuda\"\n");
    let output = fixture.knapsac(
        &["debug", "--profile", "release"],
        &[("KNAPSAC_SETTINGS", &other)],
    );
    assert_temporary_end(&output, "debug");
    assert_eq!(
        fixture.first_work_dir(),
        fixture.work_dir("cuda", "release")
    );
    // A missing file means the defaults.
    file_access::remove_file(&fixture.dir.join("sac2c.log")).unwrap();
    let missing = fixture.dir.join("missing.toml");
    let output = fixture.knapsac(&["build"], &[("KNAPSAC_SETTINGS", &missing)]);
    assert_temporary_end(&output, "build");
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
    assert_temporary_end(&output, "build");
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
    assert_temporary_end(&output, "build");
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
        stderr(&output).contains("error: `sac2c -V` failed"),
        "{}",
        stderr(&output)
    );
}
