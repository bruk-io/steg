//! Criterion #1: every API method has a command and every command an API
//! method, checked by a test that fails when they drift (R32). A set
//! comparison over the description and the generated tree, never a
//! method count - TASK-1.49's own dependency graph does not include
//! TASK-1.46/1.47, whose merge moves the count from 42 to 44, and this
//! test must keep passing unchanged either way.

use std::collections::HashSet;

use clap::Command;
use serde_json::json;
use steg::cli::{NON_METHOD_COMMANDS, build, extract_params};
use steg_sdk::{Description, Role, ValueKind, description};

type Pair = (String, String);

fn described_pairs(api: &Description) -> HashSet<Pair> {
    api.methods
        .iter()
        .map(|m| (m.name.noun.clone(), m.name.verb.clone()))
        .collect()
}

/// Walks the built tree's own two levels: noun, then verb - the same
/// shape `description().nouns()`/`verbs_of` reads. `version`/`completion`
/// are collected separately, not as `(noun, verb)` pairs, since neither
/// is a method at all (doc-2 section 2).
fn generated_pairs(tree: &Command) -> (HashSet<Pair>, HashSet<String>) {
    let mut pairs = HashSet::new();
    let mut non_method_top_level = HashSet::new();
    for noun_command in tree.get_subcommands() {
        let noun = noun_command.get_name().to_owned();
        if NON_METHOD_COMMANDS.contains(&noun.as_str()) {
            non_method_top_level.insert(noun);
            continue;
        }
        for verb_command in noun_command.get_subcommands() {
            pairs.insert((noun.clone(), verb_command.get_name().to_owned()));
        }
    }
    (pairs, non_method_top_level)
}

/// The whole of AC #1, as a pure function over two sets - independent of
/// clap, so the two negative controls below can drive it with synthetic
/// data and prove it actually catches drift, not merely that it ran.
fn drift(described: &HashSet<Pair>, generated: &HashSet<Pair>) -> (Vec<Pair>, Vec<Pair>) {
    let mut missing: Vec<Pair> = described.difference(generated).cloned().collect();
    let mut extra: Vec<Pair> = generated.difference(described).cloned().collect();
    missing.sort();
    extra.sort();
    (missing, extra)
}

#[test]
fn every_described_method_has_a_generated_command_and_nothing_else() {
    let api = description();
    let tree = build(&api);
    let (generated, non_method_top_level) = generated_pairs(&tree);
    let described = described_pairs(&api);

    let (missing, extra) = drift(&described, &generated);
    assert!(
        missing.is_empty(),
        "methods with no generated command: {missing:?}"
    );
    assert!(
        extra.is_empty(),
        "generated commands with no method: {extra:?}"
    );

    let expected_non_method: HashSet<String> = NON_METHOD_COMMANDS
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert_eq!(
        non_method_top_level, expected_non_method,
        "the only top-level commands that are not nouns must be exactly NON_METHOD_COMMANDS"
    );
}

#[test]
fn non_method_commands_is_exactly_version_and_completion() {
    assert_eq!(NON_METHOD_COMMANDS, &["version", "completion"]);
}

/// Negative control: proves `drift` actually detects a method with no
/// command, rather than passing vacuously.
#[test]
fn drift_catches_a_method_with_no_command() {
    let described: HashSet<Pair> = [
        ("pane".to_owned(), "split".to_owned()),
        ("pane".to_owned(), "close".to_owned()),
    ]
    .into();
    let generated: HashSet<Pair> = [("pane".to_owned(), "split".to_owned())].into();

    let (missing, extra) = drift(&described, &generated);
    assert_eq!(missing, vec![("pane".to_owned(), "close".to_owned())]);
    assert!(extra.is_empty());
}

/// Negative control: proves `drift` actually detects a command with no
/// method, rather than passing vacuously.
#[test]
fn drift_catches_a_command_with_no_method() {
    let described: HashSet<Pair> = [("pane".to_owned(), "split".to_owned())].into();
    let generated: HashSet<Pair> = [
        ("pane".to_owned(), "split".to_owned()),
        ("pane".to_owned(), "bogus".to_owned()),
    ]
    .into();

    let (missing, extra) = drift(&described, &generated);
    assert!(missing.is_empty());
    assert_eq!(extra, vec![("pane".to_owned(), "bogus".to_owned())]);
}

// --- the switch mapping (doc-2 section 5) -----------------------------

fn parse(args: &[&str]) -> (String, String, clap::ArgMatches) {
    let api = description();
    let matches = build(&api)
        .try_get_matches_from(std::iter::once("steg").chain(args.iter().copied()))
        .unwrap_or_else(|e| panic!("{args:?} should parse: {e}"));
    let (noun, noun_matches) = matches.subcommand().expect("a noun");
    let (verb, verb_matches) = noun_matches.subcommand().expect("a verb");
    (noun.to_owned(), verb.to_owned(), verb_matches.clone())
}

#[test]
fn a_switchs_last_occurrence_on_the_command_line_wins() {
    let api = description();

    let (noun, verb, matches) = parse(&["pane", "unset", "--no-label", "--label"]);
    let method = api.method(&format!("{noun}.{verb}")).unwrap();
    let params = extract_params(method, &matches);
    assert_eq!(
        params["label"],
        json!(true),
        "--label given last should win"
    );

    let (noun, verb, matches) = parse(&["pane", "unset", "--label", "--no-label"]);
    let method = api.method(&format!("{noun}.{verb}")).unwrap();
    let params = extract_params(method, &matches);
    assert_eq!(
        params["label"],
        json!(false),
        "--no-label given last should win"
    );
}

#[test]
fn a_switch_given_neither_way_is_absent_from_params() {
    let api = description();
    let (noun, verb, matches) = parse(&["pane", "unset"]);
    let method = api.method(&format!("{noun}.{verb}")).unwrap();
    let params = extract_params(method, &matches);
    assert!(
        !params.contains_key("label"),
        "a property left out must stay absent, not default to a value (doc-2 section 3)"
    );
}

/// R6: `--no-<flag>`'s own help text must describe what turning the
/// switch off does, not repeat the `--<flag>` side's sentence
/// (`steg pane close --help`'s `--no-force` line did exactly that before
/// this fix). Every `Role::Switch` param in the whole generated tree is
/// checked: first, that this build's own description sets `off_summary`
/// on it at all (a new switch with none would otherwise silently fall
/// back to `add_switch`'s older-server compatibility path and pass this
/// test for the wrong reason); then that the two help texts actually
/// differ.
#[test]
fn a_switchs_off_help_describes_what_turning_it_off_does() {
    let api = description();
    let tree = build(&api);

    for method in &api.methods {
        for param in method.params.iter().filter(|p| p.role == Role::Switch) {
            assert!(
                param.off_summary.is_some(),
                "{}.{}'s --{} has no off_summary of its own; every switch this build's own \
                 description declares must set one (R6) - add_switch's fallback to the \
                 on-flag's summary is for a description from an older server, not for a \
                 switch declared here",
                method.name.noun,
                method.name.verb,
                param.flag()
            );

            let noun_command = tree
                .find_subcommand(&method.name.noun)
                .unwrap_or_else(|| panic!("no {} subcommand", method.name.noun));
            let verb_command = noun_command
                .find_subcommand(&method.name.verb)
                .unwrap_or_else(|| {
                    panic!("no {}.{} subcommand", method.name.noun, method.name.verb)
                });

            let on_id = param.name.as_str();
            let off_id = format!("{on_id}__no");
            let on_help = verb_command
                .get_arguments()
                .find(|a| a.get_id().as_str() == on_id)
                .unwrap_or_else(|| {
                    panic!(
                        "no {on_id} arg on {}.{}",
                        method.name.noun, method.name.verb
                    )
                })
                .get_help();
            let off_help = verb_command
                .get_arguments()
                .find(|a| a.get_id().as_str() == off_id)
                .unwrap_or_else(|| {
                    panic!(
                        "no {off_id} arg on {}.{}",
                        method.name.noun, method.name.verb
                    )
                })
                .get_help();

            assert_ne!(
                on_help,
                off_help,
                "{}.{}'s --{} and --{} must not share the same help text",
                method.name.noun,
                method.name.verb,
                param.flag(),
                param.negated_flag()
            );
        }
    }
}

// --- target help text (`names-for-panes-nobody-named` R9) ------------

/// A fragment of `add_param`'s own fixed sentence, present only on a
/// `ValueKind::Target` parameter's generated help - distinctive enough
/// that no hand-written `summary` in the description would ever contain
/// it by coincidence.
const TARGET_HELP_FRAGMENT: &str = "steg://local/";

/// Review of task 09's own pull request: the appended sentence needs a
/// period of its own before it, not run on straight after `param.
/// summary` with no punctuation between them - this is the fragment
/// that proves one is there, checked against a real, generated command
/// below rather than against `help_text` in isolation.
const TARGET_HELP_SENTENCE_START: &str = ". A target may be";

/// R9: every `ValueKind::Target` parameter's generated `--help` carries
/// the one added sentence naming the forms a target can take, whichever
/// `Role` puts it on the command line (the main positional, `Role::
/// Target`, or a target-shaped flag such as `pane move --to`, `Role::
/// Flag`); every other parameter's help does not gain it -
/// `setting.show`/`setting.set --value`/`api.show`/`api.call`'s own
/// target-shaped parameter is `Role::Target` but declared `ValueKind::
/// Text` (a setting's or a method's own name is never resolved by this
/// grammar), so it is the one `Role::Target` parameter in the whole tree
/// this test expects to come back *without* the sentence - a loop over
/// every parameter, not a single hand-picked command, so a thirty-first
/// `ValueKind::Target` call site added later is checked the same way as
/// the first.
#[test]
fn every_target_shaped_parameter_help_names_the_forms_a_target_can_take() {
    let api = description();
    let tree = build(&api);

    let mut checked_a_target = false;
    let mut checked_a_non_target = false;

    for method in &api.methods {
        let noun_command = tree
            .find_subcommand(&method.name.noun)
            .unwrap_or_else(|| panic!("no {} subcommand", method.name.noun));
        let verb_command = noun_command
            .find_subcommand(&method.name.verb)
            .unwrap_or_else(|| panic!("no {}.{} subcommand", method.name.noun, method.name.verb));

        for param in method.params.iter().filter(|p| p.role != Role::Switch) {
            let help = verb_command
                .get_arguments()
                .find(|a| a.get_id().as_str() == param.name)
                .unwrap_or_else(|| {
                    panic!(
                        "no {} arg on {}.{}",
                        param.name, method.name.noun, method.name.verb
                    )
                })
                .get_help()
                .map(|help| help.to_string())
                .unwrap_or_default();

            if param.value == ValueKind::Target {
                checked_a_target = true;
                assert!(
                    help.contains(TARGET_HELP_FRAGMENT),
                    "{}.{}'s {} is ValueKind::Target; its help should name the forms a target \
                     can take, including `steg://local/...`, but was {help:?}",
                    method.name.noun,
                    method.name.verb,
                    param.name
                );
                assert!(
                    help.contains(TARGET_HELP_SENTENCE_START),
                    "{}.{}'s {} appends the target sentence with no period before it, reading \
                     as a run-on: {help:?}",
                    method.name.noun,
                    method.name.verb,
                    param.name
                );
            } else {
                checked_a_non_target = true;
                assert!(
                    !help.contains(TARGET_HELP_FRAGMENT),
                    "{}.{}'s {} is not ValueKind::Target ({:?}); its help should not name a \
                     target's forms, but was {help:?}",
                    method.name.noun,
                    method.name.verb,
                    param.name,
                    param.value
                );
            }
        }
    }

    assert!(
        checked_a_target,
        "no ValueKind::Target parameter was found in the whole tree - this test proved nothing"
    );
    assert!(
        checked_a_non_target,
        "no non-target parameter was found in the whole tree - this test proved nothing"
    );
}

/// Calls `check` with the long help of every command and the words that name it.
fn for_each_help(command: &mut Command, path: &str, check: &mut impl FnMut(&str, &str)) {
    let path = format!("{path} {}", command.get_name());
    check(&path, &command.render_long_help().to_string());
    for sub in command.get_subcommands_mut() {
        for_each_help(sub, &path, check);
    }
}

/// doc-2 section 5: help is usage for this exact command. Where a rule came
/// from belongs in a comment.
#[test]
fn no_help_cites_a_document_a_task_or_a_requirement() {
    let cites = |word: &str| {
        let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        ["TASK-", "doc-", "decision-", "R"].iter().any(|prefix| {
            word.strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        }) || word == "orchestrator"
    };
    assert!(cites("(TASK-1.46)") && cites("R99).") && !cites("Refuse"));
    for_each_help(&mut build(&description()), "", &mut |path, help| {
        let found: Vec<&str> = help.split_whitespace().filter(|word| cites(word)).collect();
        assert!(found.is_empty(), "{path}: {found:?}");
    });
}

#[test]
fn every_command_and_noun_says_what_it_is() {
    let api = description();
    let mut tree = build(&api);
    let root = tree.render_help().to_string();
    for noun in api.nouns() {
        let summary = steg_sdk::noun_summary(noun).expect("every noun has a summary");
        let first_words: Vec<&str> = summary.split_whitespace().take(4).collect();
        assert!(root.contains(&first_words.join(" ")), "{noun}: {root}");
        let own = tree
            .find_subcommand_mut(noun)
            .expect("a noun is a command")
            .render_help()
            .to_string();
        assert!(own.starts_with(summary), "{noun}: {own}");
    }
}

#[test]
fn help_shows_what_kind_of_value_a_flag_takes() {
    let help = |noun: &str, verb: &str| {
        build(&description())
            .find_subcommand_mut(noun)
            .and_then(|noun| noun.find_subcommand_mut(verb))
            .expect("a described command")
            .render_help()
            .to_string()
    };
    assert!(help("pane", "split").contains("--cwd <path>"));
    assert!(help("pane", "swap").contains("--with <target>"));
    let wait = help("pane", "wait");
    assert!(
        wait.contains("--timeout <n>") && wait.contains("seconds"),
        "{wait}"
    );
}

/// doc-2 section 5: every command takes these.
#[test]
fn every_command_takes_the_flags_every_command_has() {
    for flag in [
        "-v",
        "--verbose",
        "--no-color",
        "--no-input",
        "-q",
        "--json",
    ] {
        parse(&["session", "list", flag]);
        parse(&[flag, "session", "list"]);
    }
}
