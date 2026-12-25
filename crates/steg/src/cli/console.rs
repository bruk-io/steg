//! Writing to standard output and standard error (doc-2 section 6). The
//! reader of standard output may stop early, as `head` does; that is a quiet
//! end, not a failure.

use std::io::{ErrorKind, Write};

/// How writing a result to standard output went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Printed {
    All,
    /// Whoever was reading it has gone.
    ReaderGone,
    /// It could not be written, and standard error says why.
    Failed,
}

impl Printed {
    /// The exit status of a command that ends here.
    #[must_use]
    pub const fn status(self) -> i32 {
        match self {
            Self::All | Self::ReaderGone => 0,
            Self::Failed => 1,
        }
    }
}

/// Writes `bytes` to standard output, all the way out.
#[must_use]
pub fn print(bytes: &[u8]) -> Printed {
    print_to(&mut std::io::stdout(), bytes)
}

pub(super) fn print_to(out: &mut impl Write, bytes: &[u8]) -> Printed {
    match out.write_all(bytes).and_then(|()| out.flush()) {
        Ok(()) => Printed::All,
        Err(err) if err.kind() == ErrorKind::BrokenPipe => Printed::ReaderGone,
        Err(err) => {
            eprintln!("steg: writing to standard output: {err}");
            Printed::Failed
        }
    }
}

/// Says `message` on standard error when `verbose` (`-v`) asks for it. One
/// nobody can read is not worth failing over.
pub fn note(verbose: bool, message: &str) {
    if verbose {
        let _ = writeln!(std::io::stderr(), "steg: {message}");
    }
}

#[cfg(test)]
mod tests {
    use std::io::{ErrorKind, Write};

    use super::{Printed, print_to};

    /// Output whose every write fails in one way.
    struct Broken(ErrorKind);

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(self.0.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_reader_that_has_gone_is_a_success() {
        let printed = print_to(&mut Broken(ErrorKind::BrokenPipe), b"text");
        assert_eq!(printed, Printed::ReaderGone);
        assert_eq!(printed.status(), 0);
    }

    #[test]
    fn output_that_cannot_be_written_is_a_failure_not_an_unreachable_server() {
        let printed = print_to(&mut Broken(ErrorKind::StorageFull), b"text");
        assert_eq!(printed.status(), 1);
    }
}
