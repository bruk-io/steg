//! Stamps the build identity (`src/build_info.rs`) into `steg-sdk`: the source commit, whether
//! the source had uncommitted changes, and when it was built. Outside a checkout, or with no
//! `git`, the commit is empty and nothing fails.

#![expect(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "a build script runs at build time, outside the sdk's code, and has to run git and \
              read the clock"
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    let commit = git(&root, &["rev-parse", "HEAD"]).unwrap_or_default();
    let changed = !commit.is_empty()
        && git(&root, &["status", "--porcelain"]).is_some_and(|status| !status.is_empty());
    let built = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    println!("cargo:rustc-env=STEG_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=STEG_BUILD_CHANGED={changed}");
    println!("cargo:rustc-env=STEG_BUILD_TIME={built}");

    // Only paths that exist are named: cargo treats a missing one as always changed. The index
    // is not watched, so that nothing here reruns the script by itself.
    let sources = ["crates", "third_party", "Cargo.toml", "Cargo.lock"].map(|p| root.join(p));
    for path in sources.into_iter().chain(git_paths(&root)) {
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}

/// The files of the repository that a commit or a change of branch writes. `git` says where each
/// is, since a worktree keeps them in two places.
fn git_paths(root: &Path) -> Vec<PathBuf> {
    let path_of =
        |name: &str| git(root, &["rev-parse", "--git-path", name]).map(|path| root.join(path));
    let mut paths: Vec<PathBuf> = ["HEAD", "logs/HEAD"]
        .into_iter()
        .filter_map(path_of)
        .collect();
    if let Some(branch) = git(root, &["symbolic-ref", "-q", "HEAD"]) {
        match path_of(&branch) {
            Some(loose) if loose.exists() => paths.push(loose),
            _ => paths.extend(path_of("packed-refs")),
        }
    }
    paths
}

/// What `git` prints for `args` in `root`, or nothing when there is no `git` or it fails.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        // So that `status` does not rewrite the index.
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
