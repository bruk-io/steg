//! Which build of steg this is, and which of a client and a server was built first.
//!
//! The values come from the build script (`build.rs`), so the app, the CLI and the server
//! built together, which all link this crate, report the same ones.

use std::borrow::Cow;
use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

/// What tells one build of steg from another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildIdentity {
    /// The source commit, empty when the source was not a git checkout.
    pub commit: Cow<'static, str>,
    /// Whether the source had uncommitted changes.
    pub changed: bool,
    /// When it was built, in milliseconds since 1970.
    pub built: u64,
}

/// The identity of this build.
pub const BUILD: BuildIdentity = BuildIdentity {
    commit: Cow::Borrowed(env!("STEG_BUILD_COMMIT")),
    changed: matches!(env!("STEG_BUILD_CHANGED").as_bytes(), b"true"),
    built: match u64::from_str_radix(env!("STEG_BUILD_TIME"), 10) {
        Ok(built) => built,
        Err(_) => panic!("the build script gives the build time as a whole number"),
    },
};

/// How a server's build stands to a client's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerAge {
    Same,
    ServerOlder,
    ServerNewer,
}

/// Which side is older. A server that gives no identity predates every client that has one.
///
/// Two identities are the same build when their commits match and neither has uncommitted
/// changes, or when all of them match. Otherwise the side built earlier is the older; two
/// built at the same time count as the same, since neither is earlier.
#[must_use]
pub fn compare_builds(client: &BuildIdentity, server: Option<&BuildIdentity>) -> ServerAge {
    let Some(server) = server else {
        return ServerAge::ServerOlder;
    };
    let same_clean_commit = !client.commit.is_empty()
        && client.commit == server.commit
        && !client.changed
        && !server.changed;
    if same_clean_commit {
        return ServerAge::Same;
    }
    match server.built.cmp(&client.built) {
        Ordering::Less => ServerAge::ServerOlder,
        Ordering::Equal => ServerAge::Same,
        Ordering::Greater => ServerAge::ServerNewer,
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::{BuildIdentity, ServerAge, compare_builds};

    fn build(commit: &'static str, changed: bool, built: u64) -> BuildIdentity {
        BuildIdentity {
            commit: Cow::Borrowed(commit),
            changed,
            built,
        }
    }

    #[test]
    fn the_same_clean_commit_is_the_same_build_whenever_it_was_built() {
        let client = build("abc", false, 2);
        let server = build("abc", false, 1);
        assert_eq!(compare_builds(&client, Some(&server)), ServerAge::Same);
    }

    #[test]
    fn the_same_commit_with_changes_built_at_two_times_is_told_apart_by_time() {
        let client = build("abc", true, 2);
        let server = build("abc", true, 1);
        assert_eq!(
            compare_builds(&client, Some(&server)),
            ServerAge::ServerOlder
        );
    }

    #[test]
    fn changes_on_one_side_only_are_told_apart_by_time() {
        let client = build("abc", false, 1);
        let server = build("abc", true, 2);
        assert_eq!(
            compare_builds(&client, Some(&server)),
            ServerAge::ServerNewer
        );
    }

    #[test]
    fn the_same_identity_with_changes_is_the_same_build() {
        let client = build("abc", true, 1);
        assert_eq!(compare_builds(&client, Some(&client)), ServerAge::Same);
    }

    #[test]
    fn empty_commits_never_match_by_commit_alone() {
        let client = build("", false, 2);
        let server = build("", false, 1);
        assert_eq!(
            compare_builds(&client, Some(&server)),
            ServerAge::ServerOlder
        );
    }

    #[test]
    fn a_server_with_no_identity_is_older() {
        let client = build("abc", false, 1);
        assert_eq!(compare_builds(&client, None), ServerAge::ServerOlder);
    }

    #[test]
    fn the_side_built_earlier_is_the_older() {
        let earlier = build("abc", false, 1);
        let later = build("def", false, 2);
        assert_eq!(
            compare_builds(&later, Some(&earlier)),
            ServerAge::ServerOlder
        );
        assert_eq!(
            compare_builds(&earlier, Some(&later)),
            ServerAge::ServerNewer
        );
    }

    #[test]
    fn different_commits_built_at_the_same_time_count_as_the_same() {
        let client = build("abc", false, 1);
        let server = build("def", false, 1);
        assert_eq!(compare_builds(&client, Some(&server)), ServerAge::Same);
    }
}
