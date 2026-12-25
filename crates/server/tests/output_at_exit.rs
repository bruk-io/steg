//! A program's output outlives it, through a real pseudo-terminal: macOS throws away what is
//! still unread when the last hold on a terminal's program side is let go of, about 0.6 s
//! after it starts waiting for a reader.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use steg_server::{LaunchSpec, ProgramLauncher, RealLauncher, SpawnedProgram};

const BOUND: Duration = Duration::from_secs(20);

fn spawn(argv: &[&str]) -> SpawnedProgram {
    let spec = LaunchSpec {
        argv: argv.iter().map(ToString::to_string).collect(),
        cwd: "/".to_string(),
        env: Vec::new(),
        size: (80, 24),
    };
    RealLauncher::default().spawn(&spec).unwrap()
}

/// Whether the program is gone within `bound`.
fn ends_within(program: &mut SpawnedProgram, bound: Duration) -> bool {
    let deadline = Instant::now() + bound;
    while program.child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

#[test]
fn what_a_quick_program_printed_is_there_however_late_it_is_first_read() {
    let mut program = spawn(&["/bin/echo", "out"]);
    // Past the 0.6 s, or until the system has let the program go, whichever is first.
    ends_within(&mut program, Duration::from_secs(2));

    let mut output = String::new();
    program.reader.read_to_string(&mut output).unwrap();
    assert_eq!(output, "out\r\n");
    assert!(ends_within(&mut program, BOUND));
}

/// Keeping the terminal open for good would save the output too, and would keep this program
/// from ever ending: it waits for a reader that a stopped terminal gives nothing.
#[test]
fn a_program_killed_with_its_output_stopped_still_ends() {
    let mut program = spawn(&["/usr/bin/yes"]);
    let mut reader = std::mem::replace(&mut program.reader, Box::new(std::io::empty()));
    let (read, was_read) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 1024];
        while reader.read(&mut buffer).is_ok_and(|count| count > 0) {
            let _ = read.send(());
        }
    });
    was_read.recv_timeout(BOUND).unwrap();
    program.writer.write_all(b"\x13").unwrap();
    // Nothing more comes once the terminal has stopped.
    while was_read.recv_timeout(Duration::from_millis(300)).is_ok() {}

    program.child.kill().unwrap();
    assert!(ends_within(&mut program, BOUND));
}
