//! What goes to a running program's standard input, written on a thread of its own.
//!
//! A pseudo-terminal holds only so much that its program has not read, and a write to a full one
//! waits. A program can fill it by itself, by asking its terminal questions and never reading
//! the answers, so the pane's own thread never waits for anything to be written: it would stop
//! drawing, and answering its window, until the program read.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;

/// The most bytes of replies that may be waiting for a program when another is added. A program
/// this far behind is not reading them, and what it asks from then on is not answered.
const REPLIES_WAIT_LIMIT: usize = 64 * 1024;

/// The most bytes of typing that may be waiting for a program when more is added. Far more than
/// a person types, so that only pasting or sending a great deal to a program that is not
/// reading reaches it.
const TYPED_WAIT_LIMIT: usize = 64 * 1024 * 1024;

/// One run's standard input. What is sent arrives in the order it was sent, typing and replies
/// alike, so a key typed behind unread input reaches the program only once it has read that.
///
/// The thread ends once this is dropped and what was sent is written, or when the program's end
/// of the pseudo-terminal has gone. Nothing joins it, since it may be waiting for a program that
/// will never read.
pub(crate) struct ProgramInput {
    queue: Sender<Piece>,
    typed: Waiting,
    replies: Waiting,
}

struct Piece {
    bytes: Vec<u8>,
    /// Where to take these bytes off again once they are written.
    waiting: Arc<AtomicUsize>,
}

/// How many bytes of one kind have been sent and not yet written, and the most there may be
/// when another piece is added. So one piece is always taken whole, however long it is.
struct Waiting {
    bytes: Arc<AtomicUsize>,
    limit: usize,
}

impl Waiting {
    fn up_to(limit: usize) -> Self {
        Self {
            bytes: Arc::default(),
            limit,
        }
    }
}

impl ProgramInput {
    pub(crate) fn new(mut writer: Box<dyn Write + Send>) -> Self {
        let (queue, sent) = mpsc::channel::<Piece>();
        thread::spawn(move || {
            for piece in sent {
                if writer.write_all(&piece.bytes).is_err() {
                    return;
                }
                piece
                    .waiting
                    .fetch_sub(piece.bytes.len(), Ordering::Relaxed);
            }
        });
        Self {
            queue,
            typed: Waiting::up_to(TYPED_WAIT_LIMIT),
            replies: Waiting::up_to(REPLIES_WAIT_LIMIT),
        }
    }

    /// Sends what a person typed or a client sent, and does not wait. It is dropped, whole, if
    /// [`TYPED_WAIT_LIMIT`] is reached.
    pub(crate) fn write(&self, bytes: Vec<u8>) {
        self.send(bytes, &self.typed);
    }

    /// Sends the terminal's own replies and does not wait. They are dropped if
    /// [`REPLIES_WAIT_LIMIT`] is reached.
    pub(crate) fn reply(&self, bytes: Vec<u8>) {
        self.send(bytes, &self.replies);
    }

    fn send(&self, bytes: Vec<u8>, waiting: &Waiting) {
        if bytes.is_empty() || waiting.bytes.load(Ordering::Relaxed) >= waiting.limit {
            return;
        }
        waiting.bytes.fetch_add(bytes.len(), Ordering::Relaxed);
        // An error means the program has gone, and its input with it.
        let _ = self.queue.send(Piece {
            bytes,
            waiting: Arc::clone(&waiting.bytes),
        });
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::{ProgramInput, REPLIES_WAIT_LIMIT, TYPED_WAIT_LIMIT};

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

    /// The input of a program that reads nothing until the sender is dropped, and what it reads.
    fn program() -> (ProgramInput, Sender<()>, Receiver<Vec<u8>>) {
        let (let_go, held) = channel();
        let (read, has_read) = channel();
        let input = ProgramInput::new(Box::new(Program { held, read }));
        (input, let_go, has_read)
    }

    #[test]
    fn a_program_too_far_behind_loses_replies_and_nothing_that_was_typed() {
        let (input, let_go, has_read) = program();

        input.reply(vec![b'r'; REPLIES_WAIT_LIMIT]);
        input.reply(b"lost".to_vec());
        input.write(b"typed".to_vec());
        drop(let_go);

        assert_eq!(has_read.recv().unwrap().len(), REPLIES_WAIT_LIMIT);
        // Read after the replies were taken off what is waiting, so there is room again.
        assert_eq!(has_read.recv().unwrap(), b"typed");
        input.reply(b"answered again".to_vec());
        drop(input);
        let rest: Vec<Vec<u8>> = has_read.iter().collect();
        assert_eq!(rest, [b"answered again".to_vec()]);
    }

    #[test]
    fn a_program_with_too_much_typing_unread_loses_the_next_and_is_still_answered() {
        let (input, let_go, has_read) = program();

        input.write(vec![b't'; TYPED_WAIT_LIMIT]);
        input.write(b"lost".to_vec());
        input.reply(b"answer".to_vec());
        drop(let_go);

        assert_eq!(has_read.recv().unwrap().len(), TYPED_WAIT_LIMIT);
        assert_eq!(has_read.recv().unwrap(), b"answer");
        input.write(b"typed again".to_vec());
        drop(input);
        let rest: Vec<Vec<u8>> = has_read.iter().collect();
        assert_eq!(rest, [b"typed again".to_vec()]);
    }
}
