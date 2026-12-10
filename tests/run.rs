//! Tests of `knapsac run` (see "`knapsac run`" in
//! `doc/design/building-and-running.md`), with a stand-in for `sac2c` whose
//! programs are shell scripts. One test uses the installed `sac2c`, and is
//! skipped without it.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use knapsac::file_access::git::git_command;
use knapsac::file_access::{self, WARNING};
use knapsac::git::run_git;
use knapsac::sac2c::options::RELEASE;
use knapsac::testing::TestDir;

/// The program `bench`: it prints its directory and its arguments, then
/// waits for the file `$WAIT_FOR` if it is set, after it created
/// `$WAIT_FOR.started`, kills itself with `$SIGNAL` if it is set, and exits
/// with `$EXIT_CODE`, or 0.
const BENCH: &str = "use Fft: all;\n#program pwd\n#program for a in \"$@\"; do printf '[%s]\\n' \"$a\"; done\n#program if [ -n \"$WAIT_FOR\" ]; then : > \"$WAIT_FOR.started\"; while [ ! -e \"$WAIT_FOR\" ]; do sleep 0.05; done; fi\n#program if [ -n \"$SIGNAL\" ]; then kill -s \"$SIGNAL\" $$; fi\n#program exit \"${EXIT_CODE:-0}\"\n";

/// A test directory with a stand-in for `sac2c`, the package `fft` in a
/// remote, and the project `matrix` with the library `Matrix` and the
/// executables `bench`, which uses `Fft` and has the profile `release`, and
/// `solve`, which uses `Matrix`.
struct Fixture {
    dir: TestDir,
    project_dir: PathBuf,
    sac2c: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        Self::with_fft_script(None)
    }

    /// The fixture, in which `fft` has the build script `build.sh` with
    /// `script`, if given.
    fn with_fft_script(script: Option<&str>) -> Self {
        let dir = TestDir::new();
        let (fft_toml, script) = match script {
            Some(script) => (
                "[package]\nname = \"fft\"\nbuild = \"build.sh\"\n\n[library]\ndirs = \"src\"\n",
                Some(("build.sh", script)),
            ),
            None => (
                "[package]\nname = \"fft\"\n\n[library]\ndirs = \"src\"\n",
                None,
            ),
        };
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
        let mut fft_files = vec![
            ("KnapSaC.toml", fft_toml),
            ("src/Fft.sac", "module Fft;\nuse Twiddle: all;\n"),
            ("src/Twiddle.sac", "module Twiddle;\n"),
            ("src/Plot.sac", "module Plot;\n"),
        ];
        fft_files.extend(script);
        let fft = dir.bare_remote("fft", &fft_files);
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
        file_access::write(&project_dir.join("src/bench.sac"), BENCH).unwrap();
        file_access::write(
            &project_dir.join("src/solve.sac"),
            "use Matrix: all;\n#program echo solve\n",
        )
        .unwrap();
        Fixture {
            dir,
            project_dir,
            sac2c,
        }
    }

    /// The command `knapsac <args>` in `current_dir`, with the stand-in for
    /// `sac2c` and the environment variables `env`, without
    /// `KNAPSAC_SETTINGS`, `KNAPSAC_SAC2C`, `KNAPSAC_HOME` and
    /// `SAC_TREE_PATH`.
    fn command(&self, args: &[&str], current_dir: &Path, env: &[(&str, &OsStr)]) -> Command {
        for dir in [current_dir, self.dir.path()] {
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
            .current_dir(current_dir)
            .env("KNAPSAC_TEST_DIR", self.dir.path())
            .env("NO_COLOR", "1")
            .env_remove("KNAPSAC_SETTINGS")
            .env_remove("KNAPSAC_SAC2C")
            .env_remove("KNAPSAC_HOME")
            .env_remove("SAC_TREE_PATH")
            .env_remove("WAIT_FOR")
            .env_remove("SIGNAL")
            .env_remove("EXIT_CODE");
        for (name, value) in env {
            command.env(name, value);
        }
        command
    }

    /// Starts `knapsac <args>` in the project's directory, with its output
    /// thrown away.
    fn spawn(&self, args: &[&str], env: &[(&str, &OsStr)]) -> Child {
        self.command(args, &self.project_dir, env)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the program starts")
    }

    /// Runs `knapsac <args>` in the project's directory.
    fn knapsac(&self, args: &[&str], env: &[(&str, &OsStr)]) -> Output {
        self.command(args, &self.project_dir, env)
            .output()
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

    /// The directory `target/default_sbi/<profile>` of the project.
    fn build_dir(&self, profile: &str) -> PathBuf {
        self.project_dir.join("target/default_sbi").join(profile)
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

/// `path` with `suffix` added to its file name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

fn set_modified(path: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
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

/// Sends `signal` to the process, or the process group if `pid` is
/// negative, with the program `kill`.
fn kill(signal: &str, pid: i64) {
    let status = Command::new("kill")
        .args(["-s", signal, "--", &pid.to_string()])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn run_builds_only_what_the_executable_needs_and_runs_it_with_its_arguments() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["run", "bench", "--", "a", "b c", "--x", "-O3"], &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        format!(
            "{}\n[a]\n[b c]\n[--x]\n[-O3]\n",
            fixture.project_dir.display()
        )
    );
    let calls = fixture.calls();
    // `solve` is neither scanned nor built, and nor is `Plot`, which nothing
    // uses.
    assert!(
        !calls.iter().any(|call| call.contains("solve.sac")),
        "{calls:#?}"
    );
    assert!(!file_access::exists(&fixture.build_dir("release").join("bin/solve")).unwrap());
    assert!(!file_access::exists(&fixture.build_dir("default").join("bin")).unwrap());
    assert!(fixture.entries("Plot").is_empty());
    // The library is built, with its own profile.
    assert!(
        file_access::exists(&fixture.build_dir("default").join("modules/matrix/Matrix")).unwrap()
    );
    // The use of the build entries of `Fft` and `Twiddle` is recorded.
    let entries = [fixture.entries("Fft"), fixture.entries("Twiddle")].concat();
    assert_eq!(entries.len(), 2, "{entries:?}");
    let old = SystemTime::now() - Duration::from_secs(3600);
    for entry in &entries {
        set_modified(&with_suffix(entry, ".ran"), old);
        set_modified(&with_suffix(entry, ".compiled"), old);
    }
    let output = fixture.knapsac(&["run", "bench"], &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    for entry in &entries {
        assert!(
            modified(&with_suffix(entry, ".ran")) > old,
            "{}",
            entry.display()
        );
    }
    // `knapsac build` does not record a run.
    for entry in &entries {
        set_modified(&with_suffix(entry, ".ran"), old);
    }
    let output = fixture.knapsac(&["build"], &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    for entry in &entries {
        assert_eq!(modified(&with_suffix(entry, ".ran")), old);
        assert!(modified(&with_suffix(entry, ".compiled")) > old);
    }
}

#[test]
fn run_records_the_use_of_the_script_entry_of_a_package_that_the_program_uses() {
    let fixture = Fixture::with_fft_script(Some("echo shared > \"$KNAPSAC_OUT_DIR/libfftw.so\"\n"));
    let output = fixture.knapsac(&["build"], &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let script = fixture.dir.path().join("cache/script");
    let entries: Vec<PathBuf> = file_access::read_dir(&script)
        .unwrap()
        .into_iter()
        .flat_map(|package| file_access::read_dir(&package).unwrap())
        .flat_map(|commit| file_access::read_dir(&commit).unwrap())
        .filter(|path| file_access::metadata(path).unwrap().is_dir())
        .collect();
    assert_eq!(entries.len(), 1, "{entries:?}");
    let ran = with_suffix(&entries[0], ".ran");
    let old = SystemTime::now() - Duration::from_secs(3600);
    set_modified(&ran, old);
    let output = fixture.knapsac(&["run", "bench"], &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(modified(&ran) > old);
    // `bench` was built with the output of the script.
    let calls = fixture.calls();
    let bench = calls
        .iter()
        .find(|call| call.contains(" -o ") && call.ends_with("/src/bench.sac"))
        .unwrap_or_else(|| panic!("{calls:#?}"));
    assert!(
        bench.contains(&format!(" -E {} ", entries[0].display())),
        "{bench}"
    );
}

#[test]
fn the_executable_s_profile_is_used_unless_profile_is_given() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["run", "bench"], &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let bench = fixture.build_dir("release").join("bin/bench");
    let compiles = |calls: &[String]| -> Vec<String> {
        calls
            .iter()
            .filter(|call| call.contains(" -o ") && call.ends_with("/src/bench.sac"))
            .cloned()
            .collect()
    };
    let calls = compiles(&fixture.calls());
    assert_eq!(calls.len(), 1, "{calls:#?}");
    assert!(
        calls[0].starts_with(&format!("-t default_sbi -O3 -o {} ", bench.display())),
        "{}",
        calls[0]
    );

    let output = fixture.knapsac(&["run", "bench", "--profile", "default"], &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let bench = fixture.build_dir("default").join("bin/bench");
    let calls = compiles(&fixture.calls());
    assert_eq!(calls.len(), 2, "{calls:#?}");
    assert!(
        calls[1].starts_with(&format!("-t default_sbi -o {} ", bench.display())),
        "{}",
        calls[1]
    );
}

#[test]
fn the_only_executable_needs_no_name_and_several_are_listed() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["run"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: the project has several executables, so `knapsac run` needs the name of one\n  Its executables are: bench, solve\n"
    );
    let output = fixture.knapsac(&["run", "plot"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: the project has no executable `plot`\n  Its executables are: bench, solve\n"
    );
    // Nothing called `sac2c`.
    assert!(fixture.calls().is_empty());

    // With only `solve`, its name may be left out.
    let toml = fixture.project_dir.join("KnapSaC.toml");
    let text = file_access::read_to_string(&toml).unwrap();
    let text = text.replace(
        "[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\nprofile = \"release\"\n\n",
        "",
    );
    file_access::write(&toml, text).unwrap();
    let output = fixture.knapsac(&["run"], &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), "solve\n");
}

#[test]
fn knapsac_exits_with_the_program_s_exit_code() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["run", "bench"], &[("EXIT_CODE", OsStr::new("3"))]);
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert!(!stderr(&output).contains("error"), "{}", stderr(&output));
}

#[test]
fn a_program_killed_by_a_signal_gives_128_plus_its_number() {
    let fixture = Fixture::new();
    let output = fixture.knapsac(&["run", "bench"], &[("SIGNAL", OsStr::new("SEGV"))]);
    assert_eq!(output.status.code(), Some(139), "{}", stderr(&output));
    assert!(
        stderr(&output).ends_with("\nerror: bench was killed by signal 11 (SIGSEGV)\n"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn the_program_runs_in_the_current_directory_also_in_a_subdirectory() {
    let fixture = Fixture::new();
    let subdirectory = fixture.project_dir.join("src/linalg");
    let output = fixture
        .command(&["run", "bench"], &subdirectory, &[])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), format!("{}\n", subdirectory.display()));
    assert!(file_access::exists(&fixture.build_dir("release").join("bin/bench")).unwrap());
}

#[test]
fn while_the_program_runs_build_and_cache_clean_do_not_wait_for_it() {
    let fixture = Fixture::new();
    let go = fixture.dir.join("go");
    let started = with_suffix(&go, ".started");
    let mut run = fixture.spawn(&["run", "bench"], &[("WAIT_FOR", go.as_os_str())]);
    wait_until("the program starts", || {
        file_access::exists(&started).unwrap()
    });
    let mut build = fixture.spawn(&["build"], &[]);
    assert!(wait_for(&mut build, "knapsac build").success());
    let mut clean = fixture.spawn(&["cache", "clean", "--all"], &[]);
    assert!(wait_for(&mut clean, "knapsac cache clean").success());
    assert!(run.try_wait().unwrap().is_none(), "the program ended early");
    file_access::write(&go, "").unwrap();
    assert!(wait_for(&mut run, "knapsac run").success());
}

#[test]
fn ctrl_c_does_not_stop_knapsac_while_the_program_runs() {
    let fixture = Fixture::new();
    let go = fixture.dir.join("go");
    let started = with_suffix(&go, ".started");
    let env = [("WAIT_FOR", go.as_os_str()), ("EXIT_CODE", OsStr::new("4"))];
    let mut run = fixture.spawn(&["run", "bench"], &env);
    wait_until("the program starts", || {
        file_access::exists(&started).unwrap()
    });
    // Only KnapSaC gets it: it waits for the program, and exits with its
    // exit code.
    kill("INT", i64::from(run.id()));
    thread::sleep(Duration::from_millis(200));
    assert!(run.try_wait().unwrap().is_none(), "knapsac stopped");
    file_access::write(&go, "").unwrap();
    assert_eq!(wait_for(&mut run, "knapsac run").code(), Some(4));

    // Ctrl-C on a terminal reaches KnapSaC and the program, which stops:
    // 130, and no message.
    file_access::remove_file(&go).unwrap();
    file_access::remove_file(&started).unwrap();
    let mut run = fixture
        .command(&["run", "bench"], &fixture.project_dir, &env)
        .process_group(0)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_until("the program starts", || {
        file_access::exists(&started).unwrap()
    });
    kill("INT", -i64::from(run.id()));
    let status = wait_for(&mut run, "knapsac run");
    let mut text = String::new();
    std::io::Read::read_to_string(&mut run.stderr.take().unwrap(), &mut text).unwrap();
    assert_eq!(status.code(), Some(130), "{text}");
    assert!(!text.contains("error"), "{text}");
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
fn with_the_real_sac2c_the_program_finds_its_module_libraries_in_the_cache_and_in_target() {
    let Some(sac2c) = installed_sac2c() else {
        return;
    };
    let dir = TestDir::new();
    let fft = dir.bare_remote(
        "fft",
        &[
            (
                "KnapSaC.toml",
                "[package]\nname = \"fft\"\n\n[library]\ndirs = \"src\"\n",
            ),
            (
                "src/Fft.sac",
                "module Fft;\nexport all;\n\nint two()\n{\n    return 2;\n}\n",
            ),
        ],
    );
    run_git(git_command().arg("--git-dir").arg(&fft).args([
        "config",
        "uploadpack.allowFilter",
        "true",
    ]))
    .unwrap();
    dir.tag(&fft, "v0.3.2", false);
    let utils = dir.dir("utils");
    file_access::write(
        &utils.join("KnapSaC.toml"),
        "[package]\nname = \"utils\"\n\n[library]\ndirs = \"src\"\n",
    )
    .unwrap();
    file_access::create_dir(&utils.join("src")).unwrap();
    file_access::write(
        &utils.join("src/Utils.sac"),
        "module Utils;\nexport all;\n\nint one()\n{\n    return 1;\n}\n",
    )
    .unwrap();
    let project_dir = dir.dir("matrix");
    file_access::write(
        &project_dir.join("KnapSaC.toml"),
        format!(
            "[package]\nname = \"matrix\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n\n[dependencies]\nfft = {{ git = \"{}\", version = \"0.3\" }}\nutils = {{ relative-path = \"../utils\" }}\n",
            fft.display()
        ),
    )
    .unwrap();
    file_access::create_dir(&project_dir.join("src")).unwrap();
    file_access::write(
        &project_dir.join("src/bench.sac"),
        "use Array: {+};\nuse StdIO: all;\nuse Fft: all;\nuse Utils: all;\n\nint main()\n{\n    printf(\"%d\\n\", one() + two());\n    return 0;\n}\n",
    )
    .unwrap();
    for checked in [project_dir.as_path(), dir.path()] {
        let found = git_command()
            .arg("-C")
            .arg(checked)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .unwrap();
        assert!(
            !found.status.success(),
            "a repository around {}",
            checked.display()
        );
    }
    let output = Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(["run", "-t", "seq", "--sac2c"])
        .arg(&sac2c)
        .current_dir(&project_dir)
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env("NO_COLOR", "1")
        .env_remove("KNAPSAC_SETTINGS")
        .env_remove("KNAPSAC_SAC2C")
        .env_remove("KNAPSAC_HOME")
        .env_remove("SAC_TREE_PATH")
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("DYLD_LIBRARY_PATH")
        .output()
        .expect("the program starts");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), "3\n");
}
