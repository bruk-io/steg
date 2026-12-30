//! The handshake, and the version rule (R39).
//!
//! The one thing frozen for every future version: the first frame of a
//! connection is a length-prefixed frame (`frame.rs`'s header) whose payload
//! is UTF-8 JSON holding `steg` and `protocol`. Unknown keys are ignored, so
//! a later version may add to it - which is exactly how doc-14's `kind`,
//! `label` and `client` fields, not in decision-2 section 7's original
//! hello, are added here without breaking that rule. Both ends read those two
//! and refuse on the version before reading the rest, which another version
//! may have shaped differently.
//!
//! Ported from `spikes/task-1.2-wire-protocol/probe-wire/src/hello.rs`.
//! `check_hello` was already sans-I/O there; `shake_hands`'s async round
//! trip is dropped - half A has no transport to round-trip over, driving
//! the handshake over whatever transport a consumer supplies is
//! `wire::connection`'s job.

use serde::{Deserialize, Serialize};

use crate::build_info::BuildIdentity;
use crate::client_kind::ClientKind;
use crate::description::{Version, description};
use crate::ids::ClientId;

/// The version of everything in this crate: the framing, the control
/// envelope and the terminal data representation. They ship in one binary
/// (R61) and a mismatch is not partly recoverable, so they carry one
/// number. The API's own version lives in the self-description (TASK-1.43).
pub const PROTOCOL_VERSION: u32 = 1;

/// Present so that a connection to something that is not steg fails as a
/// refusal with a reason, not as a confusing JSON error.
pub const STEG_MAGIC: &str = "steg";

/// The client's first frame. `steg` and `protocol` are required and are the
/// only two decision-2 section 7 freezes; `kind` and `label` are doc-14's
/// addition, and `session`/`tab`/`pane` are TASK-1.51's (doc-2 section 4's
/// `STEG_SESSION`/`STEG_TAB`/`STEG_PANE`, carried back by a CLI run inside a
/// pane so the server can build a per-connection default target instead of
/// having none at all - `None` here when the connecting process has no such
/// context, exactly as it is outside a pane today) - each addition allowed
/// because unknown keys are ignored by any version that does not know them
/// yet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientHello {
    pub steg: String,
    pub protocol: u32,
    pub client: String,
    pub kind: ClientKind,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub session: Option<String>,
    #[serde(default)]
    pub tab: Option<String>,
    #[serde(default)]
    pub pane: Option<String>,
}

impl ClientHello {
    #[must_use]
    pub fn new(client: &str, protocol: u32, kind: ClientKind, label: Option<String>) -> Self {
        Self {
            steg: STEG_MAGIC.to_owned(),
            protocol,
            client: client.to_owned(),
            kind,
            label,
            session: None,
            tab: None,
            pane: None,
        }
    }

    /// Like [`ClientHello::new`], carrying a connecting CLI's own
    /// `STEG_SESSION`/`STEG_TAB`/`STEG_PANE` too (TASK-1.51) - a separate
    /// constructor rather than three more parameters on `new` itself, so
    /// every one of `new`'s own existing callers (there are many, across
    /// `app`/`server`/`steg`) stays unchanged; only
    /// [`Connection::send_hello_with_context`][crate::wire::Connection::send_hello_with_context]
    /// calls this one.
    #[must_use]
    pub fn with_context(
        client: &str,
        protocol: u32,
        kind: ClientKind,
        label: Option<String>,
        session: Option<String>,
        tab: Option<String>,
        pane: Option<String>,
    ) -> Self {
        Self {
            steg: STEG_MAGIC.to_owned(),
            protocol,
            client: client.to_owned(),
            kind,
            label,
            session,
            tab,
            pane,
        }
    }
}

/// The server's answer when the two can work together.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerHello {
    pub steg: String,
    pub protocol: u32,
    pub server: String,
    /// The API description's own version (TASK-1.43), carried here so a
    /// client can be newer in methods without a framing mismatch.
    pub api: String,
    /// The identifier the server has given this connection (doc-14
    /// "Clients"), minted by the caller through the kernel before
    /// `Connection::accept_or_refuse` is called - never minted here.
    pub client: ClientId,
    /// Which build the server is. `None` from a server that predates the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<BuildIdentity>,
}

/// The server's answer when they cannot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Refused {
    pub steg: String,
    pub error: String,
    pub client_protocol: Option<u32>,
    pub server_protocol: u32,
    pub message: String,
}

/// Why a handshake was refused. One variant per thing the client can tell
/// apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Both versions are known and they differ (R39).
    Mismatch { client: u32, server: u32 },
    /// The first frame was not a hello that could be read. `client` is its
    /// version, when that much was.
    Malformed {
        reason: String,
        client: Option<u32>,
        server: u32,
    },
}

impl Refusal {
    #[must_use]
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::Mismatch { .. } => "protocol-mismatch",
            Self::Malformed { .. } => "malformed-hello",
        }
    }

    /// The message a person reads. R39 requires both versions to be named,
    /// so both are in the text of every variant, including the malformed
    /// one, where the client's is unknown.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Mismatch { client, server } => format!(
                "steg protocol mismatch: the client speaks version {client} and this server speaks version {server}"
            ),
            Self::Malformed {
                reason,
                client,
                server,
            } => {
                let client = client.map_or_else(|| "unknown".into(), |version| version.to_string());
                format!(
                    "steg could not read the client's hello ({reason}); this server speaks protocol version {server} and the client's version is {client}"
                )
            }
        }
    }

    #[must_use]
    pub fn to_wire(&self) -> Refused {
        let (client_protocol, server_protocol) = match self {
            Self::Mismatch { client, server } => (Some(*client), *server),
            Self::Malformed { client, server, .. } => (*client, *server),
        };
        Refused {
            steg: STEG_MAGIC.to_owned(),
            error: self.error_code().to_owned(),
            client_protocol,
            server_protocol,
            message: self.message(),
        }
    }
}

/// What the server does with a first frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handshake {
    Accept {
        client: String,
        protocol: u32,
        kind: ClientKind,
        label: Option<String>,
        /// `STEG_SESSION`/`STEG_TAB`/`STEG_PANE`, carried from the client's
        /// own `ClientHello` (TASK-1.51) - `None` for a connection with no
        /// such context, which is every client but a CLI run inside a pane.
        session: Option<String>,
        tab: Option<String>,
        pane: Option<String>,
    },
    Refuse(Refusal),
}

/// The two keys frozen for every version (decision-2 section 7): all of a
/// client's hello that is read before the versions are known to match.
#[derive(Deserialize)]
struct Preamble {
    steg: String,
    protocol: u32,
}

/// The whole version decision, as a function of the bytes: no I/O, so it is
/// proved directly by this module's own tests (`.claude/rules/rust.md`,
/// core and shell).
#[must_use]
pub fn check_hello(payload: &[u8], server_protocol: u32) -> Handshake {
    let malformed = |reason: String, client: Option<u32>| {
        Handshake::Refuse(Refusal::Malformed {
            reason,
            client,
            server: server_protocol,
        })
    };
    let preamble: Preamble = match serde_json::from_slice(payload) {
        Ok(preamble) => preamble,
        Err(err) => return malformed(format!("{err}"), None),
    };
    if preamble.steg != STEG_MAGIC {
        return malformed(
            format!("the magic is {:?}, not {STEG_MAGIC:?}", preamble.steg),
            None,
        );
    }
    if preamble.protocol != server_protocol {
        return Handshake::Refuse(Refusal::Mismatch {
            client: preamble.protocol,
            server: server_protocol,
        });
    }
    match serde_json::from_slice::<ClientHello>(payload) {
        Ok(hello) => Handshake::Accept {
            client: hello.client,
            protocol: hello.protocol,
            kind: hello.kind,
            label: hello.label,
            session: hello.session,
            tab: hello.tab,
            pane: hello.pane,
        },
        Err(err) => malformed(format!("{err}"), Some(preamble.protocol)),
    }
}

/// What a client reads of the server's answer once it is not another
/// version's hello: enough to tell a refusal from an acceptance. A refusal
/// carries no `protocol`.
#[derive(Deserialize)]
struct Answer {
    api: Option<String>,
    error: Option<String>,
    message: Option<String>,
}

/// The frozen keys of a server's answer: a [`Preamble`], except that a
/// refusal has no `protocol`.
#[derive(Deserialize)]
struct ServerPreamble {
    steg: String,
    protocol: Option<u32>,
}

/// Reads the server's answer to a hello: the accepted `ServerHello`, or a
/// message naming both versions (R39). The client-side counterpart to
/// [`check_hello`] - both are pure functions over bytes, no transport.
///
/// The server is refused when its protocol version differs from this
/// build's, or the major part of its API version does (decision-1).
///
/// # Errors
/// The server's own refusal message, the version mismatch, or a description
/// of why the payload could not be read.
pub fn parse_server_hello(payload: &[u8]) -> Result<ServerHello, String> {
    let unreadable = |reason: String| format!("the server's hello could not be read: {reason}");
    let preamble: ServerPreamble =
        serde_json::from_slice(payload).map_err(|err| unreadable(err.to_string()))?;
    if preamble.steg != STEG_MAGIC {
        return Err(unreadable(format!(
            "the magic is {:?}, not {STEG_MAGIC:?}",
            preamble.steg
        )));
    }
    if let Some(server) = preamble.protocol
        && server != PROTOCOL_VERSION
    {
        return Err(Refusal::Mismatch {
            client: PROTOCOL_VERSION,
            server,
        }
        .message());
    }
    let answer: Answer =
        serde_json::from_slice(payload).map_err(|err| unreadable(err.to_string()))?;
    if let (Some(_), Some(message)) = (answer.error, answer.message) {
        return Err(message);
    }
    if let Some(api) = answer.api {
        check_api(description().api_version, &api)?;
    }
    serde_json::from_slice(payload).map_err(|err| unreadable(err.to_string()))
}

/// Whether a server speaking the API version `server`, as its hello words it,
/// can work with this client: the major parts must match (decision-1).
fn check_api(client: Version, server: &str) -> Result<(), String> {
    let major = server.split('.').next().and_then(|part| part.parse().ok());
    if major == Some(client.major) {
        Ok(())
    } else {
        Err(format!(
            "steg API mismatch: the client speaks version {}.{} and this server speaks version {server}",
            client.major, client.minor
        ))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ClientHello, ClientKind, Handshake, Refusal, check_hello};

    #[test]
    fn a_matching_version_is_accepted() {
        let hello = ClientHello::new("steg-cli/0.1.0", 1, ClientKind::Cli, None);
        let payload = serde_json::to_vec(&hello).unwrap();
        assert_eq!(
            check_hello(&payload, 1),
            Handshake::Accept {
                client: "steg-cli/0.1.0".into(),
                protocol: 1,
                kind: ClientKind::Cli,
                label: None,
                session: None,
                tab: None,
                pane: None,
            }
        );
    }

    #[test]
    fn a_client_newer_than_the_server_is_refused_naming_both_versions() {
        let hello = ClientHello::new("c", 2, ClientKind::App, None);
        let payload = serde_json::to_vec(&hello).unwrap();
        let Handshake::Refuse(refusal) = check_hello(&payload, 1) else {
            panic!("expected a refusal");
        };
        assert_eq!(
            refusal,
            Refusal::Mismatch {
                client: 2,
                server: 1
            }
        );
        assert!(refusal.message().contains('2'));
        assert!(refusal.message().contains('1'));
    }

    #[test]
    fn a_server_newer_than_the_client_is_refused_naming_both_versions() {
        let hello = ClientHello::new("c", 1, ClientKind::App, None);
        let payload = serde_json::to_vec(&hello).unwrap();
        let Handshake::Refuse(refusal) = check_hello(&payload, 5) else {
            panic!("expected a refusal");
        };
        assert_eq!(
            refusal,
            Refusal::Mismatch {
                client: 1,
                server: 5
            }
        );
    }

    #[test]
    fn a_wrong_magic_is_malformed_naming_the_server_version() {
        let payload = serde_json::to_vec(
            &json!({"steg": "nope", "protocol": 1, "client": "c", "kind": "cli"}),
        )
        .unwrap();
        let Handshake::Refuse(refusal) = check_hello(&payload, 1) else {
            panic!("expected a refusal");
        };
        assert_eq!(refusal.error_code(), "malformed-hello");
        assert!(refusal.message().contains('1'));
    }

    #[test]
    fn a_missing_required_field_is_malformed() {
        let payload = serde_json::to_vec(&json!({"steg": "steg"})).unwrap();
        let Handshake::Refuse(refusal) = check_hello(&payload, 1) else {
            panic!("expected a refusal");
        };
        assert_eq!(refusal.error_code(), "malformed-hello");
    }

    #[test]
    fn a_first_frame_that_is_not_json_is_malformed() {
        let Handshake::Refuse(refusal) = check_hello(b"not json", 1) else {
            panic!("expected a refusal");
        };
        assert_eq!(refusal.error_code(), "malformed-hello");
    }

    /// Another version's hello may not be shaped like this one's: no
    /// `client`, or a kind this build has never heard of.
    #[test]
    fn another_version_is_refused_on_the_version_whatever_else_it_holds() {
        for hello in [
            json!({"steg": "steg", "protocol": 2}),
            json!({"steg": "steg", "protocol": 2, "client": "c", "kind": "robot"}),
            json!({"steg": "steg", "protocol": 2, "client": 7}),
        ] {
            let payload = serde_json::to_vec(&hello).unwrap();
            assert_eq!(
                check_hello(&payload, 1),
                Handshake::Refuse(Refusal::Mismatch {
                    client: 2,
                    server: 1
                }),
                "{hello}"
            );
        }
    }

    #[test]
    fn a_matching_version_with_an_unreadable_rest_names_the_version_it_read() {
        let payload = serde_json::to_vec(&json!({"steg": "steg", "protocol": 1})).unwrap();
        let Handshake::Refuse(refusal) = check_hello(&payload, 1) else {
            panic!("expected a refusal");
        };
        assert_eq!(refusal.to_wire().client_protocol, Some(1));
        assert!(refusal.message().ends_with("the client's version is 1"));
    }

    #[test]
    fn a_server_of_another_protocol_version_is_refused_naming_both() {
        for hello in [
            json!({"steg": "steg", "protocol": 9}),
            json!({"steg": "steg", "protocol": 9, "api": "1.0", "client": "not an id"}),
            json!({"steg": "steg", "protocol": 9, "api": {"major": 2, "minor": 0}}),
            json!({"steg": "steg", "protocol": 9, "error": {"code": 1}, "message": {}}),
        ] {
            let payload = serde_json::to_vec(&hello).unwrap();
            let err = super::parse_server_hello(&payload).unwrap_err();
            assert_eq!(
                err,
                "steg protocol mismatch: the client speaks version 1 and this server speaks version 9"
            );
        }
    }

    #[test]
    fn a_server_with_another_api_major_is_refused_naming_both() {
        let payload = serde_json::to_vec(&json!({
            "steg": "steg",
            "protocol": 1,
            "server": "steg/9.0.0",
            "api": "2.0",
            "client": crate::ids::ClientId::from_raw(1),
        }))
        .unwrap();
        let err = super::parse_server_hello(&payload).unwrap_err();
        let ours = crate::description::description().api_version;
        assert_eq!(
            err,
            format!(
                "steg API mismatch: the client speaks version {}.{} and this server speaks version 2.0",
                ours.major, ours.minor
            )
        );
    }

    #[test]
    fn only_the_api_major_has_to_match() {
        let client = crate::description::Version { major: 1, minor: 1 };
        assert!(super::check_api(client, "1.0").is_ok());
        assert!(super::check_api(client, "1.7").is_ok());
        assert!(super::check_api(client, "0.1.0").is_err());
        assert!(super::check_api(client, "").is_err());
    }

    /// Forward compatibility in action: a field this version has never
    /// heard of is ignored, not refused.
    #[test]
    fn an_unknown_field_is_ignored() {
        let payload = serde_json::to_vec(&json!({
            "steg": "steg",
            "protocol": 1,
            "client": "c",
            "kind": "cli",
            "something_future_versions_added": 42,
        }))
        .unwrap();
        assert!(matches!(check_hello(&payload, 1), Handshake::Accept { .. }));
    }

    #[test]
    fn parse_server_hello_reads_an_accepted_hello() {
        let hello = super::ServerHello {
            steg: super::STEG_MAGIC.to_owned(),
            protocol: 1,
            server: "steg/0.1.0".into(),
            api: "1.0".into(),
            client: crate::ids::ClientId::from_raw(1),
            build: Some(crate::build_info::BUILD),
        };
        let payload = serde_json::to_vec(&hello).unwrap();
        let parsed = super::parse_server_hello(&payload).unwrap();
        assert_eq!(parsed.client, crate::ids::ClientId::from_raw(1));
        assert_eq!(parsed.build, Some(crate::build_info::BUILD));
    }

    #[test]
    fn a_server_hello_with_no_build_decodes() {
        let payload = serde_json::to_vec(&json!({
            "steg": "steg",
            "protocol": 1,
            "server": "steg/0.1.0",
            "api": "1.0",
            "client": crate::ids::ClientId::from_raw(1),
        }))
        .unwrap();
        assert_eq!(super::parse_server_hello(&payload).unwrap().build, None);
    }

    #[test]
    fn parse_server_hello_surfaces_a_refusals_message() {
        let hello = super::ClientHello::new("c", 99, ClientKind::Cli, None);
        let payload = serde_json::to_vec(&hello).unwrap();
        let Handshake::Refuse(refusal) = check_hello(&payload, 1) else {
            panic!("expected a refusal");
        };
        let refused_payload = serde_json::to_vec(&refusal.to_wire()).unwrap();
        let err = super::parse_server_hello(&refused_payload).unwrap_err();
        assert!(err.contains('1'));
        assert!(err.contains("99"));
    }

    #[test]
    fn kind_and_label_round_trip_through_the_hello() {
        let hello = ClientHello::new("c", 1, ClientKind::Plugin, Some("agent".into()));
        let payload = serde_json::to_vec(&hello).unwrap();
        assert_eq!(
            check_hello(&payload, 1),
            Handshake::Accept {
                client: "c".into(),
                protocol: 1,
                kind: ClientKind::Plugin,
                label: Some("agent".into()),
                session: None,
                tab: None,
                pane: None,
            }
        );
    }

    /// TASK-1.51 AC #1's own wire half: a CLI's own `STEG_SESSION`/`STEG_TAB`/
    /// `STEG_PANE`, carried through `ClientHello::with_context`, round-trip
    /// through `check_hello` losslessly - the server reads these straight
    /// off `Handshake::Accept`, so a value lost here would be a value the
    /// server could never see at all.
    #[test]
    fn session_tab_and_pane_round_trip_through_the_hello_when_the_client_sends_them() {
        let hello = ClientHello::with_context(
            "steg-cli/0.1.0",
            1,
            ClientKind::Cli,
            None,
            Some("00000001".into()),
            Some("00000002".into()),
            Some("00000003".into()),
        );
        let payload = serde_json::to_vec(&hello).unwrap();
        assert_eq!(
            check_hello(&payload, 1),
            Handshake::Accept {
                client: "steg-cli/0.1.0".into(),
                protocol: 1,
                kind: ClientKind::Cli,
                label: None,
                session: Some("00000001".into()),
                tab: Some("00000002".into()),
                pane: Some("00000003".into()),
            }
        );
    }

    /// The other half: a client with no context at all (every client but a
    /// CLI run inside a pane) still round-trips as `None` for all three -
    /// `ClientHello::new`'s own ordinary path, not `with_context`, proving
    /// the common case is unaffected by this addition.
    #[test]
    fn session_tab_and_pane_are_none_when_the_client_sends_no_context() {
        let hello = ClientHello::new("steg-app", 1, ClientKind::App, None);
        let payload = serde_json::to_vec(&hello).unwrap();
        let Handshake::Accept {
            session, tab, pane, ..
        } = check_hello(&payload, 1)
        else {
            panic!("expected an accepted handshake");
        };
        assert_eq!((session, tab, pane), (None, None, None));
    }
}
