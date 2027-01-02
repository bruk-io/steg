//! `pane.find` through `Runtime::handle`, which is what a connection calls for every request
//! (`a-window-to-work-in` R43, R44). The program is faked at the launcher, so a test decides
//! what it prints and sees what it was sent. The matching itself is proven in the kernel, beside
//! `find.rs`; this proves the method, its refusals, and a search walked part by part.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::io::{PipeWriter, Write};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use steg_kernel::SizeChanged;
use steg_sdk::{
    ErrorCode, FindMatch, FindPosition, Found, MAX_FIND_MATCHES, MAX_FIND_TEXT, PaneId, Request,
    Response, Size, TabId, description,
};
use steg_server::{
    Context, Error, LaunchSpec, LoginShell, ProgramLauncher, Runtime, ServerConfig, SpawnedProgram,
};

const BOUND: Duration = Duration::from_secs(30);

/// The most cells one part may cover, as `crates/kernel/src/find.rs` sets it.
const PART_CELLS: u64 = 65_536;

/// Holds what the program was sent.
#[derive(Clone, Default)]
struct Sent(Arc<Mutex<Vec<u8>>>);

impl Write for Sent {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A program that prints what the test writes to `output`, and has ended once that is dropped.
struct Program {
    output: PipeWriter,
    sent: Sent,
}

struct FakeLauncher(Mutex<mpsc::Sender<Program>>);

impl ProgramLauncher for FakeLauncher {
    fn spawn(&self, _spec: &LaunchSpec) -> Result<SpawnedProgram, Error> {
        let (reader, output) = std::io::pipe()?;
        let sent = Sent::default();
        let program = Program {
            output,
            sent: sent.clone(),
        };
        self.0.lock().unwrap().send(program).unwrap();
        Ok(SpawnedProgram {
            writer: Box::new(sent),
            reader: Box::new(reader),
            resize: Box::new(|_cols, _rows| Ok(())),
            foreground_pgid: Box::new(|| None),
            child: Box::new(EndedChild),
            open_attempts: 1,
        })
    }
}

/// Asked for its exit code only once its output has ended.
#[derive(Debug)]
struct EndedChild;

impl portable_pty::Child for EndedChild {
    fn try_wait(&mut self) -> std::io::Result<Option<portable_pty::ExitStatus>> {
        self.wait().map(Some)
    }

    fn wait(&mut self) -> std::io::Result<portable_pty::ExitStatus> {
        Ok(portable_pty::ExitStatus::with_exit_code(0))
    }

    fn process_id(&self) -> Option<u32> {
        None
    }
}

impl portable_pty::ChildKiller for EndedChild {
    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    fn clone_killer(&self) -> Box<dyn portable_pty::ChildKiller + Send + Sync> {
        Box::new(EndedChild)
    }
}

/// A server with one pane, 80 by 24, and its program.
struct OnePane {
    runtime: Runtime,
    program: Option<Program>,
    session: String,
    tab: String,
    pane: String,
}

impl OnePane {
    fn new() -> Self {
        Self::keeping(None)
    }

    /// As [`OnePane::new`], with `scrollback-lines` set before the pane is made.
    fn keeping(limit: Option<&str>) -> Self {
        let (programs_tx, programs) = mpsc::channel();
        let runtime = Runtime::new(
            Arc::new(FakeLauncher(Mutex::new(programs_tx))),
            LoginShell {
                argv0: "/bin/sh".to_string(),
                home: "/tmp".to_string(),
                user: None,
                base_env: Vec::new(),
            },
            Duration::from_millis(30),
            Duration::from_millis(1),
            ServerConfig::default().random,
        );
        let mut one = Self {
            runtime,
            program: None,
            session: String::new(),
            tab: String::new(),
            pane: String::new(),
        };
        let id = |value: &Value| value["id"].as_str().unwrap().to_string();
        if let Some(limit) = limit {
            one.ok(
                "setting.set",
                json!({"target": "scrollback-lines", "value": limit}),
            );
        }
        one.session = id(&one.ok("session.new", json!({"program": ["fake"]})));
        one.program = Some(programs.recv_timeout(BOUND).unwrap());
        one.tab = id(&one.ok("tab.list", json!({"target": one.session}))[0]);
        let tab = format!("{}:{}", one.session, one.tab);
        one.pane = id(&one.ok("pane.list", json!({"target": tab}))[0]);
        one
    }

    fn call(&self, method: &str, params: Value) -> Response {
        let Value::Object(params) = params else {
            panic!("{params}")
        };
        let request = Request {
            method: method.to_string(),
            params,
        };
        self.runtime
            .handle(&description(), &Context::none(), &request)
    }

    fn ok(&self, method: &str, params: Value) -> Value {
        match self.call(method, params) {
            Response::Ok(value) => value,
            Response::Error(error) => panic!("{method}: {error:?}"),
        }
    }

    fn target(&self) -> String {
        format!("{}:{}.{}", self.session, self.tab, self.pane)
    }

    fn find(&self, text: &str, before: Option<FindPosition>) -> Found {
        let mut params = json!({"target": self.target(), "text": text});
        if let Some(FindPosition { row, column }) = before {
            params["epoch"] = json!(row.epoch);
            params["offset"] = json!(row.offset);
            params["column"] = json!(column);
        }
        serde_json::from_value(self.ok("pane.find", params)).unwrap()
    }

    /// The matches of one part, and where to go on from.
    fn part(
        &self,
        text: &str,
        before: Option<FindPosition>,
    ) -> (Vec<FindMatch>, Option<FindPosition>) {
        match self.find(text, before) {
            Found::Matches { matches, next } => (matches, next),
            gone @ (Found::Gone | Found::AlternateScreen) => panic!("{gone:?}"),
        }
    }

    /// Every match, asked for part by part, none of which covers more than its limit.
    fn walk(&self, text: &str, cols: u64) -> Vec<FindMatch> {
        let cell = |at: FindPosition| at.row.offset * cols + u64::from(at.column);
        let mut all = Vec::new();
        let mut before = None;
        let mut parts = 0;
        loop {
            let (matches, next) = self.part(text, before);
            assert!(matches.len() <= MAX_FIND_MATCHES);
            parts += 1;
            all.extend(matches);
            let Some(next) = next else { break };
            if let Some(before) = before {
                assert!(next < before, "{next:?} is no further than {before:?}");
                let covered = cell(before) - cell(next);
                assert!(covered <= PART_CELLS, "one part covered {covered} cells");
            }
            before = Some(next);
        }
        assert!(parts > 2, "{parts} parts prove nothing about the seams");
        assert!(
            all.is_sorted_by(|newer, older| newer.start > older.start),
            "newest first, and each once"
        );
        all
    }

    /// Prints `text`, then a marker, and waits until the pane has taken both.
    fn print(&mut self, text: &str, marker: &str) {
        let output = &mut self.program.as_mut().unwrap().output;
        output.write_all(text.as_bytes()).unwrap();
        output.write_all(marker.as_bytes()).unwrap();
        let deadline = Instant::now() + BOUND;
        while !matches!(self.find(marker, None), Found::Matches { matches, .. } if !matches.is_empty())
        {
            assert!(Instant::now() < deadline, "never saw {marker:?}");
            std::thread::yield_now();
        }
    }

    fn resize(&self, columns: u16, rows: u16) {
        let size = Some(Size::new(columns, rows));
        self.runtime.apply_size_changed(&SizeChanged {
            tab: self.tab.parse::<TabId>().unwrap(),
            size,
            viewers: Vec::new(),
            panes: vec![(self.pane.parse::<PaneId>().unwrap(), size)],
        });
    }

    fn refused(&self, params: Value) -> String {
        let mut params = params;
        params["target"] = json!(self.target());
        match self.call("pane.find", params) {
            Response::Error(error) => {
                assert_eq!(error.code, ErrorCode::BadRequest, "{error:?}");
                error.message
            }
            Response::Ok(value) => panic!("{value}"),
        }
    }
}

#[test]
fn a_walk_over_ten_thousand_rows_finds_each_match_once() {
    let mut one = OnePane::new();
    let lines: String = (0..10_000).map(|i| format!("line {i} Fox\r\n")).collect();
    one.print(&lines, "THE END");

    let found = one.walk("fox", 80);
    assert_eq!(found.len(), 10_000);
    for (found, i) in found.iter().zip((0..10_000_u64).rev()) {
        let column = u16::try_from(format!("line {i} ").len()).unwrap();
        assert_eq!((found.start.row.offset, found.start.column), (i, column));
        assert_eq!(
            (found.end.row, found.end.column),
            (found.start.row, column + 3)
        );
    }
    assert_eq!(one.walk("line 77 ", 80).len(), 1);
}

/// `keep-more-scrollback` R11.
#[test]
fn the_first_of_fifty_thousand_lines_is_found() {
    let mut one = OnePane::keeping(Some("50000"));
    let lines: String = (1..=50_000).map(|i| format!("line {i}.\r\n")).collect();
    one.print(&lines, "THE END");

    let found = one.walk("line 1.", 80);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].start.row.offset, found[0].start.column), (0, 0));
}

#[test]
fn a_walk_over_very_wide_rows_finds_each_match_once() {
    let mut one = OnePane::new();
    one.resize(1000, 24);
    let lines: String = (0..600).map(|i| format!("fox{i:>990}fox\r\n")).collect();
    one.print(&lines, "THE END");

    let found = one.walk("fox", 1000);
    assert_eq!(found.len(), 1_200);
    for pair in found.chunks(2) {
        assert_eq!(pair[0].start.row, pair[1].start.row);
        assert_eq!((pair[0].start.column, pair[1].start.column), (993, 0));
    }
}

#[test]
fn a_walk_over_one_line_of_thousands_of_rows_finds_each_match_once() {
    let mut one = OnePane::new();
    // 77 characters is prime to the width, so the text falls at every column, wraps included.
    let line = format!("fox{}", ".".repeat(74)).repeat(3_000);
    one.print(&line, "THE END");

    let found = one.walk("fox", 80);
    assert_eq!(found.len(), 3_000);
    for (found, i) in found.iter().zip((0..3_000_u64).rev()) {
        let start = i * 77;
        let at = |at: FindPosition| at.row.offset * 80 + u64::from(at.column);
        assert_eq!((at(found.start), at(found.end)), (start, start + 3));
    }
    let wrapped = found.iter().filter(|m| m.start.row != m.end.row).count();
    assert!(wrapped > 50, "only {wrapped} lie across a wrap");
}

#[test]
fn input_sent_between_two_parts_is_written_before_the_second_is_answered() {
    let mut one = OnePane::new();
    one.print(&"line\r\n".repeat(2_000), "THE END");
    let (_, next) = one.part("fox", None);
    let next = next.expect("there is more than one part");

    one.ok(
        "pane.send",
        json!({"target": one.target(), "text": "typed between"}),
    );
    one.part("fox", Some(next));

    let sent = one.program.as_ref().unwrap().sent.0.lock().unwrap().clone();
    assert_eq!(String::from_utf8(sent).unwrap(), "typed between");
}

#[test]
fn a_pane_whose_program_has_ended_is_still_searched() {
    let mut one = OnePane::new();
    one.print("a fox\r\n", "THE END");
    one.program = None;
    let deadline = Instant::now() + BOUND;
    loop {
        let shown = one.ok("pane.show", json!({"target": one.target()}));
        if shown["exit_code"] == json!(0) {
            break;
        }
        assert!(Instant::now() < deadline, "still running: {shown}");
        std::thread::yield_now();
    }

    let (found, next) = one.part("FOX", None);
    assert_eq!((found.len(), next), (1, None));
    assert_eq!((found[0].start.column, found[0].end.column), (2, 5));
}

#[test]
fn a_position_pruned_between_two_parts_is_gone() {
    let mut one = OnePane::new();
    one.print(&"line\r\n".repeat(2_000), "FIRST END");
    let (_, next) = one.part("fox", None);
    let next = next.expect("there is more than one part");

    one.print(&"more\r\n".repeat(12_000), "SECOND END");
    assert_eq!(one.find("fox", Some(next)), Found::Gone);
}

#[test]
fn a_position_from_before_the_width_changed_is_gone() {
    let mut one = OnePane::new();
    one.print(&"line\r\n".repeat(2_000), "THE END");
    let (_, next) = one.part("fox", None);
    let next = next.expect("there is more than one part");

    one.resize(60, 24);
    assert_eq!(one.find("fox", Some(next)), Found::Gone);
}

#[test]
fn the_alternate_screen_is_said() {
    let mut one = OnePane::new();
    one.print("fox\r\n", "THE END");
    let output = &mut one.program.as_mut().unwrap().output;
    output.write_all(b"\x1b[?1049hfox").unwrap();
    let deadline = Instant::now() + BOUND;
    while one.find("fox", None) != Found::AlternateScreen {
        assert!(Instant::now() < deadline, "never said");
        std::thread::yield_now();
    }
}

#[test]
fn a_text_that_is_missing_empty_or_too_long_is_refused() {
    let one = OnePane::new();
    let limit = "between 1 and 256 characters";
    assert!(one.refused(json!({"text": ""})).contains(limit));
    let long = "é".repeat(MAX_FIND_TEXT + 1);
    assert!(one.refused(json!({"text": long})).contains(limit));
    one.refused(json!({}));

    let longest = "é".repeat(MAX_FIND_TEXT);
    assert_eq!(one.part(&longest, None), (Vec::new(), None));
}

#[test]
fn half_a_position_or_a_number_out_of_range_is_refused() {
    let one = OnePane::new();
    for half in [
        json!({"text": "a", "epoch": 0}),
        json!({"text": "a", "offset": 0, "column": 0}),
        json!({"text": "a", "epoch": 0, "offset": 0}),
    ] {
        assert!(one.refused(half).contains("all three or none"));
    }
    for (name, value) in [
        ("epoch", json!(-1)),
        ("offset", json!(-1)),
        ("column", json!(-1)),
        ("column", json!(65_536)),
    ] {
        let mut params = json!({"text": "a", "epoch": 0, "offset": 0, "column": 0});
        params[name] = value;
        let message = one.refused(params);
        assert!(message.contains(name), "{message}");
    }
}
