//! Keeps identifiers from being used twice across servers on one socket: a
//! server starts above a mark on disk, and keeps the mark ahead of what it
//! has minted. The clock stands behind the mark, so that a lost or unusable
//! one, or a build from before there was one, does not mean starting again
//! at zero.

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use crate::state_dir::StateDir;

/// How many identifiers a written mark reserves.
pub(crate) const BLOCK: u64 = 1 << 20;

/// A mark above this is taken as damaged: the clock is nowhere near it, and
/// counting up from it could run out.
const HIGHEST_BELIEVED: u64 = u64::MAX / 2;

/// How long a stopping server waits for a write still under way.
const WRITE_WAIT: Duration = Duration::from_secs(2);

/// The first identifier: the larger of the mark and the seconds since 1970
/// times 256. The part of a second is counted too, so that two servers
/// started within one second still differ.
fn first_id(mark: Option<u64>, since_epoch: Duration) -> u64 {
    let now =
        u64::try_from(since_epoch.as_nanos() * 256 / 1_000_000_000).unwrap_or(HIGHEST_BELIEVED);
    mark.map_or(now, |mark| mark.max(now))
}

/// The mark to write once half of the block below `reserved` is used.
fn next_mark(reserved: u64, next: u64) -> Option<u64> {
    (next >= reserved.saturating_sub(BLOCK / 2)).then(|| next.saturating_add(BLOCK))
}

fn parse(bytes: &[u8]) -> Option<u64> {
    std::str::from_utf8(bytes)
        .ok()?
        .trim()
        .parse()
        .ok()
        .filter(|mark| *mark <= HIGHEST_BELIEVED)
}

/// The mark file of one server, and how far it has been reserved.
#[derive(Debug)]
pub(crate) struct IdMark {
    dir: StateDir,
    name: String,
    reserved: u64,
    /// The write under way, if any: its end of the channel disconnects when
    /// the thread is done.
    writing: Option<Receiver<()>>,
}

/// Gives the first identifier this server may mint, and writes the mark that
/// reserves a block from there. The mark is `None` when there is no folder or
/// it cannot be used; the identifier then comes from the clock alone.
pub(crate) fn reserve(
    folder: Option<&Path>,
    name: &str,
    since_epoch: Duration,
) -> (u64, Option<IdMark>) {
    let Some(Ok(dir)) = folder.map(StateDir::open) else {
        return (first_id(None, since_epoch), None);
    };
    let mark = dir
        .read(name)
        .ok()
        .flatten()
        .and_then(|bytes| parse(&bytes));
    let first = first_id(mark, since_epoch);
    let reserved = first.saturating_add(BLOCK);
    // A failed write is left: a later block is tried again, and the clock
    // stands behind it meanwhile.
    let _ = dir.write(name, reserved.to_string().as_bytes());
    let mark = IdMark {
        dir,
        name: name.to_string(),
        reserved,
        writing: None,
    };
    (first, Some(mark))
}

impl IdMark {
    /// Writes the next block, from a thread of its own, once half of this
    /// one is used. `next` is the next identifier to be minted.
    pub(crate) fn keep_ahead(&mut self, next: u64) {
        let Some(reserved) = next_mark(self.reserved, next) else {
            return;
        };
        // One write at a time, so that an older mark never lands on a newer.
        if let Some(done) = &self.writing
            && done.try_recv() == Err(mpsc::TryRecvError::Empty)
        {
            return;
        }
        let (done_tx, done_rx) = mpsc::channel();
        let dir = self.dir.clone();
        let name = self.name.clone();
        let spawned = thread::Builder::new()
            .name("steg-id-mark".to_string())
            .spawn(move || {
                let _done = done_tx;
                let _ = dir.write(&name, reserved.to_string().as_bytes());
            });
        if spawned.is_ok() {
            self.reserved = reserved;
            self.writing = Some(done_rx);
        }
    }
}

impl Drop for IdMark {
    fn drop(&mut self) {
        if let Some(done) = &self.writing {
            let _ = done.recv_timeout(WRITE_WAIT);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use super::{BLOCK, first_id, next_mark, reserve};
    use crate::test_support::ScopedTempDir;

    const NOW: Duration = Duration::from_secs(1_800_000_000);
    const NOW_ID: u64 = 1_800_000_000 * 256;

    #[test]
    fn a_mark_ahead_of_the_time_is_the_start() {
        assert_eq!(first_id(Some(NOW_ID + 7), NOW), NOW_ID + 7);
    }

    #[test]
    fn the_time_ahead_of_the_mark_is_the_start() {
        assert_eq!(first_id(Some(7), NOW), NOW_ID);
        assert_eq!(first_id(None, NOW), NOW_ID);
    }

    #[test]
    fn two_starts_within_one_second_differ() {
        assert!(first_id(None, NOW + Duration::from_millis(20)) > first_id(None, NOW));
    }

    #[test]
    fn an_unreadable_mark_leaves_the_time_and_is_replaced() {
        for bad in ["", "not a number", "-1", "18446744073709551615"] {
            let temp = ScopedTempDir::new("mark-unreadable");
            let folder = temp.path().join("steg");
            drop(reserve(Some(&folder), "ids", NOW));
            fs::write(folder.join("ids"), bad).unwrap();

            let (first, _mark) = reserve(Some(&folder), "ids", NOW);

            assert_eq!(first, NOW_ID, "mark {bad:?}");
            assert_eq!(
                fs::read_to_string(folder.join("ids")).unwrap(),
                (NOW_ID + BLOCK).to_string()
            );
        }
    }

    #[test]
    fn each_start_reserves_above_the_one_before() {
        let temp = ScopedTempDir::new("mark-restart");
        let folder = temp.path().join("steg");

        let (first, mark) = reserve(Some(&folder), "ids", NOW);
        drop(mark);
        let (second, _mark) = reserve(Some(&folder), "ids", NOW);

        assert_eq!(first, NOW_ID);
        assert_eq!(second, NOW_ID + BLOCK);
    }

    #[test]
    fn a_folder_that_cannot_be_used_leaves_the_time_and_no_mark() {
        let temp = ScopedTempDir::new("mark-no-folder");
        let folder = temp.path().join("steg");
        fs::write(&folder, "a file, not a folder").unwrap();

        let (first, mark) = reserve(Some(&folder), "ids", NOW);

        assert_eq!(first, NOW_ID);
        assert!(mark.is_none());
    }

    #[test]
    fn no_folder_leaves_the_time_and_no_mark() {
        let (first, mark) = reserve(None, "ids", NOW);

        assert_eq!(first, NOW_ID);
        assert!(mark.is_none());
    }

    #[test]
    fn the_next_block_is_due_when_half_is_used() {
        let reserved = NOW_ID + BLOCK;
        assert_eq!(next_mark(reserved, NOW_ID + BLOCK / 2 - 1), None);
        assert_eq!(
            next_mark(reserved, NOW_ID + BLOCK / 2),
            Some(NOW_ID + BLOCK / 2 + BLOCK)
        );
    }

    #[test]
    fn the_next_block_is_written_once_half_is_used() {
        let temp = ScopedTempDir::new("mark-ahead");
        let folder = temp.path().join("steg");
        let (first, mark) = reserve(Some(&folder), "ids", NOW);
        let mut mark = mark.unwrap();

        mark.keep_ahead(first + BLOCK / 2);
        drop(mark); // waits for the write

        assert_eq!(
            fs::read_to_string(folder.join("ids")).unwrap(),
            (first + BLOCK / 2 + BLOCK).to_string()
        );
    }
}
