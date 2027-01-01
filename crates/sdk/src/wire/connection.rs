//! The multiplexed connection's state: which streams are open, and turning
//! bytes into typed events and typed calls into bytes - with no socket,
//! clock, thread or runtime anywhere in this module (doc-16 R102).
//!
//! One type drives both ends (R102: "it serves both ends of the
//! connection, since the server is a consumer too"). No transport trait is
//! defined: a blocking CLI, GPUI's executor, and a future Python asyncio
//! transport each have a different I/O model, and Python cannot implement
//! a Rust trait at all, so a trait here would either leak one runtime's
//! shape into the public interface (doc-16 R106 forbids that) or constrain
//! nothing useful. The interface this crate defines is this method
//! contract itself: bytes handed to [`Connection::receive`], bytes taken
//! back from every `send_*`/[`Connection::call`]/[`Connection::reply`] -
//! who owns which buffer is `frame::Decoder`'s own doc.

use std::collections::HashSet;

use serde_json::{Map, Value};

use super::control::Control;
use super::frame::{CONTROL_STREAM, Decoder, Frame, FrameError, Kind, encode_frame};
use super::handshake::{
    ClientHello, Handshake, PROTOCOL_VERSION, Refusal, STEG_MAGIC, ServerHello, check_hello,
};
use crate::build_info::BuildIdentity;
use crate::client_kind::ClientKind;
use crate::description::{ApiError, Description, ErrorCode, Request, Response, validate};
use crate::ids::ClientId;
use crate::screen::{EndReason, ScreenUpdate};

/// Which end of a connection this value is driving. Nothing here changes
/// what can be *decoded* - decoding is symmetric - only which `send_*`
/// methods a caller is expected to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Client,
    Server,
}

/// One decoded item [`Connection::poll`] can hand back.
#[derive(Debug)]
pub enum Incoming {
    /// The first frame of a connection, in either direction - a
    /// `ClientHello`, `ServerHello` or `Refused` payload, undecoded. A
    /// server passes this to [`Connection::accept_or_refuse`]; a client
    /// passes it to [`super::handshake::parse_server_hello`]. Decoding it
    /// needs inputs (the server's own name, a freshly minted [`ClientId`])
    /// only the caller has, so `poll` does not decode it itself.
    Hello(Vec<u8>),
    /// A method call, by name, with its parameters (AC #5) - the id is
    /// matched against the [`Incoming::Reply`] this task answers it with.
    Request { id: u64, request: Request },
    /// A method's result or its error, matched by id (AC #5).
    Reply { id: u64, response: Response },
    /// An event this connection's `Description` declares (R38).
    Event { name: String, body: Value },
    /// An event by a name the `Description` does not declare. Surfaced
    /// distinctly rather than silently treated the same as a known one.
    UnknownEvent { name: String, body: Value },
    /// A control-kind frame on a registered, non-zero stream - a
    /// screen-mode attachment's update (decision-2 section 3). Its JSON
    /// shape belongs to whichever task owns that stream (TASK-1.47); this
    /// crate only demuxes it off the one connection, it does not decode it.
    StreamControl { stream: u32, payload: Vec<u8> },
    /// Opaque bytes on a registered, non-zero stream - terminal input in
    /// M1.
    Data { stream: u32, bytes: Vec<u8> },
    /// A frame for a stream this connection never opened. Surfaced, not
    /// silently dropped or silently accepted - decision-2 section 3's own
    /// invariant is that a correct implementation never produces one of
    /// these (`unknown_stream_frames=0`).
    UnknownStream { stream: u32, kind: Kind },
    /// The frame itself did not decode, or decoded but its payload was not
    /// valid JSON where JSON was expected.
    ///
    /// **Fatal, same as the [`FrameError`] it can come from
    /// (`frame::Decoder::next_frame`'s own doc): this connection does not
    /// resynchronise on its own.** [`Connection::poll`] called again after
    /// one gives the identical `Malformed` again, for ever - the caller is
    /// expected to drop the connection, not keep polling it.
    Malformed(String),
}

impl Incoming {
    /// The payload of a hello, `None` for anything else.
    #[must_use]
    pub fn into_hello(self) -> Option<Vec<u8>> {
        match self {
            Self::Hello(payload) => Some(payload),
            Self::Request { .. }
            | Self::Reply { .. }
            | Self::Event { .. }
            | Self::UnknownEvent { .. }
            | Self::StreamControl { .. }
            | Self::Data { .. }
            | Self::UnknownStream { .. }
            | Self::Malformed(_) => None,
        }
    }

    /// The response of the reply to the call `id`, `None` for anything else.
    #[must_use]
    pub fn into_reply_to(self, id: u64) -> Option<Response> {
        match self {
            Self::Reply {
                id: reply_id,
                response,
            } if reply_id == id => Some(response),
            Self::Hello(_)
            | Self::Request { .. }
            | Self::Reply { .. }
            | Self::Event { .. }
            | Self::UnknownEvent { .. }
            | Self::StreamControl { .. }
            | Self::Data { .. }
            | Self::UnknownStream { .. }
            | Self::Malformed(_) => None,
        }
    }
}

/// The multiplexed connection: open streams, and the one place bytes
/// become [`Incoming`] values and calls become bytes.
pub struct Connection {
    role: Role,
    description: Description,
    decoder: Decoder,
    open_streams: HashSet<u32>,
    next_id: u64,
}

impl Connection {
    #[must_use]
    pub fn new(role: Role, description: Description) -> Self {
        Self {
            role,
            description,
            decoder: Decoder::new(),
            open_streams: HashSet::new(),
            next_id: 1,
        }
    }

    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    /// Appends bytes this connection's owner read from its own transport.
    /// The caller owns the buffer it read into; this only ever borrows it.
    pub fn receive(&mut self, bytes: &[u8]) {
        self.decoder.push(bytes);
    }

    /// Opens a stream, so frames arriving on it are no longer
    /// [`Incoming::UnknownStream`]. Deliberately a separate, explicit call:
    /// decision-2 section 3's ordering rule ("queue the attach result
    /// first, register the attachment's queue second") is a
    /// calling-convention the owner of a stream (TASK-1.47) must follow by
    /// sequencing its own reply before its own `open_stream`; this type
    /// only makes that order possible, it does not enforce it.
    pub fn open_stream(&mut self, stream: u32) {
        self.open_streams.insert(stream);
    }

    pub fn close_stream(&mut self, stream: u32) {
        self.open_streams.remove(&stream);
    }

    /// Drains one decoded item, or `None` meaning "need more bytes": call
    /// [`Connection::receive`] again before calling this again.
    ///
    /// [`Incoming::Malformed`] is fatal (see its own doc): calling this
    /// again afterwards repeats it, rather than ever recovering.
    pub fn poll(&mut self) -> Option<Incoming> {
        let frame = match self.decoder.next_frame() {
            Ok(Some(frame)) => frame,
            Ok(None) => return None,
            Err(err) => return Some(Incoming::Malformed(err.to_string())),
        };

        if frame.kind == Kind::Hello {
            return Some(if frame.stream == CONTROL_STREAM {
                Incoming::Hello(frame.payload)
            } else {
                Incoming::Malformed(format!(
                    "a hello frame arrived on stream {}, not {CONTROL_STREAM}",
                    frame.stream
                ))
            });
        }

        if frame.stream == CONTROL_STREAM {
            return Some(match Control::from_payload(&frame.payload) {
                Ok(Control::Request { id, request }) => Incoming::Request { id, request },
                Ok(Control::Reply { id, response }) => Incoming::Reply { id, response },
                Ok(Control::Event { name, body }) => {
                    if self.description.event(&name).is_some() {
                        Incoming::Event { name, body }
                    } else {
                        Incoming::UnknownEvent { name, body }
                    }
                }
                Err(err) => Incoming::Malformed(err.to_string()),
            });
        }

        if !self.open_streams.contains(&frame.stream) {
            return Some(Incoming::UnknownStream {
                stream: frame.stream,
                kind: frame.kind,
            });
        }

        Some(match frame.kind {
            Kind::Data => Incoming::Data {
                stream: frame.stream,
                bytes: frame.payload,
            },
            Kind::Control => Incoming::StreamControl {
                stream: frame.stream,
                payload: frame.payload,
            },
            Kind::Hello => unreachable!("Kind::Hello is handled above, before the stream check"),
        })
    }

    // --- client-side output --------------------------------------------

    /// Builds the client's first frame. The bytes to write, nothing more.
    ///
    /// # Panics
    /// Never in practice: a hello is a handful of fields, far under the 8
    /// MiB frame cap.
    #[must_use]
    pub fn send_hello(client: &str, kind: ClientKind, label: Option<&str>) -> Vec<u8> {
        let hello = ClientHello::new(client, PROTOCOL_VERSION, kind, label.map(str::to_owned));
        let payload = serde_json::to_vec(&hello).expect("ClientHello always serializes to JSON");
        encode_frame(&Frame::hello(payload)).expect("a hello fits under the frame cap")
    }

    /// Like [`Connection::send_hello`], carrying a connecting CLI's own
    /// `STEG_SESSION`/`STEG_TAB`/`STEG_PANE` too (TASK-1.51, doc-2 section
    /// 4) - used only by `steg_sdk::local_socket::one_handshake_attempt`,
    /// the one real caller that has this context to give; every other
    /// caller of `send_hello` (the app, and every test that builds a hello
    /// by hand) has none and is unaffected by this addition.
    ///
    /// # Panics
    /// Never in practice: a hello is a handful of fields, far under the 8
    /// MiB frame cap.
    #[must_use]
    pub fn send_hello_with_context(
        client: &str,
        kind: ClientKind,
        label: Option<&str>,
        session: Option<&str>,
        tab: Option<&str>,
        pane: Option<&str>,
    ) -> Vec<u8> {
        let hello = ClientHello::with_context(
            client,
            PROTOCOL_VERSION,
            kind,
            label.map(str::to_owned),
            session.map(str::to_owned),
            tab.map(str::to_owned),
            pane.map(str::to_owned),
        );
        let payload = serde_json::to_vec(&hello).expect("ClientHello always serializes to JSON");
        encode_frame(&Frame::hello(payload)).expect("a hello fits under the frame cap")
    }

    /// Calls a method by name, validated against this connection's own
    /// `Description` before anything is encoded (AC #5: no method is
    /// hand-written - this is the one path every call takes, whether a
    /// generated CLI command or the app). Returns the id to match against
    /// the eventual [`Incoming::Reply`], and the bytes to write.
    ///
    /// # Errors
    /// The [`ApiError`] `description::validate` would give a server asked
    /// the same thing - caught here instead of making a round trip for it.
    ///
    /// # Panics
    /// Never in practice: encoding a validated method call stays far under
    /// the 8 MiB frame cap.
    pub fn call(
        &mut self,
        method: &str,
        params: Map<String, Value>,
    ) -> Result<(u64, Vec<u8>), ApiError> {
        let request = Request {
            method: method.to_owned(),
            params,
        };
        validate(&self.description, &request)?;
        let id = self.next_id;
        self.next_id += 1;
        let payload = Control::Request { id, request }
            .to_payload()
            .expect("Control always serializes to JSON");
        let bytes = encode_frame(&Frame::control(CONTROL_STREAM, payload))
            .expect("a validated method call fits under the frame cap");
        Ok((id, bytes))
    }

    /// Builds and encodes a call with **no validation at all** (TASK-1.119
    /// AC #5) - the one escape hatch `api.call` needs and nothing else in
    /// this crate should reach for. [`Connection::call`] always validates
    /// against this connection's own `Description` first, which is correct
    /// for every other method but wrong for `api.call` itself: its own
    /// description entry declares one parameter, `method`, while a real
    /// call carries the *named* method's own parameters flat alongside it
    /// (decision-1; `api.call`'s own doc comment, `steg-sdk`'s
    /// `description::methods`: "every other parameter given is that
    /// method's own, by its own declared names - nothing is nested under a
    /// second key") - `validate` would refuse that before it ever reached
    /// the wire, for the same reason the *server's* `dispatch::api::call`
    /// has to intercept `api.call` before its own generic `validate` runs
    /// (`crates/server/src/dispatch/api.rs`'s own doc, read directly: "a
    /// real call's own extra parameters... are not declared on `api.call`
    /// itself, which `validate` would refuse"). This is also exactly right
    /// for `api.call`'s documented purpose - reaching "a method a plugin
    /// adds before the CLI knows it" - which client-side `validate` cannot
    /// know about either, compiled-in description or not.
    ///
    /// Returns the id to match against the eventual [`Incoming::Reply`],
    /// and the bytes to write - the same shape [`Connection::call`] has.
    ///
    /// # Panics
    /// Never in practice: the same as [`Connection::call`].
    pub fn call_unvalidated(&mut self, method: &str, params: Map<String, Value>) -> (u64, Vec<u8>) {
        let request = Request {
            method: method.to_owned(),
            params,
        };
        let id = self.next_id;
        self.next_id += 1;
        let payload = Control::Request { id, request }
            .to_payload()
            .expect("Control always serializes to JSON");
        let bytes = encode_frame(&Frame::control(CONTROL_STREAM, payload))
            .expect("an unvalidated method call fits under the frame cap");
        (id, bytes)
    }

    /// Subscribes (`event.watch`, TASK-1.46): the same shape [`Connection::
    /// call`] already has - the id to match against the eventual
    /// [`Incoming::Reply`], and the bytes to write. That reply's own
    /// `Response::Ok` is the tree (`serde_json::from_value::<
    /// crate::TreeSnapshot>`); every [`Incoming::Event`] on this connection
    /// afterward, with no further request, is one of this subscription's
    /// own events (`crate::TreeEvent::parse`) - no id ever matches them,
    /// since an event carries none (decision-2 section 3).
    ///
    /// `target` names the session to watch (`None` for the current
    /// session's own default); `for_` narrows to this one event name only
    /// (`None` for every event — the description's own `for` is a single
    /// closed-set value, `ValueKind::Choice`, not a list); `all` watches
    /// every session on the host.
    ///
    /// # Errors
    /// The same as [`Connection::call`].
    ///
    /// # Panics
    /// Never in practice, the same as [`Connection::call`].
    pub fn watch(
        &mut self,
        target: Option<&str>,
        for_: Option<&str>,
        all: bool,
    ) -> Result<(u64, Vec<u8>), ApiError> {
        let mut params = Map::new();
        if let Some(target) = target {
            params.insert("target".to_owned(), Value::String(target.to_owned()));
        }
        if let Some(name) = for_ {
            params.insert("for".to_owned(), Value::String(name.to_owned()));
        }
        if all {
            params.insert("all".to_owned(), Value::Bool(true));
        }
        self.call("event.watch", params)
    }

    /// Attaches to a pane's screen (`pane.attach`, TASK-1.47): the same
    /// shape [`Connection::call`] already has - the id to match against
    /// the eventual [`Incoming::Reply`], and the bytes to write. That
    /// reply's own `Response::Ok` is `PaneAttached` (`serde_json::
    /// from_value::<crate::PaneAttached>`) - the caller reads its own
    /// `stream` field and calls [`Connection::open_stream`] with it
    /// *after* that reply is in hand, never before (decision-2 section
    /// 3's ordering rule, the client's own half: a stream opened ahead of
    /// the reply that names it could accept a frame for an id the server
    /// never actually used this way). Every [`Incoming::StreamControl`]
    /// on that stream afterward, with no further request, is one of this
    /// attachment's own `ScreenUpdate`s - no id ever matches them, the
    /// same reason an event carries none.
    ///
    /// `pane` names the target (`None` for the current pane's own
    /// default, the same convention every other target parameter in this
    /// API already follows).
    ///
    /// # Errors
    /// The same as [`Connection::call`].
    ///
    /// # Panics
    /// Never in practice, the same as [`Connection::call`].
    pub fn attach(&mut self, pane: Option<&str>) -> Result<(u64, Vec<u8>), ApiError> {
        let mut params = Map::new();
        if let Some(pane) = pane {
            params.insert("target".to_owned(), Value::String(pane.to_owned()));
        }
        self.call("pane.attach", params)
    }

    /// Ends an attachment (`pane.detach`, TASK-1.47): the same shape
    /// [`Connection::call`] already has. `pane` names the target, the same
    /// convention [`Connection::attach`] uses - not the stream id, which
    /// this method's own caller already knows locally and closes with
    /// [`Connection::close_stream`] once the matching reply arrives.
    ///
    /// # Errors
    /// The same as [`Connection::call`].
    ///
    /// # Panics
    /// Never in practice, the same as [`Connection::call`].
    pub fn detach(&mut self, pane: Option<&str>) -> Result<(u64, Vec<u8>), ApiError> {
        let mut params = Map::new();
        if let Some(pane) = pane {
            params.insert("target".to_owned(), Value::String(pane.to_owned()));
        }
        self.call("pane.detach", params)
    }

    /// Declares the caller's own size for a tab (`tab.declare-size`,
    /// TASK-1.114): the same shape [`Connection::call`] already has. `tab`
    /// names the target, the same convention [`Connection::attach`] uses;
    /// `columns`/`rows` are the declared size, in whole cells - the
    /// terminal's actual size follows doc-15 R91/decision-6 (the latest
    /// client wins), reported back on every attachment's own stream as
    /// part of its `ScreenUpdate`, not in this call's own reply
    /// (`Returns::Nothing`).
    ///
    /// # Errors
    /// The same as [`Connection::call`].
    ///
    /// # Panics
    /// Never in practice, the same as [`Connection::call`].
    pub fn declare_size(
        &mut self,
        tab: Option<&str>,
        columns: u16,
        rows: u16,
    ) -> Result<(u64, Vec<u8>), ApiError> {
        let mut params = Map::new();
        if let Some(tab) = tab {
            params.insert("target".to_owned(), Value::String(tab.to_owned()));
        }
        params.insert("columns".to_owned(), Value::Number(columns.into()));
        params.insert("rows".to_owned(), Value::Number(rows.into()));
        self.call("tab.declare-size", params)
    }

    /// Declares the caller's own size for a pane (`pane.declare-size`,
    /// `a-window-to-work-in` task 28): the same shape as [`Connection::
    /// declare_size`], a pane as the target rather than a tab. Independent
    /// of any size declared for the pane's own tab, and of its siblings -
    /// needs no tab-wide size to exist first (task 28's own design: "a
    /// pane's own declared size does not need a whole to exist").
    ///
    /// # Errors
    /// The same as [`Connection::call`].
    ///
    /// # Panics
    /// Never in practice, the same as [`Connection::call`].
    pub fn declare_pane_size(
        &mut self,
        pane: Option<&str>,
        columns: u16,
        rows: u16,
    ) -> Result<(u64, Vec<u8>), ApiError> {
        let mut params = Map::new();
        if let Some(pane) = pane {
            params.insert("target".to_owned(), Value::String(pane.to_owned()));
        }
        params.insert("columns".to_owned(), Value::Number(columns.into()));
        params.insert("rows".to_owned(), Value::Number(rows.into()));
        self.call("pane.declare-size", params)
    }

    // --- server-side output ---------------------------------------------

    /// Reads the client's first frame and answers it: `Accept` with the
    /// bytes of a `ServerHello`, or `Refuse` with the bytes of a `Refused`
    /// naming both versions (R39). `client_id` is minted by the caller
    /// through the kernel (`Ids::next_client`, TASK-1.42) before this is
    /// called - this type never mints one itself, since deciding the next
    /// id is the kernel's behaviour, not a shape (`ids.rs`'s own doc).
    /// `build` is what the hello says the server is, [`BUILD`][crate::BUILD]
    /// for a real one.
    ///
    /// # Panics
    /// Never in practice: a `ServerHello`/`Refused` stays far under the 8
    /// MiB frame cap.
    #[must_use]
    pub fn accept_or_refuse(
        payload: &[u8],
        server_name: &str,
        api: &str,
        client_id: ClientId,
        build: Option<&BuildIdentity>,
    ) -> (Handshake, Vec<u8>) {
        let handshake = check_hello(payload, PROTOCOL_VERSION);
        let hello_payload = match &handshake {
            Handshake::Accept { .. } => serde_json::to_vec(&ServerHello {
                steg: STEG_MAGIC.to_owned(),
                protocol: PROTOCOL_VERSION,
                server: server_name.to_owned(),
                api: api.to_owned(),
                client: client_id,
                build: build.cloned(),
            })
            .expect("ServerHello always serializes to JSON"),
            Handshake::Refuse(refusal) => {
                serde_json::to_vec(&refusal.to_wire()).expect("Refused always serializes to JSON")
            }
        };
        let bytes = encode_frame(&Frame::hello(hello_payload))
            .expect("a hello or refusal fits under the frame cap");
        (handshake, bytes)
    }

    /// Refuses a first frame that was never a hello, so that [`check_hello`]
    /// had no payload to decide on: a malformed-hello refusal naming this
    /// server's version. R39's "both versions" has no client version to name
    /// here.
    ///
    /// # Panics
    /// Never in practice: a refusal stays far under the 8 MiB frame cap,
    /// unless `reason` is pathologically large.
    #[must_use]
    pub fn refuse_malformed(reason: String) -> Vec<u8> {
        let refusal = Refusal::Malformed {
            client: None,
            reason,
            server: PROTOCOL_VERSION,
        };
        let payload =
            serde_json::to_vec(&refusal.to_wire()).expect("Refused always serializes to JSON");
        encode_frame(&Frame::hello(payload)).expect("a refusal fits under the frame cap")
    }

    /// Frames a screen update already encoded as `payload` for an
    /// attachment's stream. The payload is the caller's, since the server
    /// splits a large update into several.
    ///
    /// # Errors
    /// [`FrameError::TooLarge`] when `payload` is over the frame cap.
    pub fn stream_control(stream: u32, payload: Vec<u8>) -> Result<Vec<u8>, FrameError> {
        encode_frame(&Frame::control(stream, payload))
    }

    /// Builds the last update of an attachment's stream,
    /// [`ScreenUpdate::Ended`].
    ///
    /// # Panics
    /// Never in practice: the update is a few bytes.
    #[must_use]
    pub fn stream_ended(stream: u32, reason: EndReason) -> Vec<u8> {
        let payload = serde_json::to_vec(&ScreenUpdate::Ended { reason })
            .expect("ScreenUpdate always serializes to JSON");
        Self::stream_control(stream, payload).expect("an Ended update fits under the frame cap")
    }

    /// Answers a request, matched by id, with its result or its error
    /// (AC #5).
    ///
    /// A result too large for one frame is answered with
    /// [`ErrorCode::EngineFailed`] and a message that says so: a pane's
    /// whole scrollback can be that large (`pane.capture`), and the caller
    /// is owed an answer either way.
    ///
    /// # Panics
    /// Never in practice: only an error's own message over the frame cap
    /// would.
    #[must_use]
    pub fn reply(id: u64, response: Response) -> Vec<u8> {
        let payload = Control::Reply { id, response }
            .to_payload()
            .expect("Control always serializes to JSON");
        encode_frame(&Frame::control(CONTROL_STREAM, payload)).unwrap_or_else(|_| {
            let refusal = ApiError::new(
                ErrorCode::EngineFailed,
                "the answer is too large to send in one reply; ask for less",
            );
            let payload = Control::Reply {
                id,
                response: Response::Error(refusal),
            }
            .to_payload()
            .expect("Control always serializes to JSON");
            encode_frame(&Frame::control(CONTROL_STREAM, payload))
                .expect("a short error fits under the frame cap")
        })
    }

    /// Emits an event on stream 0. Carries no id, so a long-lived
    /// subscription never blocks a request on the same connection
    /// (decision-2 section 3).
    ///
    /// # Panics
    /// Never in practice: an event stays far under the 8 MiB frame cap,
    /// except a pathologically large body, which is this call's caller's
    /// to avoid - the same cap `send_data` enforces explicitly, below.
    #[must_use]
    pub fn emit_event(name: &str, body: Value) -> Vec<u8> {
        Self::try_emit_event(name, body).expect("an event fits under the frame cap")
    }

    /// [`Connection::emit_event`], giving nothing for an event that does not fit in one frame.
    /// The size is judged as encoded, because JSON writes a control character as six bytes.
    ///
    /// # Panics
    /// Never in practice: serialising a name and a JSON value does not fail.
    #[must_use]
    pub fn try_emit_event(name: &str, body: Value) -> Option<Vec<u8>> {
        let payload = Control::Event {
            name: name.to_owned(),
            body,
        }
        .to_payload()
        .expect("Control always serializes to JSON");
        encode_frame(&Frame::control(CONTROL_STREAM, payload)).ok()
    }

    // --- both ends --------------------------------------------------------

    /// Sends opaque bytes on an attachment's stream - pane input in M1.
    ///
    /// # Errors
    /// A [`FrameError::Malformed`] when `stream` was never opened on this
    /// connection, or [`FrameError::TooLarge`] when `bytes` is over the
    /// frame cap - both refused before anything is encoded.
    pub fn send_data(&self, stream: u32, bytes: &[u8]) -> Result<Vec<u8>, FrameError> {
        if !self.open_streams.contains(&stream) {
            return Err(FrameError::Malformed(format!(
                "stream {stream} was never opened on this connection"
            )));
        }
        encode_frame(&Frame::data(stream, bytes.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Connection, EndReason, Incoming, Kind, Role, ScreenUpdate};
    use crate::description::{
        Description, Event, Follows, Method, MethodName, Param, Response, Returns,
        Role as ParamRole, ValueKind, Version,
    };
    use crate::wire::{MAX_PAYLOAD, parse_server_hello};

    /// This crate's `tests/connection.rs` integration test covers the
    /// full client/server handshake-and-call round trip (AC #2, #4, #5)
    /// end to end; these unit tests cover the smaller per-case decisions
    /// `poll` makes that do not need two `Connection`s shuttling bytes at
    /// once.
    fn description_with_one_method_and_one_event() -> Description {
        Description {
            api_version: Version { major: 1, minor: 0 },
            methods: Vec::new(),
            events: vec![Event {
                name: "pane.closed".into(),
                summary: String::new(),
                fields: Vec::new(),
                since: Version { major: 1, minor: 0 },
            }],
            errors: Vec::new(),
        }
    }

    /// A description with one method shaped like `api.call` itself: one
    /// declared parameter, `method`.
    fn description_with_an_api_call_shaped_method() -> Description {
        Description {
            api_version: Version { major: 1, minor: 0 },
            methods: vec![Method {
                name: MethodName {
                    noun: "api".into(),
                    verb: "call".into(),
                },
                summary: String::new(),
                details: String::new(),
                params: vec![Param {
                    name: "method".into(),
                    role: ParamRole::Target,
                    value: ValueKind::Text,
                    required: true,
                    summary: String::new(),
                    off_summary: None,
                }],
                returns: Returns::Text,
                follows: Follows::Nothing,
                errors: Vec::new(),
                since: Version { major: 1, minor: 0 },
            }],
            events: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// TASK-1.119 AC #5's own proof that `call_unvalidated` really does
    /// skip `validate`, not merely that the CLI happens to work: the same
    /// extra key that makes `call` refuse before it ever reaches the wire
    /// is accepted here and actually encoded, decodable back into a
    /// `Request` carrying both keys untouched.
    #[test]
    fn call_unvalidated_sends_keys_the_descriptions_own_method_does_not_declare() {
        let mut client =
            Connection::new(Role::Client, description_with_an_api_call_shaped_method());
        let mut params = serde_json::Map::new();
        params.insert("method".into(), json!("pane.split"));
        params.insert("direction".into(), json!("right")); // pane.split's own, not api.call's

        // The refusal half, proving the problem this method exists to
        // route around: `call` with the identical params is refused
        // before anything is encoded.
        match client.call("api.call", params.clone()) {
            Err(err) => assert_eq!(err.code, crate::description::ErrorCode::BadRequest),
            Ok(_) => panic!("call should have refused a key api.call does not declare"),
        }

        // `call_unvalidated` encodes the same request anyway.
        let (id, bytes) = client.call_unvalidated("api.call", params);
        let mut server =
            Connection::new(Role::Server, description_with_an_api_call_shaped_method());
        server.receive(&bytes);
        let Some(Incoming::Request {
            id: server_side_id,
            request,
        }) = server.poll()
        else {
            panic!("expected a request");
        };
        assert_eq!(server_side_id, id);
        assert_eq!(request.method, "api.call");
        assert_eq!(request.params.get("method"), Some(&json!("pane.split")));
        assert_eq!(request.params.get("direction"), Some(&json!("right")));
    }

    #[test]
    fn an_event_the_description_declares_arrives_as_a_known_event() {
        let mut connection =
            Connection::new(Role::Client, description_with_one_method_and_one_event());
        let bytes = Connection::emit_event("pane.closed", json!({"pane": "00000001"}));
        connection.receive(&bytes);
        assert!(matches!(connection.poll(), Some(Incoming::Event { .. })));
    }

    #[test]
    fn an_event_the_description_does_not_declare_arrives_as_unknown() {
        let mut connection =
            Connection::new(Role::Client, description_with_one_method_and_one_event());
        let bytes = Connection::emit_event("made.up", json!({}));
        connection.receive(&bytes);
        assert!(matches!(
            connection.poll(),
            Some(Incoming::UnknownEvent { .. })
        ));
    }

    /// decision-2 section 3's own invariant, from the other side: a frame
    /// for a stream this connection never opened is surfaced, not
    /// silently dropped or silently accepted.
    #[test]
    fn data_on_an_unregistered_stream_is_surfaced_as_unknown_stream() {
        use super::super::frame::{Frame, encode_frame};

        let mut connection =
            Connection::new(Role::Server, description_with_one_method_and_one_event());
        let bytes = encode_frame(&Frame::data(9, b"typed while attached".to_vec())).unwrap();
        connection.receive(&bytes);
        assert!(matches!(
            connection.poll(),
            Some(Incoming::UnknownStream {
                stream: 9,
                kind: Kind::Data
            })
        ));
    }

    #[test]
    fn data_on_a_registered_stream_arrives_as_data() {
        use super::super::frame::{Frame, encode_frame};

        let mut connection =
            Connection::new(Role::Server, description_with_one_method_and_one_event());
        connection.open_stream(9);
        let bytes = encode_frame(&Frame::data(9, b"hello".to_vec())).unwrap();
        connection.receive(&bytes);
        assert!(matches!(
            connection.poll(),
            Some(Incoming::Data { stream: 9, .. })
        ));
    }

    #[test]
    fn a_control_frame_on_a_registered_non_zero_stream_arrives_as_stream_control() {
        use super::super::frame::{Frame, encode_frame};

        let mut connection =
            Connection::new(Role::Client, description_with_one_method_and_one_event());
        connection.open_stream(4);
        let bytes = encode_frame(&Frame::control(4, b"{\"seq\":1}".to_vec())).unwrap();
        connection.receive(&bytes);
        assert!(matches!(
            connection.poll(),
            Some(Incoming::StreamControl { stream: 4, .. })
        ));
    }

    #[test]
    fn send_data_refuses_an_unregistered_stream() {
        let connection = Connection::new(Role::Client, description_with_one_method_and_one_event());
        assert!(connection.send_data(2, b"hi").is_err());
    }

    #[test]
    fn a_refused_first_frame_reads_back_as_a_refusal_naming_the_server_version() {
        let mut client = Connection::new(Role::Client, description_with_one_method_and_one_event());
        client.receive(&Connection::refuse_malformed("not a hello".into()));
        let payload = client
            .poll()
            .and_then(Incoming::into_hello)
            .expect("a hello");
        let message = parse_server_hello(&payload).expect_err("a refusal");
        assert!(message.contains("not a hello"), "{message}");
    }

    #[test]
    fn an_ended_stream_update_arrives_on_its_own_stream() {
        let mut client = Connection::new(Role::Client, description_with_one_method_and_one_event());
        client.open_stream(3);
        client.receive(&Connection::stream_ended(3, EndReason::Closed));
        let Some(Incoming::StreamControl { stream: 3, payload }) = client.poll() else {
            panic!("expected a stream update");
        };
        assert_eq!(
            serde_json::from_slice::<ScreenUpdate>(&payload).expect("a screen update"),
            ScreenUpdate::Ended {
                reason: EndReason::Closed
            }
        );
    }

    #[test]
    fn only_the_reply_to_the_call_asked_about_is_taken() {
        let mut client = Connection::new(Role::Client, description_with_one_method_and_one_event());
        let reply = Connection::reply(2, Response::Ok(json!(null)));
        client.receive(&reply);
        client.receive(&reply);
        assert!(client.poll().expect("a reply").into_reply_to(1).is_none());
        assert!(client.poll().expect("a reply").into_reply_to(2).is_some());
    }

    #[test]
    fn poll_returns_none_when_more_bytes_are_needed() {
        let mut connection =
            Connection::new(Role::Client, description_with_one_method_and_one_event());
        connection.receive(&[0, 0, 0]); // less than a 4-byte length prefix
        assert!(connection.poll().is_none());
    }

    #[test]
    fn try_emit_event_gives_the_same_frame_as_emit_event_for_one_that_fits() {
        let body = json!({"pane": "00000001", "text": "hello"});
        assert_eq!(
            Connection::try_emit_event("pane.copied", body.clone()),
            Some(Connection::emit_event("pane.copied", body))
        );
    }

    #[test]
    fn try_emit_event_gives_nothing_for_an_event_too_large_for_a_frame() {
        let body = json!({"pane": "00000001", "text": "a".repeat(MAX_PAYLOAD)});
        assert_eq!(Connection::try_emit_event("pane.copied", body), None);
    }

    #[test]
    fn try_emit_event_frames_a_mebibyte_of_control_characters() {
        let text = "\u{1}".repeat(1024 * 1024);
        let body = json!({"pane": "00000001", "text": text});
        let frame = Connection::try_emit_event("pane.copied", body).expect("it fits");
        assert!(frame.len() > 6 * 1024 * 1024);
    }
}
