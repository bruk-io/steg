//! Minting a generated name for a pane with no label (doc-15; R4, R5).
//!
//! A generated name is two lowercase words from curated lists, joined by a
//! hyphen (C4), minted once when a pane is created and never reminted for
//! its life (R5) - [`crate::tree::Tree`]'s own `mint_and_assign_pane_name`
//! is the one place that calls [`mint`], right after a pane is actually
//! inserted into the tree. The shape itself - two words joined by `-`,
//! never containing `/`, `:` or `.`, never starting with `@`, never all
//! digits and never spelled only from the hexadecimal letters `a`
//! through `f` - already keeps a generated name from ever being
//! misread as an id, a position or a path part; nothing here needs to
//! check that separately.
//!
//! Picking two random words is not pure computation (`.claude/rules/
//! kernel.md`: "an operation that needs the outside world ... takes a
//! trait or a callback the server supplies"), so the entropy is reached
//! through [`RandomIndex`], injected, never called directly - the real
//! implementation lives in the server (a later task); [`DefaultRandom`]
//! here is a deterministic stand-in, used only so [`crate::tree::Tree::
//! new`] keeps its exact existing, zero-argument signature.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::label;

/// Plain lowercase ASCII, 3 to 8 letters each, reviewed by eye on the pull
/// request rather than tested word by word (C4). Every entry here and in
/// [`NOUNS`] satisfies all of: nothing rude; not a CLI noun or verb from
/// `docs/spec/doc-2 - Spec-CLI.md` section 3's closed set; not spelled
/// only from the hexadecimal letters `a` through `f` (so it could never
/// be mistaken for a hex id even on its own); and not a colour name
/// `crates/ui/design/foundations.json`'s `colours` list uses (`violet`,
/// `pink`, `red`, `orange`, `amber`, `green`, `blue`, checked directly
/// against that file, not guessed).
const ADJECTIVES: &[&str] = &[
    "quiet", "brisk", "mellow", "plucky", "nimble", "sturdy", "jolly", "tidy", "gentle", "swift",
    "calm", "eager", "bold", "brave", "bright", "breezy", "cheery", "chilly", "cozy", "crisp",
    "cheeky", "dapper", "daring", "dreamy", "earnest", "easy", "elegant", "fleet", "fluffy",
    "fond", "frisky", "frosty", "fuzzy", "giddy", "glossy", "golden", "grand", "gritty", "happy",
    "hardy", "hasty", "hearty", "humble", "jaunty", "keen", "kindly", "lanky", "lively", "loyal",
    "lucky", "lush", "merry", "mighty", "mild", "modest", "moody", "muddy", "nifty", "nosy",
    "peppy", "perky", "plain", "pleasant", "zesty", "polite", "proud", "quaint", "quick", "quirky",
    "rapid", "ready", "rosy", "rowdy", "rugged", "scrappy", "shiny", "shrewd", "silly", "sleek",
    "slim", "smart", "smooth", "snappy", "sneaky", "snug", "sober", "solid", "sound", "spry",
    "stark", "steady", "stealthy", "stern", "stout", "stray", "stubborn", "sunny", "tame", "tangy",
    "spiffy",
];

/// See [`ADJECTIVES`]'s own doc comment for the bans every entry here
/// meets too.
const NOUNS: &[&str] = &[
    "otter", "falcon", "heron", "badger", "wren", "moose", "sparrow", "raccoon", "lynx", "ibex",
    "puffin", "marten", "fox", "wolf", "bear", "hare", "deer", "elk", "seal", "crane", "swan",
    "duck", "robin", "finch", "raven", "hawk", "eagle", "owl", "lark", "dove", "quail", "stork",
    "egret", "tern", "gull", "loon", "grebe", "plover", "snipe", "teal", "mallard", "gander",
    "goose", "beaver", "weasel", "ferret", "stoat", "mink", "vole", "toucan", "mole", "gopher",
    "marmot", "muskrat", "possum", "skunk", "coyote", "jackal", "dingo", "lemur", "gibbon",
    "panda", "koala", "wombat", "bison", "yak", "llama", "alpaca", "camel", "zebra", "gazelle",
    "impala", "oryx", "chamois", "tapir", "boar", "pony", "mule", "donkey", "bittern", "kite",
    "osprey", "kestrel", "merlin", "buzzard", "harrier", "condor", "vulture", "auk", "murre",
    "petrel", "pelican", "flamingo", "ibis", "curlew", "avocet", "stilt", "pigeon", "cuckoo",
    "martin",
];

/// A source of bounded random numbers, injected so the kernel never reaches
/// for the outside world itself (`.claude/rules/kernel.md`). `&self`, not
/// `&mut self`, so a real implementation can hold its state behind atomics
/// and stay trivially `Clone` once wrapped in an `Arc` - the same shape
/// `ServerConfig::launcher: Arc<dyn ProgramLauncher>` already has.
pub trait RandomIndex: Send + Sync {
    /// A value strictly less than `n`, chosen however the implementation
    /// likes.
    ///
    /// # Panics
    ///
    /// Implementations may assume `n > 0` - every call site in this crate
    /// passes the length of one of the two non-empty word lists above -
    /// and should answer a value strictly less than `n`.
    fn below(&self, n: usize) -> usize;
}

/// A session's lasting key: 64 random bits, drawn 16 at a time.
pub(crate) fn key(random: &dyn RandomIndex) -> u64 {
    (0..4).fold(0, |key, _| {
        let part = u64::try_from(random.below(1 << 16)).expect("below 1 << 16");
        key << 16 | part
    })
}

/// Picks one fresh adjective-noun pair, with no check against anything
/// already in use - [`mint`] is the only caller, and it is the one that
/// checks.
fn pick(random: &dyn RandomIndex) -> String {
    let adjective = ADJECTIVES[random.below(ADJECTIVES.len())];
    let noun = NOUNS[random.below(NOUNS.len())];
    format!("{adjective}-{noun}")
}

/// Whether `candidate` is free to mint: equal, case-insensitively, to none
/// of `existing` - [`label::eq_ignoring_case`], the one fold
/// `Tree::set_pane_label`'s own uniqueness check and `target.rs::
/// resolve`'s label kind already use, so a mint can never land on a name
/// that only differs from an existing one by case (an exact, case-
/// sensitive comparison would miss, say, an existing label `Quiet-Otter`
/// against a freshly minted `quiet-otter`, since the word lists above are
/// always lowercase but a person's own label is not bound by that).
fn is_free(candidate: &str, existing: &[&str]) -> bool {
    !existing
        .iter()
        .any(|name| label::eq_ignoring_case(name, candidate))
}

/// Mints a name unique, at this moment, among `existing` (R4) - every
/// pane's current name on the whole server (its label if it has one, its
/// generated name otherwise - R7's one namespace; [`crate::tree::Tree::
/// mint_and_assign_pane_name`] is what actually builds this list, from
/// [`crate::pane::Pane::name`]).
///
/// Tries a fresh pair, retrying with another fresh pair while it collides,
/// up to 20 pairs in total (C4: the two lists above give on the order of
/// 10,000 pairs, so a real run of 20 consecutive collisions is not
/// expected on one machine's own open panes). If the 20th pair still
/// collides, falls back to appending `-2`, `-3`, and so on to that last
/// candidate until one is free - unbounded in principle, bounded in
/// practice by the tree's own finite pane count.
pub(crate) fn mint(existing: &[&str], random: &dyn RandomIndex) -> String {
    let mut candidate = pick(random);
    let mut tries = 1;
    while !is_free(&candidate, existing) && tries < 20 {
        candidate = pick(random);
        tries += 1;
    }
    if is_free(&candidate, existing) {
        return candidate;
    }

    let mut suffix = 2;
    loop {
        let suffixed = format!("{candidate}-{suffix}");
        if is_free(&suffixed, existing) {
            return suffixed;
        }
        suffix += 1;
    }
}

/// A deterministic, entropy-free [`RandomIndex`] - pure computation, used
/// only as [`crate::tree::Tree::new`]'s own default so none of the
/// kernel's existing zero-argument call sites need to change. The real,
/// varied source lives in the server (a later task); this one simply
/// cycles through every index in turn, which is enough for `mint`'s own
/// collision-avoidance to still work (a repeated pair is still caught and
/// retried), just never for actual unpredictability.
#[derive(Debug, Default)]
pub(crate) struct DefaultRandom {
    counter: AtomicUsize,
}

impl RandomIndex for DefaultRandom {
    fn below(&self, n: usize) -> usize {
        self.counter.fetch_add(1, Ordering::Relaxed) % n
    }
}

#[cfg(test)]
mod tests {
    use super::{ADJECTIVES, DefaultRandom, NOUNS, RandomIndex, mint};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fake [`RandomIndex`] that answers a fixed, scripted sequence of
    /// values, cycling back to its start once exhausted
    /// (`.claude/rules/testing-rust.md`: "a fake implementing the same
    /// trait ... holding its state in plain fields") - used only by this
    /// module's own tests to drive `mint`'s collision handling
    /// deterministically. An `AtomicUsize`, not a `Cell`, so this still
    /// satisfies [`RandomIndex`]'s own `Send + Sync` bound (`&self`, not
    /// `&mut self` - the same reason `DefaultRandom` above uses one).
    struct FixedRandom {
        values: Vec<usize>,
        next: AtomicUsize,
    }

    impl FixedRandom {
        fn new(values: Vec<usize>) -> Self {
            Self {
                values,
                next: AtomicUsize::new(0),
            }
        }
    }

    impl RandomIndex for FixedRandom {
        fn below(&self, _n: usize) -> usize {
            let index = self.next.fetch_add(1, Ordering::Relaxed) % self.values.len();
            self.values[index]
        }
    }

    #[test]
    fn mint_avoids_every_name_already_in_existing() {
        // Two fresh indices, never used by anything in `existing`.
        let random = FixedRandom::new(vec![0, 0]);
        let existing: Vec<&str> = Vec::new();

        let name = mint(&existing, &random);

        assert_eq!(name, format!("{}-{}", ADJECTIVES[0], NOUNS[0]));
    }

    #[test]
    fn mint_retries_a_single_collision_and_lands_on_a_free_pair() {
        // The first pair collides with `existing`; the second does not.
        let random = FixedRandom::new(vec![0, 0, 1, 1]);
        let existing = [format!("{}-{}", ADJECTIVES[0], NOUNS[0])];
        let existing: Vec<&str> = existing.iter().map(String::as_str).collect();

        let name = mint(&existing, &random);

        assert_eq!(name, format!("{}-{}", ADJECTIVES[1], NOUNS[1]));
    }

    #[test]
    fn mint_matches_an_existing_name_without_regard_to_case() {
        // The word lists are always lowercase, so an existing name that
        // differs only by case still has to be caught - this is the
        // direction `Tree::set_pane_label`'s own uniqueness check does not
        // cover: a generated name is never minted equal to any pane's
        // current name, label included, however that label is cased.
        let random = FixedRandom::new(vec![0, 0, 1, 1]);
        let existing = [format!("{}-{}", ADJECTIVES[0], NOUNS[0]).to_uppercase()];
        let existing: Vec<&str> = existing.iter().map(String::as_str).collect();

        let name = mint(&existing, &random);

        assert_eq!(name, format!("{}-{}", ADJECTIVES[1], NOUNS[1]));
    }

    #[test]
    fn mint_falls_back_to_a_numeric_suffix_after_twenty_collisions() {
        // Every one of the 20 retries picks the same colliding pair (index
        // 0 every time); only the fallback's own `-2` suffix is free.
        let random = FixedRandom::new(vec![0, 0]);
        let base = format!("{}-{}", ADJECTIVES[0], NOUNS[0]);
        let existing = [base.clone()];
        let existing: Vec<&str> = existing.iter().map(String::as_str).collect();

        let name = mint(&existing, &random);

        assert_eq!(name, format!("{base}-2"));
    }

    #[test]
    fn mint_tries_successive_numeric_suffixes_until_one_is_free() {
        let random = FixedRandom::new(vec![0, 0]);
        let base = format!("{}-{}", ADJECTIVES[0], NOUNS[0]);
        let existing = [base.clone(), format!("{base}-2"), format!("{base}-3")];
        let existing: Vec<&str> = existing.iter().map(String::as_str).collect();

        let name = mint(&existing, &random);

        assert_eq!(name, format!("{base}-4"));
    }

    #[test]
    fn default_random_answers_a_value_under_n() {
        let random = DefaultRandom::default();

        for _ in 0..50 {
            assert!(random.below(7) < 7);
        }
    }

    #[test]
    fn default_random_varies_across_calls() {
        let random = DefaultRandom::default();

        let first = random.below(1_000_000);
        let second = random.below(1_000_000);

        assert_ne!(first, second);
    }
}
