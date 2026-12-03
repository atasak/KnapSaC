use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};

use crate::commands::init::{InitError, InitOptions, init, module_name};
use crate::file_access::{self, FileAccessError};
use crate::manifest::configuration::Configuration;
use crate::manifest::identifiers::{IdentifierError, ModuleName, PackageName};
use crate::output::{Output, Verbosity};
use crate::project::library::find_modules;
use crate::testing::{OutputBuffer, TestDir, no_output};

const EXECUTABLE_TOML: &str = "[package]\nname = \"matrix\"\n\n[[executable]]\nname = \"matrix\"\nmain = \"src/main.sac\"\n\n[dependencies]\n";
const MAIN: &str = "int main()\n{\n    return 42;\n}\n";
const LIBRARY_TOML: &str =
    "[package]\nname = \"my-matrix\"\n\n[library]\ndirs = \"src\"\n\n[dependencies]\n";
const MODULE: &str = "module MyMatrix;\n\nexport all;\n\nint answer()\n{\n    return 42;\n}\n";

fn options(dir: PathBuf) -> InitOptions {
    InitOptions {
        dir,
        name: None,
        lib: false,
        git: true,
        existing_project: false,
    }
}

fn output() -> (Output, OutputBuffer) {
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Verbose, false, Box::new(buffer.clone()));
    (output, buffer)
}

/// Runs `init` without a terminal.
fn run(options: &InitOptions) -> Result<PackageName, InitError> {
    init(options, None, &output().0)
}

fn read(path: &Path) -> String {
    file_access::read_to_string(path).unwrap()
}

fn exists(path: &Path) -> bool {
    file_access::symlink_metadata(path).is_ok()
}

/// The names in a directory, sorted.
fn names(dir: &Path) -> Vec<String> {
    file_access::read_dir(dir)
        .unwrap()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn is_repository_root(dir: &Path) -> bool {
    crate::git::Git::new(&no_output())
        .repository_root(dir)
        .unwrap()
        .as_deref()
        == Some(dir)
}

#[test]
fn an_executable_in_a_new_directory() {
    let test_dir = TestDir::new();
    let dir = test_dir.join("matrix");
    let (output, buffer) = output();
    let name = init(&options(dir.clone()), None, &output).unwrap();
    assert_eq!(name.as_str(), "matrix");
    assert_eq!(names(&dir), [".git", ".gitignore", "KnapSaC.toml", "src"]);
    assert_eq!(read(&dir.join("KnapSaC.toml")), EXECUTABLE_TOML);
    assert_eq!(names(&dir.join("src")), ["main.sac"]);
    assert_eq!(read(&dir.join("src/main.sac")), MAIN);
    assert_eq!(read(&dir.join(".gitignore")), "/target/\n");
    assert!(is_repository_root(&dir));
    let configuration = Configuration::read(&dir.join("KnapSaC.toml")).unwrap();
    let package = configuration.package.unwrap();
    assert_eq!(package.executables[0].main.as_str(), "src/main.sac");
    assert!(find_modules(&dir, &package).unwrap().is_empty());
    let text = buffer.text();
    assert!(text.contains("Running git "), "{text}");
    assert!(text.contains(" init --quiet --end-of-options "), "{text}");
    assert!(
        text.ends_with(&format!(
            "Created package matrix (executable) in {}\n",
            dir.display()
        )),
        "{text}"
    );
}

#[test]
fn a_library_has_one_module_named_in_camel_case() {
    let test_dir = TestDir::new();
    let dir = test_dir.join("my-matrix");
    let options = InitOptions {
        lib: true,
        ..options(dir.clone())
    };
    assert_eq!(run(&options).unwrap().as_str(), "my-matrix");
    assert_eq!(read(&dir.join("KnapSaC.toml")), LIBRARY_TOML);
    assert_eq!(names(&dir.join("src")), ["MyMatrix.sac"]);
    assert_eq!(read(&dir.join("src/MyMatrix.sac")), MODULE);
    let package = Configuration::read(&dir.join("KnapSaC.toml"))
        .unwrap()
        .package
        .unwrap();
    assert!(package.executables.is_empty());
    let modules = find_modules(&dir, &package).unwrap();
    let modules: Vec<&str> = modules.keys().map(ModuleName::as_str).collect();
    assert_eq!(modules, ["MyMatrix"]);
}

#[test]
fn module_names_start_each_part_with_a_capital() {
    for (name, module) in [
        ("matrix", "Matrix"),
        ("my-matrix", "MyMatrix"),
        ("my_matrix", "MyMatrix"),
        ("a-b_c", "ABC"),
        ("fft2-x", "Fft2X"),
        ("a--1b", "A1b"),
        ("myMatrix", "MyMatrix"),
    ] {
        let Ok(package) = PackageName::new(name) else {
            // Capitals are not allowed in a package name.
            assert_eq!(name, "myMatrix");
            continue;
        };
        assert_eq!(module_name(&package).as_str(), module, "{name}");
    }
}

#[test]
fn the_name_option_replaces_the_directory_s_name() {
    let test_dir = TestDir::new();
    let dir = test_dir.join("My Project");
    let options = InitOptions {
        name: Some(PackageName::new("matrix").unwrap()),
        ..options(dir.clone())
    };
    assert_eq!(run(&options).unwrap().as_str(), "matrix");
    assert_eq!(read(&dir.join("KnapSaC.toml")), EXECUTABLE_TOML);
}

#[test]
fn missing_parents_are_created() {
    let test_dir = TestDir::new();
    let dir = test_dir.join("a").join("b").join("matrix");
    run(&options(dir.clone())).unwrap();
    assert_eq!(read(&dir.join("KnapSaC.toml")), EXECUTABLE_TOML);
    assert!(is_repository_root(&dir));
}

#[test]
fn the_name_of_a_path_with_dots_is_the_name_of_the_directory() {
    let test_dir = TestDir::new();
    let dir = test_dir.dir("matrix");
    file_access::create_dir(&dir.join("sub")).unwrap();
    let options = InitOptions {
        git: false,
        ..options(dir.join("sub").join("..").join("."))
    };
    // `sub` makes the directory not empty.
    let options = InitOptions {
        existing_project: true,
        ..options
    };
    assert_eq!(run(&options).unwrap().as_str(), "matrix");
    assert_eq!(read(&dir.join("KnapSaC.toml")), EXECUTABLE_TOML);
}

#[test]
fn an_invalid_name_of_the_directory_is_an_error_that_changes_nothing() {
    let test_dir = TestDir::new();
    for (name, expected) in [
        (
            "My Project",
            IdentifierError::Name("My Project".to_string()),
        ),
        ("exec", IdentifierError::Exec),
    ] {
        let dir = test_dir.join(name);
        match run(&options(dir.join("."))) {
            Err(InitError::InvalidName { source, .. }) => assert_eq!(source, expected),
            other => panic!("{name}: {other:?}"),
        }
        assert!(!exists(&dir), "{name}");
    }
    let error = run(&options(test_dir.join("exec"))).unwrap_err();
    assert_eq!(
        error.details(),
        ["To give the package another name, use `--name <name>`."]
    );
}

#[test]
fn an_empty_directory_is_used_without_asking() {
    let test_dir = TestDir::new();
    let dir = test_dir.dir("matrix");
    let mut ask = |_: &Path| -> io::Result<bool> { panic!("asked for an empty directory") };
    init(&options(dir.clone()), Some(&mut ask), &output().0).unwrap();
    assert_eq!(read(&dir.join("KnapSaC.toml")), EXECUTABLE_TOML);
}

/// A directory `matrix` with a file `notes.txt`.
fn not_empty(test_dir: &TestDir) -> PathBuf {
    not_empty_named(test_dir, "matrix")
}

fn not_empty_named(test_dir: &TestDir, name: &str) -> PathBuf {
    let dir = test_dir.dir(name);
    file_access::write(&dir.join("notes.txt"), "notes\n").unwrap();
    dir
}

#[test]
fn a_directory_that_is_not_empty_is_used_after_yes() {
    let test_dir = TestDir::new();
    let dir = not_empty(&test_dir);
    let asked = Cell::new(0);
    let mut ask = |asked_dir: &Path| {
        assert_eq!(asked_dir, dir);
        asked.set(asked.get() + 1);
        Ok(true)
    };
    init(&options(dir.clone()), Some(&mut ask), &output().0).unwrap();
    assert_eq!(asked.get(), 1);
    assert_eq!(
        names(&dir),
        [".git", ".gitignore", "KnapSaC.toml", "notes.txt", "src"]
    );
    assert_eq!(read(&dir.join("notes.txt")), "notes\n");
    assert!(is_repository_root(&dir));
}

#[test]
fn no_cancels_without_changing_anything() {
    let test_dir = TestDir::new();
    let dir = not_empty(&test_dir);
    let mut ask = |_: &Path| Ok(false);
    let error = init(&options(dir.clone()), Some(&mut ask), &output().0).unwrap_err();
    assert!(matches!(error, InitError::Cancelled { .. }), "{error:?}");
    assert_eq!(names(&dir), ["notes.txt"]);
}

#[test]
fn a_failed_question_changes_nothing() {
    let test_dir = TestDir::new();
    let dir = not_empty(&test_dir);
    let mut ask = |_: &Path| Err(io::Error::other("no answer"));
    let error = init(&options(dir.clone()), Some(&mut ask), &output().0).unwrap_err();
    assert!(matches!(error, InitError::Question(_)), "{error:?}");
    assert_eq!(names(&dir), ["notes.txt"]);
}

#[test]
fn existing_project_answers_yes_without_asking() {
    let test_dir = TestDir::new();
    let dir = not_empty(&test_dir);
    let existing = InitOptions {
        existing_project: true,
        ..options(dir.clone())
    };
    let mut ask = |_: &Path| -> io::Result<bool> { panic!("asked with --existing-project") };
    init(&existing, Some(&mut ask), &output().0).unwrap();
    assert!(exists(&dir.join("KnapSaC.toml")));
    assert_eq!(read(&dir.join("notes.txt")), "notes\n");
    // Without a terminal too.
    let other = not_empty_named(&test_dir, "other");
    run(&InitOptions {
        existing_project: true,
        ..options(other.clone())
    })
    .unwrap();
    assert!(exists(&other.join("KnapSaC.toml")));
}

#[test]
fn without_a_terminal_a_directory_that_is_not_empty_is_an_error() {
    let test_dir = TestDir::new();
    let dir = not_empty(&test_dir);
    let error = run(&options(dir.clone())).unwrap_err();
    assert!(matches!(error, InitError::NotEmpty { .. }), "{error:?}");
    assert_eq!(
        error.details(),
        ["To add the project to it without asking, use `--existing-project`."]
    );
    assert_eq!(names(&dir), ["notes.txt"]);
}

#[test]
fn an_existing_configuration_file_is_an_error() {
    let test_dir = TestDir::new();
    let dir = test_dir.dir("matrix");
    file_access::write(&dir.join("KnapSaC.toml"), "# mine\n").unwrap();
    let options = InitOptions {
        existing_project: true,
        ..options(dir.clone())
    };
    let error = run(&options).unwrap_err();
    assert!(
        matches!(&error, InitError::AlreadyAPackage { path } if *path == dir.join("KnapSaC.toml")),
        "{error:?}"
    );
    assert_eq!(names(&dir), ["KnapSaC.toml"]);
    assert_eq!(read(&dir.join("KnapSaC.toml")), "# mine\n");
}

#[test]
fn an_existing_source_file_is_an_error_before_anything_is_written() {
    let test_dir = TestDir::new();
    for (lib, file) in [(false, "main.sac"), (true, "Matrix.sac")] {
        let dir = test_dir.join("matrix");
        file_access::create_dir_all(&dir.join("src")).unwrap();
        file_access::write(&dir.join("src").join(file), "mine\n").unwrap();
        let options = InitOptions {
            lib,
            existing_project: true,
            ..options(dir.clone())
        };
        let error = run(&options).unwrap_err();
        assert!(
            matches!(&error, InitError::Exists { path } if *path == dir.join("src").join(file)),
            "{error:?}"
        );
        assert_eq!(names(&dir), ["src"]);
        assert_eq!(names(&dir.join("src")), [file]);
        assert_eq!(read(&dir.join("src").join(file)), "mine\n");
        file_access::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn an_existing_src_directory_is_used() {
    let test_dir = TestDir::new();
    let dir = test_dir.dir("matrix");
    file_access::create_dir(&dir.join("src")).unwrap();
    file_access::write(&dir.join("src/Other.sac"), "mine\n").unwrap();
    let options = InitOptions {
        existing_project: true,
        ..options(dir.clone())
    };
    run(&options).unwrap();
    assert_eq!(names(&dir.join("src")), ["Other.sac", "main.sac"]);
    assert_eq!(read(&dir.join("src/Other.sac")), "mine\n");
    assert_eq!(read(&dir.join("src/main.sac")), MAIN);
}

#[test]
fn a_file_named_src_is_an_error() {
    let test_dir = TestDir::new();
    let dir = test_dir.dir("matrix");
    file_access::write(&dir.join("src"), "mine\n").unwrap();
    let options = InitOptions {
        existing_project: true,
        ..options(dir.clone())
    };
    let error = run(&options).unwrap_err();
    assert!(
        matches!(&error, InitError::NotADirectory { path } if *path == dir.join("src")),
        "{error:?}"
    );
    assert_eq!(names(&dir), ["src"]);
}

#[test]
fn a_path_through_a_file_is_an_error() {
    let test_dir = TestDir::new();
    let file = test_dir.file("file", "mine\n");
    let error = run(&options(file.join("matrix"))).unwrap_err();
    assert!(
        matches!(&error, InitError::NotADirectory { path } if *path == file),
        "{error:?}"
    );
    let error = run(&options(file.clone())).unwrap_err();
    assert!(
        matches!(&error, InitError::NotADirectory { .. }),
        "{error:?}"
    );
    assert_eq!(read(&file), "mine\n");
}

#[test]
fn inside_a_working_tree_there_is_no_git_init_and_no_new_gitignore() {
    let test_dir = TestDir::new();
    let repository = test_dir.repository("repository", &[("README", "A repository\n")]);
    let dir = repository.join("matrix");
    run(&options(dir.clone())).unwrap();
    assert_eq!(names(&dir), ["KnapSaC.toml", "src"]);
    assert!(is_repository_root(&repository));
}

#[test]
fn a_gitignore_gets_the_line_once() {
    let test_dir = TestDir::new();
    let repository = test_dir.repository("repository", &[]);
    for (old, new) in [
        ("", "/target/\n"),
        ("*.o\n", "*.o\n/target/\n"),
        ("*.o", "*.o\n/target/\n"),
        ("/target/\n*.o\n", "/target/\n*.o\n"),
        ("*.o\r\n/target/\r\n", "*.o\r\n/target/\r\n"),
        ("target/\n", "target/\n/target/\n"),
    ] {
        // With `git init`, inside a working tree and with `--no-git`.
        let cases = [
            (test_dir.join("matrix"), true, true),
            (repository.join("matrix"), true, false),
            (test_dir.join("other"), false, false),
        ];
        for (dir, git, git_init) in cases {
            file_access::create_dir(&dir).unwrap();
            file_access::write(&dir.join(".gitignore"), old).unwrap();
            let options = InitOptions {
                git,
                existing_project: true,
                ..options(dir.clone())
            };
            run(&options).unwrap();
            assert_eq!(read(&dir.join(".gitignore")), new, "{old:?} in {dir:?}");
            assert_eq!(exists(&dir.join(".git")), git_init, "{old:?} in {dir:?}");
            file_access::remove_dir_all(&dir).unwrap();
        }
    }
}

#[test]
fn no_git_makes_no_repository_and_no_gitignore() {
    let test_dir = TestDir::new();
    let dir = test_dir.join("matrix");
    let options = InitOptions {
        git: false,
        ..options(dir.clone())
    };
    run(&options).unwrap();
    assert_eq!(names(&dir), ["KnapSaC.toml", "src"]);
    assert_eq!(
        crate::git::Git::new(&no_output())
            .repository_root(&dir)
            .unwrap(),
        None
    );
}

#[test]
fn a_failed_git_init_undoes_everything_but_keeps_an_existing_git() {
    let test_dir = TestDir::new();
    let dir = test_dir.dir("matrix");
    file_access::create_dir(&dir.join("src")).unwrap();
    file_access::write(&dir.join("src/Other.sac"), "mine\n").unwrap();
    file_access::write(&dir.join(".gitignore"), "*.o\n").unwrap();
    // An empty `.git` is not a repository for `git`, and `git init` cannot
    // fill a `.git` that cannot be written.
    let git_dir = dir.join(".git");
    file_access::create_dir(&git_dir).unwrap();
    let mut permissions = file_access::metadata(&git_dir).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&git_dir, permissions).unwrap();
    if file_access::write(&git_dir.join("probe"), "").is_ok() {
        // As root, permissions do not stop `git`.
        eprintln!("skipped: `.git` can be written although it is read-only");
        return;
    }
    assert_eq!(
        crate::git::Git::new(&no_output())
            .repository_root(&dir)
            .unwrap(),
        None
    );
    let options = InitOptions {
        existing_project: true,
        ..options(dir.clone())
    };
    let error = run(&options).unwrap_err();
    assert!(
        matches!(error, InitError::Git(crate::git::GitError::Failed { .. })),
        "{error:?}"
    );
    assert_eq!(names(&dir), [".git", ".gitignore", "src"]);
    assert_eq!(read(&dir.join(".gitignore")), "*.o\n");
    assert_eq!(names(&dir.join("src")), ["Other.sac"]);
    assert_eq!(read(&dir.join("src/Other.sac")), "mine\n");
    assert!(names(&git_dir).is_empty());
}

#[test]
fn a_path_with_dots_is_read_as_text_also_when_a_part_is_missing() {
    let test_dir = TestDir::new();
    // `new/.` is `new`, which is created.
    let new = InitOptions {
        git: false,
        ..options(test_dir.join("new").join("."))
    };
    assert_eq!(run(&new).unwrap().as_str(), "new");
    assert_eq!(names(test_dir.path()), ["new"]);
    assert_eq!(
        read(&test_dir.join("new").join("KnapSaC.toml"))
            .lines()
            .nth(1),
        Some("name = \"new\"")
    );
    // `matrix/new/..` is `matrix`; `new` is never created.
    let parent = InitOptions {
        git: false,
        ..options(test_dir.join("matrix").join("new").join(".."))
    };
    assert_eq!(run(&parent).unwrap().as_str(), "matrix");
    assert_eq!(names(&test_dir.join("matrix")), ["KnapSaC.toml", "src"]);
    assert_eq!(
        read(&test_dir.join("matrix").join("KnapSaC.toml")),
        EXECUTABLE_TOML
    );
}

/// Runs `init` in a directory that is not empty, with an `ask` that answers
/// yes after `change`.
fn run_with_change(dir: &Path, change: impl Fn()) -> Result<PackageName, InitError> {
    let mut ask = |_: &Path| {
        change();
        Ok(true)
    };
    init(&options(dir.to_path_buf()), Some(&mut ask), &output().0)
}

#[test]
fn a_configuration_file_that_appears_during_the_question_is_kept() {
    let test_dir = TestDir::new();
    let dir = not_empty(&test_dir);
    let error = run_with_change(&dir, || {
        file_access::write(&dir.join("KnapSaC.toml"), "# mine\n").unwrap();
    })
    .unwrap_err();
    assert!(
        matches!(&error, InitError::Exists { path } if *path == dir.join("KnapSaC.toml")),
        "{error:?}"
    );
    // The new `src/` is removed, and the file is kept.
    assert_eq!(names(&dir), ["KnapSaC.toml", "notes.txt"]);
    assert_eq!(read(&dir.join("KnapSaC.toml")), "# mine\n");
}

#[test]
fn a_source_file_that_appears_during_the_question_is_kept() {
    let test_dir = TestDir::new();
    let dir = not_empty(&test_dir);
    file_access::create_dir(&dir.join("src")).unwrap();
    let error = run_with_change(&dir, || {
        file_access::write(&dir.join("src/main.sac"), "mine\n").unwrap();
    })
    .unwrap_err();
    assert!(
        matches!(&error, InitError::Exists { path } if *path == dir.join("src/main.sac")),
        "{error:?}"
    );
    // The new `KnapSaC.toml` is removed, and the file is kept.
    assert_eq!(names(&dir), ["notes.txt", "src"]);
    assert_eq!(names(&dir.join("src")), ["main.sac"]);
    assert_eq!(read(&dir.join("src/main.sac")), "mine\n");
}

#[test]
fn a_directory_that_appears_during_the_question_is_kept() {
    let test_dir = TestDir::new();
    let dir = not_empty(&test_dir);
    let error = run_with_change(&dir, || {
        file_access::create_dir(&dir.join("src")).unwrap();
    })
    .unwrap_err();
    match &error {
        InitError::FileAccess(FileAccessError::Io { path, source, .. }) => {
            assert_eq!(*path, dir.join("src"));
            assert_eq!(source.kind(), io::ErrorKind::AlreadyExists);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(names(&dir), ["notes.txt", "src"]);
    assert!(names(&dir.join("src")).is_empty());
}

#[test]
fn a_change_to_gitignore_during_the_question_is_kept() {
    let test_dir = TestDir::new();
    // A changed `.gitignore`, and one that appears.
    for (old, changed) in [(Some("*.o\n"), "*.o\n*.a\n"), (None, "*.a\n")] {
        let dir = not_empty(&test_dir);
        let gitignore = dir.join(".gitignore");
        if let Some(old) = old {
            file_access::write(&gitignore, old).unwrap();
        }
        run_with_change(&dir, || file_access::write(&gitignore, changed).unwrap()).unwrap();
        assert_eq!(read(&gitignore), format!("{changed}/target/\n"), "{old:?}");
        assert!(is_repository_root(&dir));
        file_access::remove_dir_all(&dir).unwrap();
    }
}
