use std::sync::mpsc;
use std::time::Duration;

use crate::commands::clean::{Removed, clean};
use crate::file_access;
use crate::output::{Output, Verbosity};
use crate::project::ProjectLock;
use crate::testing::{OutputBuffer, TestDir, no_output};

/// An output that writes into a buffer, with the buffer.
fn buffered() -> (Output, OutputBuffer) {
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
    (output, buffer)
}

#[test]
fn clean_empties_target_but_keeps_build_lock() {
    let dir = TestDir::new();
    let target = dir.join("target");
    let work = target.join("x86_64/default/work/1");
    file_access::create_dir_all(&work).unwrap();
    file_access::write(&target.join("build.lock"), "").unwrap();
    file_access::write(&target.join("matrix"), "1234567").unwrap();
    file_access::write(&work.join("Matrix.c"), "abc").unwrap();
    // A symbolic link to a directory is removed, not followed.
    let kept = dir.dir("kept");
    file_access::write(&kept.join("file"), "12").unwrap();
    std::os::unix::fs::symlink(&kept, target.join("link")).unwrap();
    let link_size = file_access::symlink_metadata(&target.join("link"))
        .unwrap()
        .len();

    let (output, buffer) = buffered();
    let removed = clean(dir.path(), &output).unwrap();

    assert_eq!(
        removed,
        Removed {
            files: 3,
            bytes: 10 + link_size
        }
    );
    assert_eq!(
        file_access::read_dir(&target).unwrap(),
        [target.join("build.lock")]
    );
    assert_eq!(file_access::read_dir(&kept).unwrap(), [kept.join("file")]);
    assert_eq!(
        buffer.text(),
        format!("Removed 3 files, {} B\n", 10 + link_size)
    );
}

#[test]
fn clean_removes_read_only_directories_in_a_script_s_output() {
    let dir = TestDir::new();
    let target = dir.join("target");
    let locked = target.join("x86_64/default/script/utils/locked");
    file_access::create_dir_all(&locked.join("sub")).unwrap();
    file_access::write(&locked.join("sub/file"), "x").unwrap();
    file_access::remove_write_permission(&locked.join("sub/file")).unwrap();
    file_access::remove_write_permission(&locked.join("sub")).unwrap();
    file_access::remove_write_permission(&locked).unwrap();

    let removed = clean(dir.path(), &no_output()).unwrap();

    assert_eq!(removed, Removed { files: 1, bytes: 1 });
    assert_eq!(
        file_access::read_dir(&target).unwrap(),
        [target.join("build.lock")]
    );
}

#[test]
fn clean_of_one_file_says_file() {
    let dir = TestDir::new();
    let target = dir.dir("target");
    file_access::write(&target.join("matrix"), "1").unwrap();
    let (output, buffer) = buffered();
    clean(dir.path(), &output).unwrap();
    assert_eq!(buffer.text(), "Removed 1 file, 1 B\n");
}

#[test]
fn clean_without_target_creates_nothing_and_succeeds() {
    let dir = TestDir::new();
    let (output, buffer) = buffered();
    assert_eq!(clean(dir.path(), &output).unwrap(), Removed::default());
    assert!(!file_access::exists(&dir.join("target")).unwrap());
    assert_eq!(buffer.text(), "Removed 0 files, 0 B\n");
}

#[test]
fn clean_of_a_target_without_build_lock_leaves_only_build_lock() {
    let dir = TestDir::new();
    let target = dir.dir("target");
    file_access::write(&target.join("matrix"), "1").unwrap();
    clean(dir.path(), &no_output()).unwrap();
    assert_eq!(
        file_access::read_dir(&target).unwrap(),
        [target.join("build.lock")]
    );
}

#[test]
fn clean_waits_for_a_build_of_the_project() {
    let dir = TestDir::new();
    let build = ProjectLock::take(dir.path(), &no_output()).unwrap();
    let matrix = dir.join("target").join("matrix");
    file_access::write(&matrix, "1").unwrap();
    let path = dir.path().to_path_buf();
    let (output, buffer) = buffered();
    let (done, has_finished) = mpsc::channel();
    let cleaner = std::thread::spawn(move || {
        let removed = clean(&path, &output).unwrap();
        done.send(removed).unwrap();
    });
    for _ in 0..1000 {
        if !buffer.text().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    // While the build holds the lock, nothing is removed.
    assert!(
        has_finished
            .recv_timeout(Duration::from_millis(100))
            .is_err()
    );
    assert!(file_access::exists(&matrix).unwrap());
    drop(build);
    let removed = has_finished.recv_timeout(Duration::from_secs(10)).unwrap();
    cleaner.join().unwrap();
    assert_eq!(removed, Removed { files: 1, bytes: 1 });
    assert!(!file_access::exists(&matrix).unwrap());
    assert_eq!(
        buffer.text(),
        "Waiting for another KnapSaC process that uses this project\n\
         Removed 1 file, 1 B\n"
    );
}
