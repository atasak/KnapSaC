use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use crate::build::BuildError;
use crate::cache::Cache;
use crate::commands::build::{BuildRequest, build};
use crate::commands::cache::{Selection, clean};
use crate::commands::update::update;
use crate::file_access;
use crate::file_access::git::git_command;
use crate::git::run_git;
use crate::output::{Output, Verbosity};
use crate::project::ProjectLock;
use crate::resolution::ResolutionError;
use crate::sac2c::command_line::{CommandKind, split};
use crate::sac2c::profile::ProfileChoice;
use crate::sac2c::{Sac2c, Target};
use crate::testing::{OutputBuffer, TestDir, no_index, no_output};

/// Writes `contents` to `path`, with any missing parents.
fn write(path: &Path, contents: &str) {
    file_access::create_dir_all(path.parent().unwrap()).unwrap();
    file_access::write(path, contents).unwrap();
}

/// The `KnapSaC.toml` of the package `name` with the library `src` and the
/// lines of `rest` after it.
fn toml(name: &str, rest: &str) -> String {
    format!("[package]\nname = \"{name}\"\n\n[library]\ndirs = \"src\"\n\n{rest}")
}

/// What a test gives `knapsac build`.
#[derive(Default)]
struct Args<'a> {
    /// `-t`, or `seq` if empty.
    targets: &'a [&'a str],
    /// The options of `sac2c`.
    options: &'a [&'a str],
    /// `--profile`.
    profile: Option<&'a str>,
    /// `--jobs`, or 1.
    jobs: Option<usize>,
    /// `--locked`.
    locked: bool,
}

/// A test directory with a stand-in for `sac2c`, which finds the standard
/// library's `StdIO` itself, and the project `matrix` in `matrix/`, which
/// is the design's example.
struct Setup {
    dir: TestDir,
    sac2c: Sac2c,
    project_dir: PathBuf,
    /// The remote of `fft`.
    fft: PathBuf,
    utils: PathBuf,
}

impl Setup {
    /// The design's example, with `[profile.<name>]` tables and the
    /// executable's profile from `profiles`, which is added to
    /// `KnapSaC.toml`.
    fn with_profiles(profiles: &str) -> Self {
        Self::with(profiles, &[])
    }

    /// The design's example, with `[profile.<name>]` tables as in
    /// [`with_profiles`](Setup::with_profiles), and the files `fft` of the
    /// package `fft`, which replace those with the same path.
    fn with(profiles: &str, fft: &[(&str, &str)]) -> Self {
        Self::with_in(TestDir::new(), profiles, fft)
    }

    /// The setup of [`with`](Setup::with), in `dir`.
    fn with_in(dir: TestDir, profiles: &str, fft: &[(&str, &str)]) -> Self {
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

        let fft_toml = toml("fft", "");
        let mut fft_files = vec![
            ("KnapSaC.toml", fft_toml.as_str()),
            ("src/Fft.sac", "module Fft;\nuse Twiddle: all;\n"),
            ("src/Twiddle.sac", "module Twiddle;\n"),
            ("src/Plot.sac", "module Plot;\nuse StdIO: all;\n"),
        ];
        for (path, contents) in fft {
            fft_files.retain(|(other, _)| other != path);
            fft_files.push((path, contents));
        }
        let fft = dir.bare_remote("fft", &fft_files);
        run_git(git_command().arg("--git-dir").arg(&fft).args([
            "config",
            "uploadpack.allowFilter",
            "true",
        ]))
        .unwrap();
        dir.tag(&fft, "v0.3.2", false);
        let utils = dir.dir("utils");
        write(&utils.join("KnapSaC.toml"), &toml("utils", ""));
        write(
            &utils.join("src/Utils.sac"),
            "module Utils;\nuse StdIO: all;\n",
        );
        let setup = Setup {
            dir,
            sac2c: Sac2c::new(sac2c, None),
            project_dir,
            fft,
            utils,
        };
        setup.manifest(profiles);
        write(
            &setup.project_dir.join("src/linalg/Matrix.sac"),
            "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n",
        );
        write(
            &setup.project_dir.join("src/linalg/solve/Solve.sac"),
            "module Solve;\nuse Matrix: all;\n",
        );
        write(
            &setup.project_dir.join("src/bench.sac"),
            "use Solve: all;\nuse StdIO: all;\n",
        );
        setup
    }

    fn new() -> Self {
        Self::with_profiles("")
    }

    /// Writes the project's `KnapSaC.toml`, with `extra` at the end and the
    /// requirement `fft` on `fft`.
    fn manifest_with(&self, extra: &str, fft: &str) {
        let (profile, tables) = match extra.split_once('\n') {
            Some((first, rest)) if first.starts_with("profile = ") => (format!("{first}\n"), rest),
            _ => (String::new(), extra),
        };
        write(
            &self.project_dir.join("KnapSaC.toml"),
            &format!(
                "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src/linalg\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n{profile}\n[dependencies]\nfft = {{ git = \"{}\", version = \"{fft}\" }}\nutils = {{ relative-path = \"../utils\" }}\n{tables}",
                self.fft.display()
            ),
        );
    }

    fn manifest(&self, extra: &str) {
        self.manifest_with(extra, "0.3");
    }

    fn cache_dir(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    /// Runs `knapsac build` with `args`, and gives its result and what it
    /// printed.
    fn run(&self, args: &Args<'_>) -> (Result<(), crate::Error>, String) {
        let buffer = OutputBuffer::default();
        let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
        let result = self.run_with(args, &output);
        (result, buffer.text())
    }

    fn run_with(&self, args: &Args<'_>, output: &Output) -> Result<(), crate::Error> {
        self.run_in(&self.project_dir, args, output)
    }

    /// Runs `knapsac build` with `args` in the project in `project_dir`.
    fn run_in(
        &self,
        project_dir: &Path,
        args: &Args<'_>,
        output: &Output,
    ) -> Result<(), crate::Error> {
        let words: Vec<OsString> = args.options.iter().map(OsString::from).collect();
        let options = split(&words, CommandKind::Build, &|_| false, project_dir)
            .unwrap()
            .options;
        let names: &[&str] = if args.targets.is_empty() {
            &["seq"]
        } else {
            args.targets
        };
        let targets: Vec<Target> = names
            .iter()
            .map(|name| Target::new(name).unwrap())
            .collect();
        let profile = args
            .profile
            .map(|name| name.parse::<ProfileChoice>().unwrap());
        let cache_root = self.cache_dir();
        let request = BuildRequest {
            project_dir,
            cache_root: &cache_root,
            index: &no_index(),
            sac2c: &self.sac2c,
            targets: &targets,
            profile: profile.as_ref(),
            options: &options,
            debug: false,
            jobs: NonZeroUsize::new(args.jobs.unwrap_or(1)).unwrap(),
            locked: args.locked,
        };
        build(&request, output)
    }

    /// Builds for `seq` with the options `options`, which must succeed, and
    /// gives the units that it compiled.
    fn build(&self, options: &[&str]) -> Vec<String> {
        let (result, text) = self.run(&Args {
            options,
            ..Args::default()
        });
        if let Err(error) = result {
            panic!("{error}: {error:?}\n{text}");
        }
        self.compiled()
    }

    /// The calls of `sac2c` since the last call of this function or
    /// [`compiled`](Setup::compiled), each with its arguments.
    fn calls(&self) -> Vec<String> {
        let log = self.dir.join("sac2c-calls.log");
        let text = file_access::read_to_string(&log).unwrap_or_default();
        let _ = file_access::remove_file(&log);
        text.lines().map(String::from).collect()
    }

    /// The calls of `sac2c` that compile, since the last call.
    fn compiles(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|line| line.contains(" -o "))
            .collect()
    }

    /// The names of the files that were compiled since the last call,
    /// without `.sac`, such as `Utils` or `bench`.
    fn compiled(&self) -> Vec<String> {
        self.compiles()
            .iter()
            .map(|line| {
                let file = line.rsplit(' ').next().unwrap();
                Path::new(file)
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    /// The directory `target/<target>/<profile>` of the project.
    fn build_dir(&self, target: &str, profile: &str) -> PathBuf {
        self.project_dir.join("target").join(target).join(profile)
    }
}

/// The lines of `text` that start with `Compiling` or `Finished`, with the
/// time of `Finished` left out.
fn status_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with("Compiling") || line.starts_with("Finished"))
        .map(|line| match line.rsplit_once(" in ") {
            Some((start, time)) if line.starts_with("Finished") && time.ends_with('s') => {
                start.to_string()
            }
            _ => line.to_string(),
        })
        .collect()
}

/// The only entry in `dir` that is a directory.
fn only_dir(dir: &Path) -> PathBuf {
    let dirs: Vec<PathBuf> = file_access::read_dir(dir)
        .unwrap()
        .into_iter()
        .filter(|path| file_access::metadata(path).unwrap().is_dir())
        .collect();
    assert_eq!(dirs.len(), 1, "{dirs:?}");
    dirs[0].clone()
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

#[test]
fn the_calls_of_the_design_s_example() {
    let setup = Setup::new();
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    let calls = setup.calls();
    let compiles: Vec<String> = calls
        .iter()
        .filter(|line| line.contains(" -o "))
        .cloned()
        .collect();

    let cache = setup.cache_dir();
    let fft = only_dir(&cache.join("build"));
    let twiddle = only_dir(&fft.join("Twiddle"));
    let fft_module = only_dir(&fft.join("Fft"));
    let relative = |path: &Path| path.strip_prefix(&cache).unwrap().to_path_buf();
    let tmp = cache.join("tmp");
    let src = Path::new(
        calls
            .iter()
            .filter_map(|line| line.strip_prefix("-t seq -M "))
            .find(|file| file.ends_with("/src/Fft.sac"))
            .unwrap(),
    )
    .parent()
    .unwrap()
    .to_path_buf();
    assert!(src.starts_with(cache.join("src")), "{}", src.display());
    let p = &setup.project_dir;
    let modules = p.join("target/seq/default/modules");
    let t = twiddle.display();
    let f = fft_module.display();
    let m = modules.join("matrix/Matrix");
    let s = modules.join("matrix/Solve");
    let u = modules.join("utils/Utils");
    let (m, s, u) = (m.display(), s.display(), u.display());
    assert_eq!(
        compiles,
        [
            format!(
                "-t seq -o {} {}/Twiddle.sac",
                tmp.join(relative(&twiddle)).display(),
                src.display()
            ),
            format!(
                "-t seq -o {} -T {t} -L {t} {}/Fft.sac",
                tmp.join(relative(&fft_module)).display(),
                src.display()
            ),
            format!("-t seq -o {u} {}/src/Utils.sac", setup.utils.display()),
            format!(
                "-t seq -o {m} -T {f} -L {f} -T {t} -L {t} -T {u} -L {u} {}/src/linalg/Matrix.sac",
                p.display()
            ),
            format!(
                "-t seq -o {s} -T {f} -L {f} -T {m} -L {m} -T {t} -L {t} -T {u} -L {u} {}/src/linalg/solve/Solve.sac",
                p.display()
            ),
            format!(
                "-t seq -o {}/target/seq/default/bin/bench -T {f} -L {f} -T {m} -L {m} -T {s} -L {s} -T {t} -L {t} -T {u} -L {u} {}/src/bench.sac",
                p.display(),
                p.display()
            ),
        ]
    );
    // `sac2c` asked about itself, and listed what each file uses.
    for call in [
        "-V".to_string(),
        "-t seq -prsc".to_string(),
        "-t seq -C SBI".to_string(),
        format!("-t seq -M {}/Fft.sac", src.display()),
        format!("-t seq -M {}/Plot.sac", src.display()),
        format!("-t seq -M {}/Twiddle.sac", src.display()),
        format!("-t seq -M {}/src/linalg/Matrix.sac", p.display()),
        format!("-t seq -M {}/src/linalg/solve/Solve.sac", p.display()),
        format!("-t seq -M {}/src/bench.sac", p.display()),
        format!("-t seq -M {}/src/Utils.sac", setup.utils.display()),
    ] {
        assert!(calls.contains(&call), "{call}: {calls:#?}");
    }
    // The project's units ran in `work/1`, which is gone.
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    let work = setup.build_dir("seq", "default").join("work/1");
    assert!(
        log.contains(&format!("{}\nSAC_TREE_PATH unset\n", work.display())),
        "{log}"
    );
    assert!(!file_access::exists(&work).unwrap());
    assert_eq!(
        status_lines(&text),
        [
            "Compiling Twiddle (fft 0.3.2)",
            "Compiling Fft (fft 0.3.2)",
            "Compiling Utils (utils, ../utils)",
            "Compiling Matrix (matrix)",
            "Compiling Solve (matrix)",
            "Compiling bench (matrix)",
            "Finished target seq",
        ],
        "{text}"
    );
    let finished = text.lines().last().unwrap();
    assert!(
        finished.starts_with("Finished target seq in ") && finished.ends_with('s'),
        "{text}"
    );
    // The results and their fingerprints.
    let build_dir = setup.build_dir("seq", "default");
    for path in [
        "modules/matrix/Matrix/tree/host/seq/libMatrixTree.so",
        "modules/matrix/Solve/host/seq/libSolveMod.so",
        "modules/utils/Utils/tree/host/seq/libUtilsTree.so",
        "bin/bench",
        "fingerprints/modules/matrix/Matrix.toml",
        "fingerprints/modules/matrix/Solve.toml",
        "fingerprints/modules/utils/Utils.toml",
        "fingerprints/bin/bench.toml",
    ] {
        assert!(
            file_access::exists(&build_dir.join(path)).unwrap(),
            "{path}"
        );
    }
    let fingerprint =
        file_access::read_to_string(&build_dir.join("fingerprints/modules/matrix/Matrix.toml"))
            .unwrap();
    assert!(fingerprint.starts_with("fingerprint = \""), "{fingerprint}");
    assert!(
        fingerprint.ends_with("uses = [\"Fft\", \"Utils\"]\nobjects = []\nlibraries = []\n"),
        "{fingerprint}"
    );
}

#[test]
fn two_headers_in_two_packages_are_a_warning_before_the_call_and_an_object_that_is_not_there_an_error()
 {
    let setup = Setup::new();
    write(
        &setup.utils.join("src/Utils.sac"),
        "module Utils;\nuse StdIO: all;\n#pragma linkobj \"utils.o\"\n",
    );
    write(&setup.utils.join("src/utils.c"), "int utils;\n");
    write(&setup.utils.join("src/twiddle.h"), "int twiddle;\n");
    let linalg = setup.project_dir.join("src/linalg");
    write(
        &linalg.join("Matrix.sac"),
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n#pragma linkobj \"matrix.o\"\n",
    );
    write(&linalg.join("matrix.c"), "int matrix;\n");
    write(&linalg.join("twiddle.h"), "int twiddle;\n");

    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    let warning = format!(
        "Compiling Matrix (matrix)\nwarning: module Matrix in package matrix gets two headers twiddle.h, and uses the first\n  {} (matrix)\n  {} (utils)\n",
        linalg.join("twiddle.h").display(),
        setup.utils.join("src/twiddle.h").display()
    );
    assert!(text.contains(&warning), "{text}");
    // `Solve` and `bench` get both too.
    assert_eq!(text.matches("warning: ").count(), 3, "{text}");
    // A build that compiles nothing prints nothing.
    setup.compiled();
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    assert!(!text.contains("warning: "), "{text}");

    // An object that is not there fails before anything is compiled.
    write(
        &linalg.join("solve/Solve.sac"),
        "module Solve;\nuse Matrix: all;\n#pragma linkobj \"solve.o\"\n",
    );
    let (result, _) = setup.run(&Args::default());
    let error = result.unwrap_err();
    assert!(
        matches!(&error, crate::Error::Build(BuildError::NoObject { object, .. }) if object == "solve.o"),
        "{error:?}"
    );
    assert_eq!(setup.compiled(), Vec::<String>::new());
}

/// The files of `Twiddle` of the design's example, with its C file
/// `twiddle.c` and its header `twiddle.h`.
const TWIDDLE_WITH_C: [(&str, &str); 3] = [
    (
        "src/Twiddle.sac",
        "module Twiddle;\n#pragma linkobj \"twiddle.o\"\n#pragma header \"twiddle.h\"\n",
    ),
    ("src/twiddle.c", "#include \"twiddle.h\"\n"),
    ("src/twiddle.h", "int twiddle(int);\n"),
];

/// The directory `src/` of `fft` in its source entry, from the calls of
/// `sac2c -M`.
fn fft_src(calls: &[String]) -> PathBuf {
    let fft = calls
        .iter()
        .filter_map(|line| line.strip_prefix("-t seq -M "))
        .find(|file| file.ends_with("/src/Fft.sac"))
        .unwrap();
    Path::new(fft).parent().unwrap().to_path_buf()
}

/// Every file in `dir` and its subdirectories.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in file_access::read_dir(dir).unwrap() {
        if file_access::symlink_metadata(&path).unwrap().is_dir() {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[test]
fn the_calls_of_the_design_s_example_with_the_c_file_of_twiddle() {
    let setup = Setup::with("", &TWIDDLE_WITH_C);
    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    let calls = setup.calls();
    let compiles: Vec<&str> = calls
        .iter()
        .map(String::as_str)
        .filter(|line| line.contains(" -o "))
        .collect();

    let cache = setup.cache_dir();
    let fft = only_dir(&cache.join("build"));
    let twiddle = only_dir(&fft.join("Twiddle"));
    let fft_module = only_dir(&fft.join("Fft"));
    let tmp = |entry: &Path| cache.join("tmp").join(entry.strip_prefix(&cache).unwrap());
    let src = fft_src(&calls);
    let modules = setup.project_dir.join("target/seq/default/modules");
    let (p, s) = (setup.project_dir.display(), src.display());
    let (t, f) = (twiddle.display(), fft_module.display());
    let m = modules.join("matrix/Matrix");
    let so = modules.join("matrix/Solve");
    let u = modules.join("utils/Utils");
    let (m, so, u) = (m.display(), so.display(), u.display());
    let twiddle_tmp = tmp(&twiddle);
    let twiddle_cwd = format!("{}.cwd", twiddle_tmp.display());
    assert_eq!(
        compiles,
        [
            format!("-t seq -Xp -I{s} -cc ccmod -o {twiddle_cwd}/twiddle.o {s}/twiddle.c"),
            format!(
                "-t seq -Xp -I{s} -o {} {s}/Twiddle.sac",
                twiddle_tmp.display()
            ),
            format!(
                "-t seq -Xp -I{s} -o {} -T {t} -L {t} {s}/Fft.sac",
                tmp(&fft_module).display()
            ),
            format!("-t seq -o {u} {}/src/Utils.sac", setup.utils.display()),
            format!(
                "-t seq -Xp -I{s} -o {m} -T {f} -L {f} -T {t} -L {t} -T {u} -L {u} {p}/src/linalg/Matrix.sac"
            ),
            format!(
                "-t seq -Xp -I{s} -o {so} -T {f} -L {f} -T {m} -L {m} -T {t} -L {t} -T {u} -L {u} {p}/src/linalg/solve/Solve.sac"
            ),
            format!(
                "-t seq -Xp -I{s} -o {p}/target/seq/default/bin/bench -T {f} -L {f} -T {m} -L {m} -T {so} -L {so} -T {t} -L {t} -T {u} -L {u} {p}/src/bench.sac"
            ),
        ]
    );
    // The call of `Twiddle` found the object and the `.i` in its working
    // directory, but its entry holds neither.
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    let listing = format!("{twiddle_cwd}\ntwiddle.i\ntwiddle.o\nSAC_TREE_PATH unset\n");
    assert!(log.contains(&listing), "{log}");
    let files = files_under(&twiddle);
    assert!(
        files
            .iter()
            .all(|file| !file.to_string_lossy().ends_with(".o")
                && !file.to_string_lossy().ends_with(".i")),
        "{files:?}"
    );
    assert!(files.iter().any(|file| file.ends_with("libTwiddleMod.so")));
    assert!(!file_access::exists(Path::new(&twiddle_cwd)).unwrap());
}

#[test]
fn a_c_file_that_two_modules_name_is_compiled_for_each_and_an_executable_uses_ccprog() {
    let setup = Setup::new();
    let p = setup.project_dir.clone();
    write(
        &p.join("src/linalg/Matrix.sac"),
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n#pragma linkobj \"solve/common.o\"\n",
    );
    write(
        &p.join("src/linalg/solve/Solve.sac"),
        "module Solve;\nuse Matrix: all;\n#pragma linkobj \"common.o\"\n",
    );
    write(&p.join("src/linalg/solve/common.c"), "int common;\n");
    write(
        &p.join("src/bench.sac"),
        "use Solve: all;\nuse StdIO: all;\n#pragma linkobj \"bench.o\"\n",
    );
    write(&p.join("src/bench.c"), "int bench;\n");
    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    let calls = setup.calls();
    let work = setup.build_dir("seq", "default").join("work/1");
    let (w, p) = (work.display(), p.display());
    let c_calls: Vec<&str> = calls
        .iter()
        .map(String::as_str)
        .filter(|line| line.contains(" -cc "))
        .collect();
    let solve = format!("-Xp -I{p}/src/linalg/solve -Xp -I{p}/src/linalg");
    assert_eq!(
        c_calls,
        [
            format!("-t seq {solve} -cc ccmod -o {w}/solve/common.o {p}/src/linalg/solve/common.c"),
            format!("-t seq {solve} -cc ccmod -o {w}/common.o {p}/src/linalg/solve/common.c"),
            format!(
                "-t seq -Xp -I{p}/src -Xp -I{p}/src/linalg/solve -Xp -I{p}/src/linalg -cc ccprog -o {w}/bench.o {p}/src/bench.c"
            ),
        ]
    );
    // The directory of the object in a subdirectory was made in `work/1`.
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    assert!(
        log.contains(&format!("{w}\nsolve\nSAC_TREE_PATH unset\n")),
        "{log}"
    );
}

#[test]
fn a_c_file_that_does_not_compile_fails_the_build_and_leaves_no_entry() {
    let mut files = TWIDDLE_WITH_C;
    files[1].1 = "#compile-error twiddle.c:1: error: expected ';'\n";
    let setup = Setup::with("", &files);
    let (result, _) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(BuildError::CompileFailed {
        unit,
        command,
        output,
        ..
    }) = &error
    else {
        panic!("{error:?}");
    };
    assert_eq!(unit, "module Twiddle in package fft");
    assert!(command.contains(" -cc ccmod -o "), "{command}");
    assert!(command.ends_with("/src/twiddle.c"), "{command}");
    assert_eq!(output, "#compile-error twiddle.c:1: error: expected ';'\n");
    // Neither `Twiddle` nor anything after it is compiled.
    let compiled = setup.compiled();
    assert_eq!(compiled, ["twiddle"]);
    let cache = setup.cache_dir();
    let left = files_under(&cache.join("tmp"));
    assert!(left.is_empty(), "{left:?}");
    // No build entry exists.
    assert!(!file_access::exists(&cache.join("build")).unwrap());
}

#[test]
fn a_change_to_a_c_file_of_a_path_dependency_compiles_its_module_again() {
    let setup = Setup::new();
    write(
        &setup.utils.join("src/Utils.sac"),
        "module Utils;\nuse StdIO: all;\n#pragma linkobj \"utils.o\"\n",
    );
    write(&setup.utils.join("src/utils.c"), "int utils;\n");
    setup.build(&[]);
    assert_eq!(setup.build(&[]), Vec::<String>::new());
    write(&setup.utils.join("src/utils.c"), "int utils = 1;\n");
    assert_eq!(
        setup.build(&[]),
        ["utils", "Utils", "Matrix", "Solve", "bench"]
    );
}

#[test]
fn a_second_build_compiles_nothing() {
    let setup = Setup::new();
    assert_eq!(setup.build(&[]).len(), 6);
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    assert_eq!(setup.compiled(), Vec::<String>::new());
    assert_eq!(status_lines(&text), ["Finished target seq"], "{text}");
}

#[test]
fn a_change_to_utils_compiles_what_uses_it_and_nothing_in_the_cache() {
    let setup = Setup::new();
    setup.build(&[]);
    write(
        &setup.utils.join("src/Utils.sac"),
        "module Utils;\nuse StdIO: all;\n// changed\n",
    );
    assert_eq!(setup.build(&[]), ["Utils", "Matrix", "Solve", "bench"]);
}

#[test]
fn a_change_to_another_file_of_a_package_compiles_its_modules_again() {
    let setup = Setup::new();
    write(&setup.utils.join("src/utils.h"), "int f(void);\n");
    setup.build(&[]);
    write(&setup.utils.join("src/utils.h"), "int f(int);\n");
    assert_eq!(setup.build(&[]), ["Utils", "Matrix", "Solve", "bench"]);
    // A new file counts too, also in the project, for all its units.
    write(&setup.project_dir.join("README"), "matrix\n");
    assert_eq!(setup.build(&[]), ["Matrix", "Solve", "bench"]);
}

#[test]
fn a_symbolic_link_counts_with_where_it_points_but_not_with_what_it_points_to() {
    let setup = Setup::new();
    let outside = setup.dir.dir("outside");
    write(&outside.join("a.h"), "a\n");
    write(&outside.join("b.h"), "b\n");
    // Not in the library, where links are errors.
    let link = setup.utils.join("include/link.h");
    file_access::create_dir(&setup.utils.join("include")).unwrap();
    symlink(outside.join("a.h"), &link).unwrap();
    setup.build(&[]);
    write(&outside.join("a.h"), "changed\n");
    assert_eq!(setup.build(&[]), Vec::<String>::new());
    file_access::remove_file(&link).unwrap();
    symlink(outside.join("b.h"), &link).unwrap();
    assert_eq!(setup.build(&[]), ["Utils", "Matrix", "Solve", "bench"]);
}

#[test]
fn a_fifo_among_the_other_files_is_left_out() {
    let setup = Setup::new();
    setup.build(&[]);
    // Not in the library, where it is an error.
    file_access::create_dir(&setup.utils.join("include")).unwrap();
    let status = Command::new("mkfifo")
        .arg(setup.utils.join("include/pipe"))
        .status()
        .unwrap();
    assert!(status.success());
    // Reading it would wait for a writer forever.
    assert_eq!(setup.build(&[]), Vec::<String>::new());
}

#[test]
fn a_leftover_temporary_lock_file_compiles_nothing() {
    let setup = Setup::new();
    setup.build(&[]);
    write(&setup.project_dir.join(".KnapSaC.lock.tmp"), "leftover\n");
    write(&setup.utils.join(".KnapSaC.lock.tmp"), "leftover\n");
    assert_eq!(setup.build(&[]), Vec::<String>::new());
}

#[test]
fn a_file_changed_and_changed_back_compiles_nothing() {
    let setup = Setup::new();
    setup.build(&[]);
    let file = setup.project_dir.join("src/linalg/solve/Solve.sac");
    let before = file_access::read_to_string(&file).unwrap();
    write(&file, "module Solve;\nuse Matrix: all;\n// changed\n");
    write(&file, &before);
    assert_eq!(setup.build(&[]), Vec::<String>::new());
}

#[test]
fn a_failed_module_has_no_fingerprint_and_is_compiled_again() {
    let setup = Setup::new();
    setup.build(&[]);
    let solve = setup.project_dir.join("src/linalg/solve/Solve.sac");
    write(
        &solve,
        "module Solve;\nuse Matrix: all;\n#compile-error broken\n",
    );
    let (result, text) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(crate::build::BuildError::CompileFailed { unit, output, .. }) = &error
    else {
        panic!("{error:?}");
    };
    assert_eq!(unit, "module Solve in package matrix");
    assert_eq!(output, "#compile-error broken\n");
    let message = error.to_string();
    assert!(
        message.starts_with("module Solve in package matrix cannot be compiled: `sac2c -t seq ")
            && message.ends_with("/src/linalg/solve/Solve.sac` failed with exit code 1"),
        "{message}"
    );
    assert!(!text.contains("Finished"), "{text}");
    let fingerprint = setup
        .build_dir("seq", "default")
        .join("fingerprints/modules/matrix/Solve.toml");
    let kept = file_access::read_to_string(&fingerprint).unwrap();
    assert!(!kept.contains("fingerprint ="), "{kept}");
    assert_eq!(setup.compiled(), ["Solve"]);

    // Back as it was: compiled again, because it failed. `bench` used the
    // same `Solve` before, so it is up to date.
    write(&solve, "module Solve;\nuse Matrix: all;\n");
    assert_eq!(setup.build(&[]), ["Solve"]);
}

#[test]
fn a_compile_killed_by_a_signal_names_the_signal() {
    let setup = Setup::new();
    write(
        &setup.project_dir.join("src/linalg/solve/Solve.sac"),
        "module Solve;\nuse Matrix: all;\n#compile-signal SEGV\n",
    );
    let (result, _) = setup.run(&Args::default());
    let message = result.unwrap_err().to_string();
    assert!(
        message.ends_with("/src/linalg/solve/Solve.sac` was killed by signal 11 (SIGSEGV)"),
        "{message}"
    );
}

#[test]
fn a_module_that_makes_no_tree_gives_sac2c_s_output() {
    let setup = Setup::new();
    write(
        &setup.project_dir.join("src/linalg/solve/Solve.sac"),
        "module Solver;\n#compile-warning Solver is not Solve\nuse Matrix: all;\n",
    );
    let (result, text) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ crate::build::BuildError::NoTree { .. }) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(
        build_error.details(),
        [
            "Solver is not Solve",
            "Check that the file declares the module with the name of the file."
        ]
    );
    // It is not printed as well.
    assert!(!text.contains("Solver is not Solve"), "{text}");
}

#[test]
fn a_removed_executable_or_tree_is_built_again() {
    let setup = Setup::new();
    setup.build(&[]);
    let build_dir = setup.build_dir("seq", "default");
    file_access::remove_file(&build_dir.join("bin/bench")).unwrap();
    assert_eq!(setup.build(&[]), ["bench"]);
    assert!(file_access::exists(&build_dir.join("bin/bench")).unwrap());
    file_access::remove_file(&build_dir.join("modules/matrix/Solve/tree/host/seq/libSolveTree.so"))
        .unwrap();
    // `bench` used the same `Solve` before, so it is up to date.
    assert_eq!(setup.build(&[]), ["Solve"]);
    assert_eq!(setup.build(&[]), Vec::<String>::new());
}

#[test]
fn builds_for_two_targets_exist_side_by_side() {
    let setup = Setup::new();
    let (result, _) = setup.run(&Args {
        targets: &["seq"],
        ..Args::default()
    });
    result.unwrap();
    assert_eq!(setup.compiled().len(), 6);
    let (result, _) = setup.run(&Args {
        targets: &["mt_pth"],
        ..Args::default()
    });
    result.unwrap();
    assert_eq!(setup.compiled().len(), 6);
    for target in ["seq", "mt_pth"] {
        let bench = setup.build_dir(target, "default").join("bin/bench");
        assert!(file_access::exists(&bench).unwrap(), "{target}");
    }

    // From one command: both up to date, then both compiled with their
    // own lines.
    let (result, text) = setup.run(&Args {
        targets: &["seq", "mt_pth"],
        ..Args::default()
    });
    result.unwrap();
    assert_eq!(setup.compiled(), Vec::<String>::new());
    assert_eq!(
        status_lines(&text),
        ["Finished target seq", "Finished target mt_pth"]
    );
    write(&setup.utils.join("src/Utils.sac"), "module Utils;\n");
    let (result, text) = setup.run(&Args {
        targets: &["seq", "mt_pth"],
        ..Args::default()
    });
    result.unwrap();
    assert_eq!(setup.compiled().len(), 8);
    let lines = status_lines(&text);
    assert!(
        lines.contains(&"Compiling Utils (utils, ../utils) [seq]".to_string()),
        "{text}"
    );
    assert!(
        lines.contains(&"Compiling bench (matrix) [mt_pth]".to_string()),
        "{text}"
    );
}

#[test]
fn the_builds_of_one_command_share_jobs_and_stop_together_on_a_failure() {
    let setup = Setup::new();
    setup.dir.file("sac2c-delay", "0.2\n");
    let (result, _) = setup.run(&Args {
        targets: &["seq", "mt_pth"],
        jobs: Some(1),
        ..Args::default()
    });
    result.unwrap();
    // With one job, no two calls ran at once, also of different builds.
    let log = file_access::read_to_string(&setup.dir.join("sac2c-compiles.log")).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 24, "{log}");
    for pair in lines.chunks(2) {
        assert_eq!(
            pair[0].strip_prefix("start "),
            pair[1].strip_prefix("end "),
            "{log}"
        );
    }

    // With two jobs, two calls run at once.
    file_access::remove_file(&setup.dir.join("sac2c-compiles.log")).unwrap();
    write(&setup.utils.join("src/Utils.sac"), "module Utils;\n");
    setup.calls();
    let (result, _) = setup.run(&Args {
        targets: &["seq", "mt_pth"],
        jobs: Some(2),
        ..Args::default()
    });
    result.unwrap();
    let log = file_access::read_to_string(&setup.dir.join("sac2c-compiles.log")).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert!(
        lines[0].starts_with("start ") && lines[1].starts_with("start "),
        "{log}"
    );

    // A failure in one build stops the other: with one job, nothing starts
    // after the failed call.
    setup.calls();
    write(
        &setup.project_dir.join("src/linalg/Matrix.sac"),
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n#compile-error broken\n",
    );
    let (result, _) = setup.run(&Args {
        targets: &["seq", "mt_pth"],
        jobs: Some(1),
        ..Args::default()
    });
    assert!(result.is_err());
    assert_eq!(setup.compiled(), ["Matrix"]);
}

#[test]
fn an_executable_with_a_profile_is_built_in_its_own_directory() {
    let setup =
        Setup::with_profiles("profile = \"release\"\n\n[profile.release]\nsac2c = [\"-O3\"]\n");
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    let compiles = setup.compiles();
    let release = setup.build_dir("seq", "release");
    let default = setup.build_dir("seq", "default");
    assert!(file_access::exists(&release.join("bin/bench")).unwrap());
    assert!(!file_access::exists(&default.join("bin")).unwrap());
    assert!(file_access::exists(&default.join("modules/matrix/Solve")).unwrap());
    // The executable's build has its own modules, with the profile's
    // options, also in the cache.
    assert!(file_access::exists(&release.join("modules/matrix/Solve")).unwrap());
    assert_eq!(compiles.len(), 11, "{compiles:#?}");
    assert_eq!(
        compiles
            .iter()
            .filter(|line| line.starts_with("-t seq -O3 -o "))
            .count(),
        6,
        "{compiles:#?}"
    );
    let lines = status_lines(&text);
    assert!(
        lines.contains(&"Compiling bench (matrix) [seq, release]".to_string()),
        "{text}"
    );
    assert!(
        lines.contains(&"Compiling Solve (matrix) [seq]".to_string()),
        "{text}"
    );
    assert_eq!(
        lines[lines.len() - 2..],
        [
            "Finished target seq",
            "Finished target seq, profile release"
        ]
    );

    // Switching between profiles compiles nothing: the library's modules
    // with the profile `release` were built for `bench`.
    let (result, _) = setup.run(&Args {
        profile: Some("release"),
        ..Args::default()
    });
    result.unwrap();
    assert_eq!(setup.compiled(), Vec::<String>::new());
    let (result, _) = setup.run(&Args {
        profile: Some("default"),
        ..Args::default()
    });
    result.unwrap();
    assert_eq!(setup.compiled(), ["bench"]);
    for profile in [Some("release"), Some("default"), None] {
        let (result, _) = setup.run(&Args {
            profile,
            ..Args::default()
        });
        result.unwrap();
        assert_eq!(setup.compiled(), Vec::<String>::new(), "{profile:?}");
    }
}

#[test]
fn a_module_that_two_builds_need_with_the_same_options_is_built_once_in_the_cache() {
    // `-v3` only changes the output, so both builds have the same build
    // keys.
    let setup = Setup::with_profiles("profile = \"loud\"\n\n[profile.loud]\nsac2c = [\"-v3\"]\n");
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    let compiled = setup.compiled();
    assert_eq!(
        compiled.iter().filter(|name| *name == "Twiddle").count(),
        1,
        "{compiled:?}"
    );
    assert_eq!(
        compiled.iter().filter(|name| *name == "Utils").count(),
        2,
        "{compiled:?}"
    );
    assert_eq!(text.matches("Compiling Twiddle").count(), 1, "{text}");
}

#[test]
fn a_file_left_in_a_working_directory_is_removed_before_sac2c_runs_there() {
    let setup = Setup::new();
    setup.build(&[]);
    // A change that is not scanned again, so that only the compiles run.
    write(&setup.project_dir.join("README"), "matrix\n");
    let work = setup.build_dir("seq", "default").join("work/1");
    write(&work.join("leftover.o"), "object");
    let _ = file_access::remove_file(&setup.dir.join("sac2c.log"));
    assert_eq!(setup.build(&[]), ["Matrix", "Solve", "bench"]);
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    assert!(
        log.contains(&format!("{}\nSAC_TREE_PATH unset\n", work.display())),
        "{log}"
    );
    assert!(!log.contains("leftover.o"), "{log}");
    assert!(!file_access::exists(&work).unwrap());
}

#[test]
fn options_that_only_change_the_output_are_passed_only_in_target_and_change_nothing() {
    let setup = Setup::new();
    let (result, text) = setup.run(&Args {
        options: &["-v3"],
        ..Args::default()
    });
    result.unwrap();
    let compiles = setup.compiles();
    assert_eq!(compiles.len(), 6);
    for (index, line) in compiles.iter().enumerate() {
        // The first two are `Twiddle` and `Fft` in the cache.
        assert_eq!(line.starts_with("-t seq -v3 -o "), index >= 2, "{line}");
    }
    assert!(text.contains("Compiling bench"), "{text}");
    write(&setup.utils.join("src/Utils.sac"), "module Utils;\n");
    assert_eq!(setup.build(&[]).len(), 4);
    assert_eq!(setup.build(&["-v3"]), Vec::<String>::new());
    assert_eq!(setup.build(&["-v", "1"]), Vec::<String>::new());
}

#[test]
fn locked_fails_instead_of_changing_the_lock_file() {
    let setup = Setup::new();
    let (result, _) = setup.run(&Args {
        locked: true,
        ..Args::default()
    });
    let error = result.unwrap_err();
    assert!(
        matches!(error, crate::Error::Resolution(ResolutionError::NoLockFile)),
        "{error:?}"
    );
    let lock_file = setup.project_dir.join("KnapSaC.lock");
    assert!(!file_access::exists(&lock_file).unwrap());
    assert_eq!(setup.compiled(), Vec::<String>::new());

    setup.build(&[]);
    let before = file_access::read_to_string(&lock_file).unwrap();
    setup.dir.new_commit(
        &setup.fft,
        &[
            ("KnapSaC.toml", &toml("fft", "")),
            ("src/Fft.sac", "module Fft;\n"),
        ],
    );
    setup.dir.tag(&setup.fft, "v0.3.3", false);
    setup.manifest_with("", ">=0.3.3");
    let (result, _) = setup.run(&Args {
        locked: true,
        ..Args::default()
    });
    let error = result.unwrap_err();
    assert!(
        matches!(
            error,
            crate::Error::Resolution(ResolutionError::LockedDoesNotFit { .. })
        ),
        "{error:?}"
    );
    assert_eq!(file_access::read_to_string(&lock_file).unwrap(), before);
    assert_eq!(setup.compiled(), Vec::<String>::new());
}

#[test]
fn a_build_with_every_locked_version_in_the_cache_does_not_contact_the_remote() {
    let setup = Setup::new();
    setup.build(&[]);
    let moved = setup.dir.join("fft-moved");
    file_access::rename(&setup.fft, &moved).unwrap();
    write(&setup.utils.join("src/Utils.sac"), "module Utils;\n");
    assert_eq!(setup.build(&[]), ["Utils", "Matrix", "Solve", "bench"]);
}

#[test]
fn two_builds_of_one_project_run_one_after_the_other() {
    let setup = Setup::new();
    setup.dir.file("sac2c-delay", "0.3\n");
    let buffers = [OutputBuffer::default(), OutputBuffer::default()];
    let results: Vec<Result<(), crate::Error>> = thread::scope(|scope| {
        let builds: Vec<_> = buffers
            .iter()
            .map(|buffer| {
                let setup = &setup;
                scope.spawn(move || {
                    let output =
                        Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
                    setup.run_with(&Args::default(), &output)
                })
            })
            .collect();
        builds
            .into_iter()
            .map(|build| build.join().unwrap())
            .collect()
    });
    for result in results {
        result.unwrap();
    }
    let texts = buffers.map(|buffer| buffer.text());
    let waited: Vec<&String> = texts
        .iter()
        .filter(|text| text.contains("Waiting for another KnapSaC process that uses this project"))
        .collect();
    assert_eq!(waited.len(), 1, "{texts:#?}");
    // The second compiled nothing.
    assert!(!waited[0].contains("Compiling"), "{}", waited[0]);
    assert_eq!(setup.compiled().len(), 6);
}

#[test]
fn a_build_waits_for_knapsac_update_and_the_other_way_round() {
    let setup = Setup::new();
    let buffer = OutputBuffer::default();
    let lock = ProjectLock::take(&setup.project_dir, &no_output()).unwrap();
    thread::scope(|scope| {
        let build = scope.spawn(|| {
            let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
            setup.run_with(&Args::default(), &output)
        });
        wait_until("the build waits", || {
            buffer
                .text()
                .contains("Waiting for another KnapSaC process that uses this project")
        });
        assert!(!buffer.text().contains("Compiling"));
        // `knapsac update` holds the project lock this way.
        drop(lock);
        build.join().unwrap().unwrap();
    });

    // `knapsac update` waits for a build.
    setup.dir.file("sac2c-delay", "0.3\n");
    write(&setup.utils.join("src/Utils.sac"), "module Utils;\n");
    let building = OutputBuffer::default();
    let updating = OutputBuffer::default();
    thread::scope(|scope| {
        let build = scope.spawn(|| {
            let output = Output::to_writer(Verbosity::Normal, false, Box::new(building.clone()));
            setup.run_with(&Args::default(), &output)
        });
        wait_until("the build compiles", || {
            building.text().contains("Compiling")
        });
        let output = Output::to_writer(Verbosity::Normal, false, Box::new(updating.clone()));
        update(
            &setup.project_dir,
            &[],
            false,
            &setup.cache_dir(),
            &no_index(),
            &output,
        )
        .unwrap();
        assert!(
            updating
                .text()
                .contains("Waiting for another KnapSaC process that uses this project"),
            "{}",
            updating.text()
        );
        assert!(building.text().contains("Finished"), "{}", building.text());
        build.join().unwrap().unwrap();
    });
}

#[test]
fn cache_clean_waits_for_a_build_and_a_build_for_it() {
    let setup = Setup::new();
    // A build waits for `knapsac cache clean`.
    let buffer = OutputBuffer::default();
    drop(Cache::open(&setup.cache_dir(), &no_output()).unwrap());
    let removing = Cache::open_for_removal(&setup.cache_dir(), &no_output())
        .unwrap()
        .unwrap();
    thread::scope(|scope| {
        let build = scope.spawn(|| {
            let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
            setup.run_with(&Args::default(), &output)
        });
        wait_until("the build waits", || {
            buffer
                .text()
                .contains("Waiting for another KnapSaC process that removes entries from the cache")
        });
        assert!(!buffer.text().contains("Compiling"));
        drop(removing);
        build.join().unwrap().unwrap();
    });

    // `knapsac cache clean` waits for a build.
    setup.dir.file("sac2c-delay", "0.3\n");
    write(&setup.utils.join("src/Utils.sac"), "module Utils;\n");
    let building = OutputBuffer::default();
    let cleaning = OutputBuffer::default();
    thread::scope(|scope| {
        let build = scope.spawn(|| {
            let output = Output::to_writer(Verbosity::Normal, false, Box::new(building.clone()));
            setup.run_with(&Args::default(), &output)
        });
        wait_until("the build compiles", || {
            building.text().contains("Compiling")
        });
        let output = Output::to_writer(Verbosity::Normal, false, Box::new(cleaning.clone()));
        clean(&setup.cache_dir(), Selection::All, true, &output).unwrap();
        assert!(
            cleaning
                .text()
                .contains("Waiting for another KnapSaC process that uses the cache"),
            "{}",
            cleaning.text()
        );
        assert!(building.text().contains("Finished"), "{}", building.text());
        build.join().unwrap().unwrap();
    });
}

/// A build script that records each run in `script.log` in the test
/// directory: its arguments, its working directory, its variables and the
/// number of entries in its output directory. It makes `made.txt` in the
/// output, and prints a line.
const RECORDING_SCRIPT: &str = r#"log="$KNAPSAC_PACKAGE_DIR/../script.log"
{
  echo "args: $*"
  echo "pwd: $(pwd -P)"
  echo "out: $KNAPSAC_OUT_DIR"
  echo "entries: $(ls -A "$KNAPSAC_OUT_DIR" | wc -l | tr -d ' ')"
  echo "package dir: $KNAPSAC_PACKAGE_DIR"
  echo "package: $KNAPSAC_PACKAGE"
  echo "target: $KNAPSAC_TARGET"
} >> "$log"
echo made > "$KNAPSAC_OUT_DIR/made.txt"
echo "hello from the build script of $KNAPSAC_PACKAGE"
"#;

impl Setup {
    /// Gives `utils` the build script `build.sh` with `script`, the lines of
    /// `package` in its `[package]`, and a second module `More`, which
    /// `Utils` uses.
    fn utils_script(&self, package: &str, script: &str) {
        write(
            &self.utils.join("KnapSaC.toml"),
            &format!(
                "[package]\nname = \"utils\"\nbuild = \"build.sh\"\n{package}\n[library]\ndirs = \"src\"\n"
            ),
        );
        write(&self.utils.join("build.sh"), script);
        write(
            &self.utils.join("src/Utils.sac"),
            "module Utils;\nuse StdIO: all;\nuse More: all;\n",
        );
        write(&self.utils.join("src/More.sac"), "module More;\n");
    }

    /// The runs of the build scripts since the last call, each the lines that
    /// [`RECORDING_SCRIPT`] wrote.
    fn script_runs(&self) -> Vec<Vec<String>> {
        let log = self.dir.join("script.log");
        let text = file_access::read_to_string(&log).unwrap_or_default();
        let _ = file_access::remove_file(&log);
        let lines: Vec<String> = text.lines().map(String::from).collect();
        lines.chunks(7).map(<[String]>::to_vec).collect()
    }

    /// The fingerprint of the build script of `utils`.
    fn utils_script_fingerprint(&self) -> PathBuf {
        self.build_dir("seq", "default")
            .join("fingerprints/script/utils.toml")
    }
}

#[test]
fn a_build_script_gets_the_command_that_compiles_c_its_variables_and_an_empty_directory() {
    let setup = Setup::new();
    // Without a `#!` line and without the executable bit.
    setup.utils_script("", RECORDING_SCRIPT);
    let (result, text) = setup.run(&Args {
        options: &["-O3", "-v3"],
        ..Args::default()
    });
    result.unwrap();
    let build_dir = setup.build_dir("seq", "default");
    let out = build_dir.join("script/utils");
    let work = file_access::canonicalize(&build_dir.join("work"))
        .unwrap()
        .join("1");
    let runs = setup.script_runs();
    // Once for both modules of `utils`.
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(
        runs[0],
        [
            // Without `-v3`, which only changes the output.
            format!("args: {} -t seq -O3", setup.sac2c.path().display()),
            format!("pwd: {}", work.display()),
            format!("out: {}", out.display()),
            "entries: 0".to_string(),
            format!("package dir: {}", setup.utils.display()),
            "package: utils".to_string(),
            "target: seq".to_string(),
        ]
    );
    // Before the modules of `utils`, with its output.
    let building = text
        .find("Building utils, ../utils (build.sh)\nhello from the build script of utils\n")
        .unwrap_or_else(|| panic!("{text}"));
    let compiling = text
        .find("Compiling More")
        .unwrap_or_else(|| panic!("{text}"));
    assert!(building < compiling, "{text}");
    assert_eq!(
        file_access::read_to_string(&out.join("made.txt")).unwrap(),
        "made\n"
    );
    assert!(!file_access::exists(&build_dir.join("work/1")).unwrap());
    let fingerprint = file_access::read_to_string(&setup.utils_script_fingerprint()).unwrap();
    assert!(fingerprint.starts_with("fingerprint = \""), "{fingerprint}");
}

#[test]
fn a_build_script_runs_in_its_build_in_directory_with_the_program_of_its_hash_bang_line() {
    let setup = Setup::new();
    let interpreter = setup.dir.program(
        "interpreter",
        "#!/bin/sh\necho \"interpreter: $1\" >> \"$(dirname \"$0\")/interpreter.log\"\nshift\nexec sh \"$@\"\n",
    );
    file_access::create_dir(&setup.utils.join("scripts")).unwrap();
    setup.utils_script(
        "build-in = \"scripts\"\n",
        &format!(
            "#!{} first argument\n{RECORDING_SCRIPT}",
            interpreter.display()
        ),
    );
    setup.build(&[]);
    let runs = setup.script_runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    let scripts = file_access::canonicalize(&setup.utils.join("scripts")).unwrap();
    assert_eq!(runs[0][1], format!("pwd: {}", scripts.display()));
    assert_eq!(
        file_access::read_to_string(&setup.dir.join("interpreter.log")).unwrap(),
        "interpreter: first argument\n"
    );
}

#[test]
fn a_build_script_runs_again_only_when_another_file_of_its_package_changes_or_its_output_is_gone() {
    let setup = Setup::new();
    setup.utils_script("", RECORDING_SCRIPT);
    setup.build(&[]);
    assert_eq!(setup.script_runs().len(), 1);
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    assert_eq!(setup.script_runs().len(), 0);
    assert!(!text.contains("Building"), "{text}");
    assert_eq!(setup.compiled(), Vec::<String>::new());

    // A SaC file of the package does not count.
    write(
        &setup.utils.join("src/More.sac"),
        "module More;\n// changed\n",
    );
    assert_eq!(
        setup.build(&[]),
        ["More", "Utils", "Matrix", "Solve", "bench"]
    );
    assert_eq!(setup.script_runs().len(), 0);

    // Another file does, and the output directory is emptied first.
    write(&setup.utils.join("src/more.h"), "int more;\n");
    setup.build(&[]);
    let runs = setup.script_runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0][3], "entries: 0");

    // A removed output directory runs the script again, and compiles
    // nothing.
    let out = setup.build_dir("seq", "default").join("script/utils");
    file_access::remove_dir_all(&out).unwrap();
    assert_eq!(setup.build(&[]), Vec::<String>::new());
    assert_eq!(setup.script_runs().len(), 1);
    assert!(file_access::exists(&out.join("made.txt")).unwrap());
}

#[test]
fn a_build_script_that_leaves_read_only_directories_runs_again() {
    let setup = Setup::new();
    // In its working directory and in its output.
    setup.utils_script(
        "",
        "set -e\nfor dir in . \"$KNAPSAC_OUT_DIR\"; do\n  mkdir -p \"$dir/locked/sub\"\n  echo x > \"$dir/locked/sub/file\"\n  chmod a-w \"$dir/locked/sub\" \"$dir/locked\"\ndone\n",
    );
    setup.build(&[]);
    let build_dir = setup.build_dir("seq", "default");
    assert!(!file_access::exists(&build_dir.join("work/1/locked")).unwrap());
    write(&setup.utils.join("src/more.h"), "int more;\n");
    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    assert!(text.contains("Building utils"), "{text}");
    let locked = build_dir.join("script/utils/locked");
    assert!(file_access::exists(&locked.join("sub/file")).unwrap());
    // The test directory can be removed.
    file_access::add_owner_write_permission_to_dirs(&locked).unwrap();
}

#[test]
fn the_build_script_of_a_package_that_nothing_needs_does_not_run() {
    let setup = Setup::new();
    let extra = setup.dir.dir("extra");
    write(
        &extra.join("KnapSaC.toml"),
        "[package]\nname = \"extra\"\nbuild = \"build.sh\"\n\n[library]\ndirs = \"src\"\n",
    );
    write(&extra.join("build.sh"), RECORDING_SCRIPT);
    write(&extra.join("src/Extra.sac"), "module Extra;\n");
    setup.manifest("extra = { relative-path = \"../extra\" }\n");
    setup.build(&[]);
    assert_eq!(setup.script_runs().len(), 0);
}

#[test]
fn a_build_script_that_changes_its_package_fails() {
    let setup = Setup::new();
    setup.utils_script(
        "",
        "echo 'int x;' > \"$KNAPSAC_PACKAGE_DIR/src/generated.c\"\n",
    );
    let (result, _) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ BuildError::ScriptChangedPackage { .. }) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(
        build_error.to_string(),
        "the build script of utils changed files of the package"
    );
    assert_eq!(
        build_error.details(),
        ["build.sh must write only in KNAPSAC_OUT_DIR."]
    );
    assert!(!file_access::exists(&setup.utils_script_fingerprint()).unwrap());
    assert!(!setup.compiled().contains(&"Utils".to_string()));
}

#[test]
fn a_failed_build_script_gives_its_command_line_directory_variables_and_output() {
    let setup = Setup::new();
    setup.utils_script("", "echo 'cannot find fftw'\necho 'stopping' >&2\nexit 3\n");
    let (result, text) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ BuildError::ScriptFailed { .. }) = &error else {
        panic!("{error:?}");
    };
    let build_dir = setup.build_dir("seq", "default");
    let script = setup.utils.join("build.sh");
    assert_eq!(
        build_error.to_string(),
        format!(
            "the build script of utils failed: `sh {} {} -t seq` failed with exit code 3",
            script.display(),
            setup.sac2c.path().display()
        )
    );
    assert_eq!(
        build_error.details(),
        [
            format!("Working directory: {}", build_dir.join("work/1").display()),
            format!(
                "KNAPSAC_OUT_DIR={}",
                build_dir.join("script/utils").display()
            ),
            format!("KNAPSAC_PACKAGE_DIR={}", setup.utils.display()),
            "KNAPSAC_PACKAGE=utils".to_string(),
            "KNAPSAC_TARGET=seq".to_string(),
            "cannot find fftw".to_string(),
            "stopping".to_string(),
        ]
    );
    // Its output is not printed as well, and no module of `utils` is
    // compiled.
    assert!(!text.contains("cannot find fftw"), "{text}");
    assert!(!setup.compiled().contains(&"Utils".to_string()));
    assert!(!file_access::exists(&setup.utils_script_fingerprint()).unwrap());
    assert!(!file_access::exists(&build_dir.join("work/1")).unwrap());

    // Stopped by a signal.
    write(&setup.utils.join("build.sh"), "kill -s KILL $$\n");
    let (result, _) = setup.run(&Args::default());
    let message = result.unwrap_err().to_string();
    assert!(
        message.ends_with(" -t seq` was killed by signal 9 (SIGKILL)"),
        "{message}"
    );
    assert!(!file_access::exists(&setup.utils_script_fingerprint()).unwrap());
}

#[test]
fn an_absolute_link_in_the_output_fails_the_build_script() {
    let setup = Setup::new();
    let target = setup.dir.file("libfftw3.so", "library");
    setup.utils_script(
        "",
        &format!(
            "ln -s '{}' \"$KNAPSAC_OUT_DIR/libfftw.so\"\n",
            target.display()
        ),
    );
    let (result, _) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ BuildError::ScriptOutput { .. }) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(
        build_error.to_string(),
        "the build script of utils made a symbolic link that leaves its output"
    );
    assert_eq!(
        build_error.details(),
        [
            format!("libfftw.so -> {}", target.display()),
            "build.sh must make only regular files, directories and links inside KNAPSAC_OUT_DIR."
                .to_string(),
        ]
    );
    assert!(!file_access::exists(&setup.utils_script_fingerprint()).unwrap());
}

#[test]
fn with_verbose_a_build_script_prints_its_variables_and_command_line() {
    let setup = Setup::new();
    setup.utils_script("", "true\n");
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Verbose, false, Box::new(buffer.clone()));
    setup.run_with(&Args::default(), &output).unwrap();
    let text = buffer.text();
    let build_dir = setup.build_dir("seq", "default");
    let line = format!(
        "Building utils, ../utils (build.sh)\nRunning KNAPSAC_OUT_DIR={} KNAPSAC_PACKAGE_DIR={} KNAPSAC_PACKAGE=utils KNAPSAC_TARGET=seq sh {} {} -t seq\n",
        build_dir.join("script/utils").display(),
        setup.utils.display(),
        setup.utils.join("build.sh").display(),
        setup.sac2c.path().display()
    );
    assert!(text.contains(&line), "{text}");
}

/// [`RECORDING_SCRIPT`] for a package in the cache, whose directory is the
/// source entry `<test>/cache/src/<repo-key>/<commit>`: it writes
/// `script.log` in the test directory too.
fn cache_recording_script() -> String {
    RECORDING_SCRIPT.replacen(
        "$KNAPSAC_PACKAGE_DIR/..",
        "$KNAPSAC_PACKAGE_DIR/../../../..",
        1,
    )
}

/// The `KnapSaC.toml` of `fft` with the build script `build.sh` and the
/// lines of `rest` after `[library]`.
fn fft_toml_with_script(rest: &str) -> String {
    format!(
        "[package]\nname = \"fft\"\nbuild = \"build.sh\"\n\n[library]\ndirs = \"src\"\n\n{rest}"
    )
}

impl Setup {
    /// The design's example, in which `fft` has the build script `build.sh`
    /// with `script`.
    fn with_fft_script(script: &str) -> Self {
        Self::with(
            "",
            &[
                ("KnapSaC.toml", &fft_toml_with_script("")),
                ("build.sh", script),
            ],
        )
    }

    /// The only script entry in the cache.
    fn script_entry(&self) -> PathBuf {
        only_dir(&only_dir(&only_dir(&self.cache_dir().join("script"))))
    }

    /// The only source entry in the cache.
    fn source_entry(&self) -> PathBuf {
        only_dir(&only_dir(&self.cache_dir().join("src")))
    }

    /// Makes the project `other` in `other/`, whose module `Other` uses
    /// `Fft`, and returns its directory.
    fn other_project(&self) -> PathBuf {
        let other = self.dir.dir("other");
        write(
            &other.join("KnapSaC.toml"),
            &format!(
                "[package]\nname = \"other\"\n\n[library]\ndirs = \"src\"\n\n[dependencies]\nfft = {{ git = \"{}\", version = \"0.3\" }}\n",
                self.fft.display()
            ),
        );
        write(
            &other.join("src/Other.sac"),
            "module Other;\nuse Fft: all;\n",
        );
        other
    }
}

/// Sets the time of change of `path` to long ago, and returns that time.
fn make_old(path: &Path) -> std::time::SystemTime {
    let long_ago = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    long_ago
}

fn modified(path: &Path) -> std::time::SystemTime {
    file_access::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn the_build_script_of_a_package_in_the_cache_runs_once_into_its_script_entry() {
    let setup = Setup::with_fft_script(&cache_recording_script());
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    let entry = setup.script_entry();
    let relative = entry.strip_prefix(setup.cache_dir()).unwrap();
    let tmp = file_access::canonicalize(&setup.cache_dir().join("tmp"))
        .unwrap()
        .join(relative);
    let mut cwd = tmp.clone().into_os_string();
    cwd.push(".cwd");
    let runs = setup.script_runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(
        runs[0],
        [
            format!("args: {} -t seq", setup.sac2c.path().display()),
            format!("pwd: {}", PathBuf::from(cwd).display()),
            format!(
                "out: {}",
                setup.cache_dir().join("tmp").join(relative).display()
            ),
            "entries: 0".to_string(),
            format!("package dir: {}", setup.source_entry().display()),
            "package: fft".to_string(),
            "target: seq".to_string(),
        ]
    );
    // Before the modules of `fft`, and without its output.
    let building = text
        .find("Building fft 0.3.2 (build.sh)\n")
        .unwrap_or_else(|| panic!("{text}"));
    let compiling = text
        .find("Compiling Twiddle")
        .unwrap_or_else(|| panic!("{text}"));
    assert!(building < compiling, "{text}");
    assert!(!text.contains("hello from the build script"), "{text}");
    assert_eq!(
        file_access::read_to_string(&entry.join("made.txt")).unwrap(),
        "made\n"
    );
    assert!(!file_access::exists(&setup.cache_dir().join("tmp").join(relative)).unwrap());
    assert!(!file_access::exists(&setup.build_dir("seq", "default").join("script")).unwrap());
    let compiled = PathBuf::from(format!("{}.compiled", entry.display()));
    assert!(file_access::exists(&compiled).unwrap());
    setup.compiled();

    // A second build runs nothing, and still records the use of the entry.
    let long_ago = make_old(&compiled);
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    assert!(!text.contains("Building"), "{text}");
    assert_eq!(setup.script_runs().len(), 0);
    assert_eq!(setup.compiled(), Vec::<String>::new());
    assert!(modified(&compiled) > long_ago);

    // Neither does a build of another project that needs `fft`.
    let other = setup.other_project();
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
    setup.run_in(&other, &Args::default(), &output).unwrap();
    assert!(!buffer.text().contains("Building"), "{}", buffer.text());
    assert_eq!(setup.script_runs().len(), 0);
    assert_eq!(setup.compiled(), ["Other"]);
}

#[test]
fn a_removed_script_entry_is_made_again_and_the_build_entries_are_kept() {
    let setup = Setup::with_fft_script(&cache_recording_script());
    setup.build(&[]);
    assert_eq!(setup.script_runs().len(), 1);
    let entry = setup.script_entry();
    file_access::remove_dir_all(&entry).unwrap();

    // `Matrix`, which uses `Fft`, is built again after the script has run.
    write(
        &setup.project_dir.join("src/linalg/Matrix.sac"),
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n// changed\n",
    );
    let (result, text) = setup.run(&Args::default());
    result.unwrap();
    assert_eq!(setup.script_runs().len(), 1);
    assert_eq!(setup.compiled(), ["Matrix", "Solve", "bench"]);
    let building = text
        .find("Building fft 0.3.2 (build.sh)")
        .unwrap_or_else(|| panic!("{text}"));
    let compiling = text
        .find("Compiling Matrix")
        .unwrap_or_else(|| panic!("{text}"));
    assert!(building < compiling, "{text}");
    assert!(file_access::exists(&entry.join("made.txt")).unwrap());

    // Also when nothing else is built.
    file_access::remove_dir_all(&entry).unwrap();
    assert_eq!(setup.build(&[]), Vec::<String>::new());
    assert_eq!(setup.script_runs().len(), 1);
}

#[test]
fn a_build_script_in_the_cache_that_writes_into_its_package_fails_on_the_read_only_source_entry() {
    let setup = Setup::with_fft_script("echo 'int x;' > \"$KNAPSAC_PACKAGE_DIR/generated.c\"\n");
    let (result, _) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ BuildError::ScriptFailed { .. }) = &error else {
        panic!("{error:?}");
    };
    let details = build_error.details();
    // The error of the system is in the script's output.
    assert!(
        details
            .iter()
            .any(|line| line.contains("generated.c") && line.contains("ermission denied")),
        "{details:?}"
    );
    assert!(!file_access::exists(&setup.source_entry().join("generated.c")).unwrap());
    // No entry, nothing in `tmp/`, and no module of `fft` compiled.
    assert!(!file_access::exists(&setup.cache_dir().join("script")).unwrap());
    let in_tmp = only_dir(&only_dir(&setup.cache_dir().join("tmp/script")));
    assert_eq!(
        file_access::read_dir(&in_tmp).unwrap(),
        Vec::<PathBuf>::new()
    );
    assert!(!setup.compiled().contains(&"Twiddle".to_string()));
}

#[test]
fn a_package_in_the_cache_whose_modules_are_built_in_target_uses_its_script_entry() {
    let setup = Setup::new();
    let twiddle_remote = setup.dir.bare_remote(
        "twiddle-remote",
        &[
            ("KnapSaC.toml", &toml("twiddle", "")),
            ("src/Twiddle.sac", "module Twiddle;\n"),
        ],
    );
    run_git(git_command().arg("--git-dir").arg(&twiddle_remote).args([
        "config",
        "uploadpack.allowFilter",
        "true",
    ]))
    .unwrap();
    setup.dir.tag(&twiddle_remote, "v0.1.0", false);
    let fft_toml = fft_toml_with_script(&format!(
        "[dependencies]\ntwiddle = {{ git = \"{}\", version = \"0.1\" }}\n",
        twiddle_remote.display()
    ));
    let script = cache_recording_script();
    setup.dir.new_commit(
        &setup.fft,
        &[
            ("KnapSaC.toml", &fft_toml),
            ("build.sh", &script),
            ("src/Fft.sac", "module Fft;\nuse Twiddle: all;\n"),
        ],
    );
    setup.dir.tag(&setup.fft, "v0.3.3", false);
    // The project replaces `twiddle` with a local copy, so `Fft` is built
    // in `target/`.
    let twiddle = setup.dir.dir("twiddle");
    write(&twiddle.join("KnapSaC.toml"), &toml("twiddle", ""));
    write(&twiddle.join("src/Twiddle.sac"), "module Twiddle;\n");
    setup.manifest("twiddle = { relative-path = \"../twiddle\" }\n");

    let (result, text) = setup.run(&Args::default());
    if let Err(error) = result {
        panic!("{error}: {error:?}\n{text}");
    }
    assert!(text.contains("Building fft 0.3.3 (build.sh)\n"), "{text}");
    let runs = setup.script_runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert!(
        runs[0][2].starts_with(&format!(
            "out: {}",
            setup.cache_dir().join("tmp/script").display()
        )),
        "{runs:?}"
    );
    assert!(file_access::exists(&setup.script_entry().join("made.txt")).unwrap());
    let build_dir = setup.build_dir("seq", "default");
    assert!(file_access::exists(&build_dir.join("modules/fft/Fft")).unwrap());
    assert!(!file_access::exists(&build_dir.join("script")).unwrap());
}

#[test]
fn two_processes_that_need_one_script_entry_run_its_script_once() {
    // The script waits until the test creates `go` in the test directory,
    // for at most 20 seconds.
    let dir = TestDir::new();
    let go = dir.path().join("go");
    let script = format!(
        "{}go='{}'\ni=0\nwhile [ ! -e \"$go\" ] && [ $i -lt 400 ]; do\n  sleep 0.05\n  i=$((i + 1))\ndone\n",
        cache_recording_script(),
        go.display()
    );
    let setup = Setup::with_in(
        dir,
        "",
        &[
            ("KnapSaC.toml", &fft_toml_with_script("")),
            ("build.sh", &script),
        ],
    );
    let other = setup.other_project();
    let first = OutputBuffer::default();
    let second = OutputBuffer::default();
    thread::scope(|scope| {
        let building = scope.spawn(|| {
            let output = Output::to_writer(Verbosity::Normal, false, Box::new(first.clone()));
            setup.run_with(&Args::default(), &output)
        });
        wait_until("the first build runs the script", || {
            first.text().contains("Building fft")
        });
        let waiting = scope.spawn(|| {
            let output = Output::to_writer(Verbosity::Normal, false, Box::new(second.clone()));
            setup.run_in(&other, &Args::default(), &output)
        });
        wait_until("the second build waits", || {
            second
                .text()
                .contains("Waiting for another KnapSaC process that runs the build script of fft ")
        });
        setup.dir.file("go", "");
        building.join().unwrap().unwrap();
        waiting.join().unwrap().unwrap();
    });
    assert_eq!(setup.script_runs().len(), 1);
    let commit = setup
        .script_entry()
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let text = second.text();
    assert!(
        text.contains(&format!(
            "Waiting for another KnapSaC process that runs the build script of fft {}…\n",
            &commit[..8]
        )),
        "{text}"
    );
    assert!(!text.contains("Building fft"), "{text}");
}

/// The call of `sac2c` among `calls` that compiles the file whose path ends
/// in `file`.
fn call_on<'a>(calls: &'a [String], file: &str) -> &'a str {
    calls
        .iter()
        .find(|line| line.contains(" -o ") && !line.contains(" -cc ") && line.ends_with(file))
        .unwrap_or_else(|| panic!("no call on {file}: {calls:#?}"))
}

/// A build script that makes the object `real.o` and the link
/// `utils.o -> real.o`.
const OBJECT_SCRIPT: &str =
    "echo object > \"$KNAPSAC_OUT_DIR/real.o\"\nln -s real.o \"$KNAPSAC_OUT_DIR/utils.o\"\n";

impl Setup {
    /// Gives `utils` the build script `script` as in
    /// [`utils_script`](Setup::utils_script), with `Utils` linking
    /// `utils_object` and `More` linking `more.o`, from `src/more.c`.
    fn utils_objects(&self, script: &str, utils_object: &str) {
        self.utils_script("", script);
        write(
            &self.utils.join("src/Utils.sac"),
            &format!(
                "module Utils;\nuse StdIO: all;\nuse More: all;\n#pragma linkobj \"{utils_object}\"\n"
            ),
        );
        write(
            &self.utils.join("src/More.sac"),
            "module More;\n#pragma linkobj \"more.o\"\n",
        );
        write(&self.utils.join("src/more.c"), "int more;\n");
    }
}

#[test]
fn an_object_that_a_build_script_made_is_copied_instead_of_compiling_its_c_file() {
    let setup = Setup::new();
    setup.utils_objects(OBJECT_SCRIPT, "utils.o");
    write(&setup.utils.join("src/utils.c"), "int utils;\n");
    // An object only next to the SaC file is left to `sac2c`.
    write(
        &setup.utils.join("src/More.sac"),
        "module More;\n#pragma linkobj \"more.o\"\n#pragma linkobj \"vendor.o\"\n",
    );
    write(&setup.utils.join("src/vendor.o"), "object");
    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    let calls = setup.calls();
    let src = setup.utils.join("src");
    let build_dir = setup.build_dir("seq", "default");
    let work = build_dir.join("work/1");
    let (s, w) = (src.display(), work.display());
    // Only the C file of `More`, whose object the script did not make.
    let c_calls: Vec<&str> = calls
        .iter()
        .map(String::as_str)
        .filter(|line| line.contains(" -cc "))
        .collect();
    assert_eq!(
        c_calls,
        [format!(
            "-t seq -Xp -I{s} -cc ccmod -o {w}/more.o {s}/more.c"
        )]
    );
    // `Utils` found the copy in its working directory. The output holds no
    // header, so it is not an include directory.
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    assert!(
        log.contains(&format!("{w}\nutils.o\nSAC_TREE_PATH unset\n")),
        "{log}"
    );
    assert!(
        log.contains(&format!("{w}\nmore.i\nmore.o\nSAC_TREE_PATH unset\n")),
        "{log}"
    );
    assert!(
        call_on(&calls, "/src/Utils.sac").starts_with(&format!("-t seq -Xp -I{s} -o ")),
        "{calls:#?}"
    );
    assert!(
        call_on(&calls, "/src/bench.sac").starts_with(&format!("-t seq -Xp -I{s} -o ")),
        "{calls:#?}"
    );

    // A header in the output, also through a link, makes the output an
    // include directory, before the directories of the C files, of the
    // package's modules and of everything that uses them.
    write(
        &setup.utils.join("build.sh"),
        &format!(
            "{OBJECT_SCRIPT}mkdir \"$KNAPSAC_OUT_DIR/inc\"\necho 'int u;' > \"$KNAPSAC_OUT_DIR/inc/u.h\"\nln -s inc/u.h \"$KNAPSAC_OUT_DIR/utils.h\"\n"
        ),
    );
    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    let calls = setup.calls();
    let out = build_dir.join("script/utils");
    let both = format!("-Xp -I{} -Xp -I{s}", out.display());
    assert!(
        calls.contains(&format!("-t seq {both} -cc ccmod -o {w}/more.o {s}/more.c")),
        "{calls:#?}"
    );
    for file in ["/src/More.sac", "/src/Utils.sac", "/src/bench.sac"] {
        assert!(
            call_on(&calls, file).starts_with(&format!("-t seq {both} -o ")),
            "{file}: {calls:#?}"
        );
    }
}

#[test]
fn an_object_that_a_build_script_did_not_make_fails_only_its_module() {
    let setup = Setup::new();
    setup.utils_objects("true\n", "utils.o");
    let (result, text) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ BuildError::NoObject { .. }) = &error else {
        panic!("{error:?}\n{text}");
    };
    assert_eq!(
        build_error.to_string(),
        "module Utils in package utils links utils.o, which is not there"
    );
    assert_eq!(
        build_error.details(),
        [
            "Neither src/utils.c nor src/utils.o exists, and build.sh did not make utils.o.",
            "Add src/utils.c, or correct the #pragma linkobj in src/Utils.sac.",
        ]
    );
    // It is found just before the call of `Utils`, so `More`, which it uses,
    // is built.
    assert!(text.contains("Compiling Utils"), "{text}");
    let compiled = setup.compiled();
    assert!(compiled.contains(&"More".to_string()), "{compiled:?}");
    assert!(!compiled.contains(&"Utils".to_string()), "{compiled:?}");
    let fingerprints = setup
        .build_dir("seq", "default")
        .join("fingerprints/modules/utils");
    let more = file_access::read_to_string(&fingerprints.join("More.toml")).unwrap();
    assert!(more.starts_with("fingerprint = \""), "{more}");
    let utils = file_access::read_to_string(&fingerprints.join("Utils.toml")).unwrap_or_default();
    assert!(!utils.starts_with("fingerprint = \""), "{utils}");
}

#[test]
fn an_object_with_dot_dot_that_a_build_script_made_is_an_error() {
    let setup = Setup::new();
    setup.utils_objects(
        "mkdir \"$KNAPSAC_OUT_DIR/c\"\necho object > \"$KNAPSAC_OUT_DIR/utils.o\"\n",
        "c/../utils.o",
    );
    let (result, _) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ BuildError::CopiedObjectOutside { .. }) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(
        build_error.to_string(),
        "module Utils in package utils links c/../utils.o, which its build script made, but whose path contains `..`"
    );
    assert_eq!(
        build_error.details(),
        [
            "build.sh made c/../utils.o, whose copy in the working directory could be outside it.",
            "Correct the #pragma linkobj in src/Utils.sac, so that its path has no `..`.",
        ]
    );
}

#[test]
fn a_header_in_the_output_with_the_name_of_one_next_to_a_c_file_is_an_error() {
    let setup = Setup::new();
    setup.utils_objects(
        "echo object > \"$KNAPSAC_OUT_DIR/utils.o\"\necho 'int m;' > \"$KNAPSAC_OUT_DIR/more.h\"\n",
        "utils.o",
    );
    write(&setup.utils.join("src/more.h"), "int more;\n");
    let (result, text) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ BuildError::TwoHeaders { .. }) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(
        build_error.to_string(),
        "module More in package utils gets two headers more.h"
    );
    // It is found just before the call, once the script has run.
    assert!(text.contains("Compiling More (utils"), "{text}");
    let out = setup.build_dir("seq", "default").join("script/utils");
    assert_eq!(
        build_error.details(),
        [
            out.join("more.h").display().to_string(),
            setup.utils.join("src/more.h").display().to_string(),
            "Rename one of them.".to_string(),
        ]
    );
    assert!(!setup.compiled().contains(&"More".to_string()));
}

#[test]
fn a_missing_object_of_a_package_without_a_script_fails_before_the_build_also_when_it_uses_one_with_a_script()
 {
    let setup = Setup::new();
    setup.utils_objects(OBJECT_SCRIPT, "utils.o");
    write(
        &setup.project_dir.join("src/linalg/Matrix.sac"),
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n#pragma linkobj \"matrix.o\"\n",
    );
    let (result, text) = setup.run(&Args::default());
    let error = result.unwrap_err();
    assert!(
        matches!(&error, crate::Error::Build(BuildError::NoObject { object, .. }) if object == "matrix.o"),
        "{error:?}\n{text}"
    );
    // Neither the script of `utils` nor anything else ran.
    assert_eq!(setup.compiled(), Vec::<String>::new());
    let out = setup.build_dir("seq", "default").join("script/utils");
    assert!(!file_access::exists(&out).unwrap(), "{text}");
}

#[test]
fn the_headers_of_a_script_s_output_are_checked_again_just_before_the_call_and_warn_once() {
    let setup = Setup::new();
    // Before the build, `Matrix` gets two headers `twiddle.h`; once the
    // script has run, also two headers `out.h`.
    setup.utils_objects(
        &format!("{OBJECT_SCRIPT}echo 'int o;' > \"$KNAPSAC_OUT_DIR/out.h\"\n"),
        "utils.o",
    );
    write(&setup.utils.join("src/twiddle.h"), "int twiddle;\n");
    let linalg = setup.project_dir.join("src/linalg");
    write(
        &linalg.join("Matrix.sac"),
        "module Matrix;\nuse Fft: all;\nimport Utils: {f};\n#pragma linkobj \"matrix.o\"\n",
    );
    write(&linalg.join("matrix.c"), "int matrix;\n");
    write(&linalg.join("twiddle.h"), "int twiddle;\n");
    write(&linalg.join("out.h"), "int out;\n");

    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    let out = setup.build_dir("seq", "default").join("script/utils");
    let warnings = format!(
        "Compiling Matrix (matrix)\nwarning: module Matrix in package matrix gets two headers twiddle.h, and uses the first\n  {} (matrix)\n  {} (utils)\nwarning: module Matrix in package matrix gets two headers out.h, and uses the first\n  {} (matrix)\n  {} (utils)\n",
        linalg.join("twiddle.h").display(),
        setup.utils.join("src/twiddle.h").display(),
        linalg.join("out.h").display(),
        out.join("out.h").display(),
    );
    assert!(text.contains(&warnings), "{text}");
    // Once for each of `Matrix`, `Solve` and `bench`.
    assert_eq!(text.matches("two headers twiddle.h").count(), 3, "{text}");
    assert_eq!(text.matches("two headers out.h").count(), 3, "{text}");
}

#[test]
fn a_module_in_the_cache_copies_the_object_from_its_script_entry() {
    let fft_toml = fft_toml_with_script("");
    let setup = Setup::with(
        "",
        &[
            ("KnapSaC.toml", &fft_toml),
            ("build.sh", "echo object > \"$KNAPSAC_OUT_DIR/twiddle.o\"\n"),
            TWIDDLE_WITH_C[0],
            TWIDDLE_WITH_C[1],
            TWIDDLE_WITH_C[2],
        ],
    );
    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    let calls = setup.calls();
    assert!(
        !calls.iter().any(|line| line.contains(" -cc ")),
        "{calls:#?}"
    );
    let log = file_access::read_to_string(&setup.dir.join("sac2c.log")).unwrap();
    assert!(
        log.contains(".cwd\ntwiddle.o\nSAC_TREE_PATH unset\n"),
        "{log}"
    );
    // The script entry keeps its object.
    assert!(file_access::exists(&setup.script_entry().join("twiddle.o")).unwrap());
}

/// The directories that `call` passes with `-E`.
fn library_dirs(call: &str) -> Vec<&str> {
    let words: Vec<&str> = call.split(' ').collect();
    words
        .windows(2)
        .filter(|pair| pair[0] == "-E")
        .map(|pair| pair[1])
        .collect()
}

impl Setup {
    /// The design's example, in which `fft` has a build script that makes
    /// `fft_script`, and `utils` one that makes `utils.o` for `Utils` and
    /// runs `utils_script`, with `More` linking `more.o` from its C file.
    fn with_libraries(fft_script: &str, utils_script: &str) -> Self {
        let setup = Self::with_fft_script(fft_script);
        setup.utils_objects(
            &format!("echo object > \"$KNAPSAC_OUT_DIR/utils.o\"\n{utils_script}"),
            "utils.o",
        );
        setup
    }
}

#[test]
fn the_output_of_a_build_script_with_a_library_is_passed_with_e_to_everything_that_uses_it() {
    // A link to a regular file counts as a library.
    let setup = Setup::with_libraries(
        "echo archive > \"$KNAPSAC_OUT_DIR/libfftw.a\"\n",
        "echo shared > \"$KNAPSAC_OUT_DIR/libutils.so.1\"\nln -s libutils.so.1 \"$KNAPSAC_OUT_DIR/libutils.so\"\n",
    );
    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    let calls = setup.calls();
    let fft = setup.script_entry();
    let utils = setup.build_dir("seq", "default").join("script/utils");
    let (fft, utils) = (fft.to_str().unwrap(), utils.to_str().unwrap());
    // In the order of the modules' names, each once, after the `-Xp -I`.
    for (file, expected) in [
        ("/src/Twiddle.sac", vec![fft]),
        ("/src/Fft.sac", vec![fft]),
        ("/src/More.sac", vec![utils]),
        ("/src/Utils.sac", vec![utils]),
        ("/src/linalg/Matrix.sac", vec![fft, utils]),
        ("/src/linalg/solve/Solve.sac", vec![fft, utils]),
        ("/src/bench.sac", vec![fft, utils]),
    ] {
        let call = call_on(&calls, file);
        assert_eq!(library_dirs(call), expected, "{file}: {call}");
        let e = call.find(" -E ").unwrap();
        assert!(call[e..].find(" -Xp ").is_none(), "{call}");
        assert!(e < call.find(" -o ").unwrap(), "{call}");
    }
    // The call that compiles the C file of `More` gets none.
    let c_calls: Vec<&String> = calls.iter().filter(|line| line.contains(" -cc ")).collect();
    assert_eq!(c_calls.len(), 1, "{calls:#?}");
    assert!(library_dirs(c_calls[0]).is_empty(), "{}", c_calls[0]);

    // An output without a library is not passed.
    write(
        &setup.utils.join("build.sh"),
        "echo object > \"$KNAPSAC_OUT_DIR/utils.o\"\necho other > \"$KNAPSAC_OUT_DIR/libutils.so.1\"\n",
    );
    let (result, text) = setup.run(&Args::default());
    result.unwrap_or_else(|error| panic!("{error}\n{text}"));
    let calls = setup.calls();
    for (file, expected) in [
        ("/src/More.sac", vec![]),
        ("/src/Utils.sac", vec![]),
        ("/src/linalg/Matrix.sac", vec![fft]),
        ("/src/bench.sac", vec![fft]),
    ] {
        let call = call_on(&calls, file);
        assert_eq!(library_dirs(call), expected, "{file}: {call}");
    }
}

#[test]
fn two_libraries_with_the_same_name_of_two_packages_fail_only_the_call_that_gets_both() {
    let setup = Setup::with_libraries(
        "echo archive > \"$KNAPSAC_OUT_DIR/libx.a\"\n",
        "echo shared > \"$KNAPSAC_OUT_DIR/libx.so\"\n",
    );
    let (result, text) = setup.run(&Args::default());
    let error = result.unwrap_err();
    let crate::Error::Build(build_error @ BuildError::TwoLibraries { .. }) = &error else {
        panic!("{error:?}\n{text}");
    };
    assert_eq!(
        build_error.to_string(),
        "module Matrix in package matrix gets two libraries x"
    );
    let utils = setup.build_dir("seq", "default").join("script/utils");
    assert_eq!(
        build_error.details(),
        [
            format!("{} (fft)", setup.script_entry().join("libx.a").display()),
            format!("{} (utils)", utils.join("libx.so").display()),
            "Rename one of them.".to_string(),
        ]
    );
    let compiled = setup.compiled();
    for module in ["Twiddle", "Fft", "More", "Utils"] {
        assert!(compiled.contains(&module.to_string()), "{compiled:?}");
    }
    assert!(!compiled.contains(&"Matrix".to_string()), "{compiled:?}");
}
