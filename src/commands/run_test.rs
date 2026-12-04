use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

use crate::commands::run::Ran;

fn ran(raw: i32) -> Ran {
    Ran {
        name: "bench".parse().unwrap(),
        status: ExitStatus::from_raw(raw),
    }
}

#[test]
fn the_exit_code_is_the_program_s() {
    assert_eq!(ran(0).exit(), (0, None));
    assert_eq!(ran(3 << 8).exit(), (3, None));
    assert_eq!(ran(255 << 8).exit(), (255, None));
}

#[test]
fn a_signal_gives_128_plus_its_number_and_a_message() {
    assert_eq!(
        ran(libc::SIGSEGV).exit(),
        (
            u8::try_from(128 + libc::SIGSEGV).unwrap(),
            Some(format!(
                "bench was killed by signal {} (SIGSEGV)",
                libc::SIGSEGV
            ))
        )
    );
    // With a core dump.
    assert_eq!(
        ran(libc::SIGABRT | 0x80).exit().0,
        u8::try_from(128 + libc::SIGABRT).unwrap()
    );
    // A signal without a name.
    assert_eq!(
        ran(100).exit(),
        (228, Some("bench was killed by signal 100".to_string()))
    );
    // Ctrl-C gives 130 without a message.
    assert_eq!(ran(libc::SIGINT).exit(), (130, None));
}
