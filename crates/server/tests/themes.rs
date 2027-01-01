//! `theme.list` and `theme.show` over the files of a temporary login home's
//! themes folder (`intent/choose-terminal-colour-themes` R2 to R4).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use steg_sdk::{Request, Response, description};
use steg_server::{Context, LoginShell, RealLauncher, Runtime};

#[path = "support/mod.rs"]
mod support;

use support::{ScopedTempDir, run_bounded};

/// Nothing here starts a program, so nothing asks for a name.
#[derive(Debug)]
struct NoRandom;

impl steg_kernel::RandomIndex for NoRandom {
    fn below(&self, _: usize) -> usize {
        0
    }
}

fn runtime(home: &Path, env: &[(&str, &Path)]) -> Arc<Runtime> {
    let login = LoginShell {
        argv0: "/bin/sh".to_string(),
        home: home.to_str().expect("a UTF-8 temporary folder").to_string(),
        user: None,
        base_env: env
            .iter()
            .map(|(name, value)| (OsString::from(name), value.as_os_str().to_owned()))
            .collect(),
    };
    Arc::new(Runtime::new(
        Arc::new(RealLauncher::default()),
        login,
        Duration::from_millis(1),
        Duration::from_millis(1),
        Arc::new(NoRandom),
    ))
}

fn call(runtime: &Arc<Runtime>, method: &str, params: Value) -> Response {
    let runtime = Arc::clone(runtime);
    let request = Request {
        method: method.to_string(),
        params: params.as_object().cloned().unwrap_or_default(),
    };
    // Bounded, since a server that opened a pipe to read it would never answer.
    run_bounded(method, Duration::from_secs(10), move || {
        runtime.handle(&description(), &Context::none(), &request)
    })
}

fn ok(response: Response) -> Value {
    match response {
        Response::Ok(value) => value,
        Response::Error(error) => panic!("{error:?}"),
    }
}

fn list(runtime: &Arc<Runtime>) -> Vec<Value> {
    ok(call(runtime, "theme.list", json!({})))
        .as_array()
        .expect("a list")
        .clone()
}

fn names(runtime: &Arc<Runtime>) -> Vec<String> {
    list(runtime)
        .iter()
        .map(|theme| theme["name"].as_str().expect("a name").to_string())
        .collect()
}

fn show(runtime: &Arc<Runtime>, name: &str) -> Value {
    ok(call(runtime, "theme.show", json!({"target": name})))
}

fn folder(config: &Path) -> PathBuf {
    let folder = config.join("steg/themes");
    fs::create_dir_all(&folder).expect("the themes folder");
    folder
}

/// A usable theme whose background is `background`.
fn theme(background: &str) -> String {
    let mut text = format!(
        "# a theme\nbackground = {background}\nforeground = #eeeeee\n\
         selection-background = #333333\n"
    );
    for n in 0..16 {
        text.push_str(&format!("palette = {n}=#0000{n:02}\n"));
    }
    text
}

/// Every entry under `dir` with what it holds, links not followed.
fn contents(dir: &Path) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("a folder") {
        let path = entry.expect("an entry").path();
        let metadata = fs::symlink_metadata(&path).expect("metadata");
        let held = if metadata.is_file() {
            format!("{:?}", fs::read(&path).expect("the file"))
        } else {
            format!("{:?}", metadata.file_type())
        };
        found.insert(
            path,
            format!("{held} {:?}", metadata.modified().expect("a time")),
        );
    }
    found
}

#[test]
fn with_no_folder_or_an_empty_one_only_stegs_own_two_are_offered() {
    let home = ScopedTempDir::new();
    let runtime = runtime(&home.path(""), &[]);
    assert_eq!(names(&runtime), ["steg light", "steg dark"]);
    assert!(!home.path(".config").exists(), "nothing is created");
    folder(&home.path(".config"));
    assert_eq!(names(&runtime), ["steg light", "steg dark"]);
}

#[test]
fn a_file_added_while_the_server_runs_is_listed_by_name_and_shown() {
    let home = ScopedTempDir::new();
    let runtime = runtime(&home.path(""), &[]);
    assert_eq!(names(&runtime).len(), 2);
    let folder = folder(&home.path(".config"));
    fs::write(folder.join("zebra"), theme("#101010")).unwrap();
    fs::write(folder.join("apple"), theme("#202020")).unwrap();

    assert_eq!(
        names(&runtime),
        ["steg light", "steg dark", "apple", "zebra"]
    );
    assert_eq!(
        list(&runtime)[3],
        json!({"name": "zebra", "source": "file", "usable": true, "reason": null})
    );
    let shown = show(&runtime, "zebra");
    assert_eq!(shown["background"], "#101010");
    assert_eq!(shown["foreground"], "#eeeeee");
    assert_eq!(shown["selection_background"], "#333333");
    assert_eq!(shown["palette"][15], "#000015");
    // `api.call` reaches the folder too.
    let through_api = ok(call(
        &runtime,
        "api.call",
        json!({"method": "theme.show", "target": "zebra"}),
    ));
    assert_eq!(through_api, shown);
}

#[test]
fn a_file_with_a_built_in_name_does_not_replace_it() {
    let home = ScopedTempDir::new();
    let folder = folder(&home.path(".config"));
    fs::write(folder.join("steg dark"), theme("#123456")).unwrap();
    let runtime = runtime(&home.path(""), &[]);
    assert_eq!(names(&runtime), ["steg light", "steg dark"]);
    let shown = show(&runtime, "steg dark");
    assert_eq!(shown["source"], "builtin");
    assert_eq!(shown["background"], "#1c1b21");
}

#[test]
fn xdg_config_home_from_the_login_environment_names_the_folder() {
    let home = ScopedTempDir::new();
    let config = ScopedTempDir::new();
    fs::write(
        folder(&home.path(".config")).join("at-home"),
        theme("#111111"),
    )
    .unwrap();
    fs::write(folder(&config.path("")).join("elsewhere"), theme("#222222")).unwrap();
    let runtime = runtime(&home.path(""), &[("XDG_CONFIG_HOME", &config.path(""))]);
    assert_eq!(names(&runtime), ["steg light", "steg dark", "elsewhere"]);
}

#[test]
fn a_name_is_never_read_as_a_path() {
    let home = ScopedTempDir::new();
    folder(&home.path(".config"));
    fs::write(home.path(".config/steg/outside"), theme("#111111")).unwrap();
    let runtime = runtime(&home.path(""), &[]);
    for name in ["../outside", "no such theme"] {
        let response = call(&runtime, "theme.show", json!({"target": name}));
        let Response::Error(error) = response else {
            panic!("{name:?}: {response:?}")
        };
        assert_eq!(error.code, steg_sdk::ErrorCode::NoSuchTarget);
    }
}

#[test]
fn a_bad_entry_is_listed_with_a_reason_and_does_nothing_else() {
    let home = ScopedTempDir::new();
    let folder = folder(&home.path(".config"));
    let secret = "SECRETTEXT";
    let ran = home.path("ran");
    let included = home.path("included");
    fs::write(&included, theme("#999999")).unwrap();
    // A good file that names a command and another file: neither is acted on.
    fs::write(
        folder.join("commands"),
        format!(
            "command = touch {}\nconfig-file = {}\n{}",
            ran.display(),
            included.display(),
            theme("#101010")
        ),
    )
    .unwrap();
    std::os::unix::fs::symlink(&included, folder.join("linked")).unwrap();
    nix::unistd::mkfifo(&folder.join("pipe"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    let mut large = theme("#101010");
    large.push_str(&"# filler\n".repeat(8000));
    fs::write(folder.join("large"), large).unwrap();
    fs::write(folder.join("binary"), [0_u8, 159, 146, 150, b'\n', 255]).unwrap();
    fs::write(folder.join("worded"), theme(secret)).unwrap();
    fs::create_dir(folder.join("subfolder")).unwrap();
    fs::write(folder.join(".DS_Store"), secret).unwrap();
    let before = contents(&folder);

    let runtime = runtime(&home.path(""), &[]);
    let listed = list(&runtime);
    let reasons: Vec<(&str, Option<&str>)> = listed[2..]
        .iter()
        .map(|theme| {
            assert_eq!(theme["usable"], theme["reason"].is_null(), "{theme}");
            (theme["name"].as_str().unwrap(), theme["reason"].as_str())
        })
        .collect();
    assert_eq!(
        reasons,
        [
            (".DS_Store", Some("background is missing")),
            ("binary", Some("background is missing")),
            ("commands", None),
            ("large", Some("it is over 64 KiB")),
            ("linked", Some("it is a symbolic link")),
            ("pipe", Some("it is not a regular file")),
            ("subfolder", Some("it is not a regular file")),
            (
                "worded",
                Some("line 2: background is not a colour written #RRGGBB")
            ),
        ]
    );
    for theme in &listed {
        let shown = show(&runtime, theme["name"].as_str().unwrap());
        assert_eq!(
            shown["background"].is_null(),
            !theme["usable"].as_bool().unwrap()
        );
        assert!(!shown.to_string().contains(secret), "{shown}");
    }
    assert_eq!(show(&runtime, "commands")["background"], "#101010");
    assert!(!ran.exists(), "a command line was run");
    assert_eq!(contents(&folder), before, "the folder was changed");
}

#[test]
fn the_themes_folder_may_itself_be_a_link() {
    let home = ScopedTempDir::new();
    let elsewhere = ScopedTempDir::new();
    fs::write(elsewhere.path("dotfile"), theme("#111111")).unwrap();
    fs::create_dir_all(home.path(".config/steg")).unwrap();
    std::os::unix::fs::symlink(elsewhere.path(""), home.path(".config/steg/themes")).unwrap();
    let runtime = runtime(&home.path(""), &[]);
    assert_eq!(names(&runtime), ["steg light", "steg dark", "dotfile"]);
}

const LIGHT: &str = "terminal-theme-light";
const DARK: &str = "terminal-theme-dark";

fn choose(runtime: &Arc<Runtime>, setting: &str, theme: &str) -> Response {
    call(
        runtime,
        "setting.set",
        json!({"target": setting, "value": theme}),
    )
}

fn chosen(runtime: &Arc<Runtime>, setting: &str) -> Value {
    ok(call(runtime, "setting.show", json!({"target": setting})))["value"].clone()
}

fn background(runtime: &Arc<Runtime>, name: &str) -> Value {
    show(runtime, name)["background"].clone()
}

#[test]
fn a_missing_or_unusable_theme_is_refused_with_the_reason_and_changes_nothing() {
    let home = ScopedTempDir::new();
    let folder = folder(&home.path(".config"));
    fs::write(folder.join("Dusk"), theme("#101010")).unwrap();
    fs::write(folder.join("broken"), "background = SECRETTEXT\n").unwrap();
    let runtime = runtime(&home.path(""), &[]);
    ok(choose(&runtime, DARK, "Dusk"));
    let before = contents(&folder);

    for (name, reason) in [
        ("no such theme", "no theme has that name"),
        ("../themes/Dusk", "no theme has that name"),
        ("", "no theme has that name"),
        (
            "broken",
            "line 1: background is not a colour written #RRGGBB",
        ),
    ] {
        for setting in [LIGHT, DARK] {
            let response = choose(&runtime, setting, name);
            let Response::Error(error) = response else {
                panic!("{name:?}: {response:?}")
            };
            assert_eq!(error.code, steg_sdk::ErrorCode::BadRequest);
            assert_eq!(
                error.message,
                format!("{name:?} is not a valid value for {setting:?}: {reason}")
            );
        }
    }
    assert_eq!(chosen(&runtime, LIGHT), "steg light");
    assert_eq!(chosen(&runtime, DARK), "Dusk");
    assert_eq!(background(&runtime, "Dusk"), "#101010");
    assert_eq!(contents(&folder), before, "the folder was changed");
}

#[test]
fn a_chosen_themes_colours_are_kept_until_it_is_chosen_again() {
    let home = ScopedTempDir::new();
    let file = folder(&home.path(".config")).join("Dusk");
    fs::write(&file, theme("#101010")).unwrap();
    let runtime = runtime(&home.path(""), &[]);
    ok(choose(&runtime, DARK, "Dusk"));

    fs::write(&file, theme("#202020")).unwrap();
    assert_eq!(background(&runtime, "Dusk"), "#101010");
    ok(choose(&runtime, DARK, "Dusk"));
    assert_eq!(background(&runtime, "Dusk"), "#202020");

    let refused = |runtime: &Arc<Runtime>| {
        let response = choose(runtime, DARK, "Dusk");
        assert!(matches!(response, Response::Error(_)), "{response:?}");
        assert_eq!(chosen(runtime, DARK), "Dusk");
        let shown = show(runtime, "Dusk");
        assert_eq!(shown["background"], "#202020");
        assert_eq!(shown["source"], "file");
        assert_eq!(shown["usable"], true);
    };
    fs::write(&file, "background = teal\n").unwrap();
    refused(&runtime);
    fs::remove_file(&file).unwrap();
    refused(&runtime);
}

#[test]
fn a_name_has_one_copy_for_both_settings_and_none_once_neither_holds_it() {
    let home = ScopedTempDir::new();
    let file = folder(&home.path(".config")).join("Dusk");
    fs::write(&file, theme("#101010")).unwrap();
    let runtime = runtime(&home.path(""), &[]);
    ok(choose(&runtime, LIGHT, "Dusk"));
    fs::write(&file, theme("#202020")).unwrap();
    // Through `api.call`, which reads the file as the method itself does.
    ok(call(
        &runtime,
        "api.call",
        json!({"method": "setting.set", "target": DARK, "value": "Dusk"}),
    ));
    assert_eq!(background(&runtime, "Dusk"), "#202020");

    // Still held by the light one.
    fs::write(&file, theme("#303030")).unwrap();
    ok(choose(&runtime, DARK, "steg light"));
    assert_eq!(background(&runtime, "Dusk"), "#202020");

    // Held by neither, so the file is read again.
    ok(call(&runtime, "setting.unset", json!({"target": LIGHT})));
    assert_eq!(chosen(&runtime, LIGHT), "steg light");
    assert_eq!(background(&runtime, "Dusk"), "#303030");
}

#[test]
fn stegs_own_themes_are_chosen_for_either_setting_with_no_folder() {
    let home = ScopedTempDir::new();
    let runtime = runtime(&home.path(""), &[]);
    ok(choose(&runtime, LIGHT, "steg dark"));
    ok(choose(&runtime, DARK, "steg light"));
    assert_eq!(chosen(&runtime, LIGHT), "steg dark");
    assert_eq!(background(&runtime, "steg dark"), "#1c1b21");
    assert!(!home.path(".config").exists(), "nothing is created");
}
