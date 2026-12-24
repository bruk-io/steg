//! Declaring a tab's size and seeing the screen take it, for the files under `tests/` that do.

use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use steg_sdk::{Connection, Incoming, Response, Screen, ScreenUpdate, Size};

const BOUND: Duration = Duration::from_secs(20);

/// Declares `tab` to be `columns` by `rows`, and reads until the server has agreed and `held`,
/// the screen of `attachment`, has that size.
///
/// The two come in either order: the pane tells its attachments within a tick of the resize,
/// whether or not the reply has been written. So neither may be thrown away while waiting for
/// the other, and every update that comes first is applied to `held`.
pub fn declare_and_see_size(
    stream: &mut UnixStream,
    connection: &mut Connection,
    tab: &str,
    attachment: u32,
    held: &mut Screen,
    (columns, rows): (u16, u16),
) {
    let (call, bytes) = connection
        .declare_size(Some(tab), columns, rows)
        .expect("a valid call");
    stream.write_all(&bytes).unwrap();

    let usual_timeout = stream.read_timeout().unwrap();
    let deadline = Instant::now() + BOUND;
    let mut agreed = false;
    while !agreed || held.size != Size::new(columns, rows) {
        match connection.poll() {
            Some(Incoming::Reply { id, response }) => {
                assert_eq!(id, call, "the reply must carry the id this call minted");
                assert!(matches!(response, Response::Ok(_)), "{response:?}");
                agreed = true;
            }
            Some(Incoming::StreamControl { stream, payload }) if stream == attachment => {
                apply(held, serde_json::from_slice(&payload).unwrap());
            }
            Some(_) => {}
            None => {
                let left = deadline.saturating_duration_since(Instant::now());
                assert!(
                    !left.is_zero(),
                    "{columns}x{rows}: agreed: {agreed}, last seen: {:?}",
                    held.size
                );
                stream.set_read_timeout(Some(left)).unwrap();
                let mut buf = [0_u8; 65536];
                match stream.read(&mut buf) {
                    Ok(0) => panic!("the server closed the connection"),
                    Ok(n) => connection.receive(&buf[..n]),
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                    Err(error) => panic!("read failed: {error}"),
                }
            }
        }
    }
    stream.set_read_timeout(usual_timeout).unwrap();
}

fn apply(held: &mut Screen, update: ScreenUpdate) {
    match update {
        ScreenUpdate::Full { screen, .. } => *held = screen,
        ScreenUpdate::Delta { rows, cursor, .. } => {
            for (position, row) in rows {
                if let Some(slot) = held.rows.get_mut(usize::from(position)) {
                    *slot = row;
                }
            }
            held.cursor = cursor;
        }
        ScreenUpdate::Unchanged => {}
        ScreenUpdate::Ended { reason } => panic!("the pane ended: {reason:?}"),
    }
}
