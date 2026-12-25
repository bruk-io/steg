//! What goes to a running program's standard input, written on a thread of its own.
//!
//! A pseudo-terminal holds only so much that its program has not read, and a write to a full one
//! waits. A program can fill it by itself, by asking its terminal questions and never reading
//! the answers, so the pane's own thread never waits for a reply to be written: it would stop
//! drawing, and answering its window, until the program read.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;

/// The most bytes of replies that may be waiting for a program when another is added. A program
/// this far behind is not reading them, and what it asks from then on is not answered.
const REPLIES_WAIT_LIMIT: usize = 64 * 1024;

/// One run's standard input. What is sent arrives in the order it was sent.
///
/// The thread ends once this is dropped and what was sent is written, or when the program's end
/// of the pseudo-terminal has gone. Nothing joins it, since it may be waiting for a program that
/// will never read.
pub(crate) struct ProgramInput {
    queue: Sender<Piece>,
    /// How many bytes of replies have been sent and not yet written.
    waiting: Arc<AtomicUsize>,
}

enum Piece {
    /// What a person typed or a client sent, and where to say that it is written.
    Typed(Vec<u8>, Sender<()>),
    /// What the terminal answered.
    Reply(Vec<u8>),
}

impl ProgramInput {
    pub(crate) fn new(mut writer: Box<dyn Write + Send>) -> Self {
        let (queue, sent) = mpsc::channel();
        let waiting = Arc::new(AtomicUsize::new(0));
        let left = Arc::clone(&waiting);
        thread::spawn(move || {
            for piece in sent {
                let written = match piece {
                    Piece::Typed(bytes, done) => {
                        let written = writer.write_all(&bytes);
                        let _ = done.send(());
                        written
                    }
                    Piece::Reply(bytes) => {
                        let written = writer.write_all(&bytes);
                        left.fetch_sub(bytes.len(), Ordering::Relaxed);
                        written
                    }
                };
                if written.is_err() {
                    return;
                }
            }
        });
        Self { queue, waiting }
    }

    /// Writes what a person typed or a client sent, and returns once it is written or the
    /// program has gone. So a pane does wait for a program that will not read what it is sent,
    /// the limit TASK-1.114 accepted.
    pub(crate) fn write(&self, bytes: Vec<u8>) {
        let (done, written) = mpsc::channel();
        let _ = self.queue.send(Piece::Typed(bytes, done));
        // An error means the thread has ended, and dropped the other end.
        let _ = written.recv();
    }

    /// Sends the terminal's own replies and does not wait. They are dropped if
    /// [`REPLIES_WAIT_LIMIT`] is reached.
    pub(crate) fn reply(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() && self.waiting.load(Ordering::Relaxed) < REPLIES_WAIT_LIMIT {
            self.waiting.fetch_add(bytes.len(), Ordering::Relaxed);
            let _ = self.queue.send(Piece::Reply(bytes));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::{ProgramInput, REPLIES_WAIT_LIMIT};

    /// A program that reads nothing until the other end of `held` has gone, then everything.
    struct Program {
        held: Receiver<()>,
        read: Sender<Vec<u8>>,
    }

    impl Write for Program {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let _ = self.held.recv();
            let _ = self.read.send(bytes.to_vec());
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_program_too_far_behind_loses_replies_and_nothing_that_was_typed() {
        let (let_go, held) = channel();
        let (read, has_read) = channel();
        let input = ProgramInput::new(Box::new(Program { held, read }));

        input.reply(vec![b'r'; REPLIES_WAIT_LIMIT]);
        input.reply(b"lost".to_vec());
        drop(let_go);
        input.write(b"typed".to_vec());
        input.reply(b"answered again".to_vec());
        drop(input);

        let read: Vec<Vec<u8>> = has_read.iter().collect();
        assert_eq!(read[0].len(), REPLIES_WAIT_LIMIT);
        assert_eq!(read[1..], [b"typed".to_vec(), b"answered again".to_vec()]);
    }
}
