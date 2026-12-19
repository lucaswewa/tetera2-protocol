//! The gate: every check, in the order a failure is cheapest to find (tetera2's ADR-0006).
//! `cargo xtask gate` runs it on the working tree; `cargo xtask ci` runs it on a fresh clone of
//! a commit.

use std::path::Path;
use std::process::Command;

use crate::exec;
use crate::steps::{self, Step};

/// The workspace's own packages: the only ones in `Cargo.lock` without a source.
const MEMBERS: [&str; 2] = ["tetera2-protocol", "xtask"];

/// The gate's steps for the repository at `root`. Each of the package's steps' names starts with
/// `ts:`.
pub fn checks(root: &Path) -> Vec<Step> {
    let ts = root.join("ts");
    let cargo = |args: &[&str]| {
        let mut command = Command::new("cargo");
        command.current_dir(root).args(args);
        command
    };
    let npm = |script: &str| {
        let mut command = exec::npm();
        command.current_dir(&ts).args(["run", script]);
        command
    };
    let lock_root = root.to_owned();

    vec![
        Step::check("lockfiles: nothing from a local checkout", move || {
            check_lockfiles(&lock_root)
        }),
        Step::run("cargo fmt", cargo(&["fmt", "--all", "--check"])),
        Step::run(
            "cargo clippy",
            cargo(&[
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ]),
        ),
        Step::run("cargo test", cargo(&["test", "--workspace", "--locked"])),
        // The renderer uses the crate in the page (CLAUDE.md, The contract).
        Step::run(
            "cargo build: the crate, for wasm32-unknown-unknown",
            cargo(&[
                "build",
                "--package",
                "tetera2-protocol",
                "--target",
                "wasm32-unknown-unknown",
                "--locked",
            ]),
        ),
        // The codec and meshes in the renderer's wasm, under Node
        // (docs/adr/0001-the-mesh-codec.md), in the test runner that `.cargo/config.toml` names.
        // Only their tests: the others read files, or use proptest, natively.
        Step::run(
            "cargo test: the codec and meshes, in wasm under Node",
            cargo(&[
                "test",
                "--package",
                "tetera2-protocol",
                "--target",
                "wasm32-unknown-unknown",
                "--test",
                "codec",
                "--test",
                "codec_version",
                "--test",
                "mesh",
                "--locked",
            ]),
        )
        .needing("cargo build: the crate, for wasm32-unknown-unknown"),
        // Errors only, as in tetera2.
        Step::run(
            "cargo deny: licences, advisories, sources",
            cargo(&["deny", "--locked", "--log-level", "error", "check"]),
        ),
        Step::run("ts: lint", npm("lint")),
        Step::run("ts: typecheck", npm("typecheck")),
        Step::run("ts: tests", npm("test")),
    ]
}

/// Runs the gate on the working tree, stopping at the first failure.
pub fn run(root: &Path) -> Result<(), String> {
    steps::on_terminal(checks(root))?;
    println!("==> the gate passed");
    Ok(())
}

/// Refuses lockfiles that point outside the repository: a `[patch]` or `file:` dependency left
/// from working on two repositories at once (tetera2's ADR-0003).
fn check_lockfiles(root: &Path) -> Result<(), String> {
    let cargo =
        std::fs::read_to_string(root.join("Cargo.lock")).map_err(|e| format!("Cargo.lock: {e}"))?;
    let local = local_cargo_packages(&cargo);
    if !local.is_empty() {
        return Err(format!(
            "Cargo.lock has packages from a local folder, through a [patch]: {}",
            local.join(", ")
        ));
    }
    let npm = std::fs::read_to_string(root.join("ts").join("package-lock.json"))
        .map_err(|e| format!("ts/package-lock.json: {e}"))?;
    if let Some(line) = local_npm_package(&npm) {
        return Err(format!(
            "ts/package-lock.json has a package from a local folder: {line}"
        ));
    }
    Ok(())
}

/// The packages of a `Cargo.lock` without a source that aren't the workspace's own.
fn local_cargo_packages(lock: &str) -> Vec<String> {
    lock.split("[[package]]")
        .skip(1)
        .filter(|package| {
            !package
                .lines()
                .any(|l| l.trim_start().starts_with("source = "))
        })
        .filter_map(|package| field(package, "name"))
        .filter(|name| !MEMBERS.contains(&name.as_str()))
        .collect()
}

/// The version of the workspace's own package `name`, as `Cargo.lock` records it.
pub fn locked_version(lock: &str, name: &str) -> Option<String> {
    lock.split("[[package]]")
        .skip(1)
        .filter(|package| field(package, "name").as_deref() == Some(name))
        .find(|package| field(package, "source").is_none())
        .and_then(|package| field(package, "version"))
}

/// The value of a `Cargo.lock` package's field `key`, without its quotes.
fn field(package: &str, key: &str) -> Option<String> {
    package.lines().find_map(|l| {
        let value = l.trim_start().strip_prefix(key)?.strip_prefix(" = ")?;
        Some(value.trim_matches('"').to_owned())
    })
}

/// The first line of a `package-lock.json` that installs from a local folder.
fn local_npm_package(lock: &str) -> Option<String> {
    lock.lines()
        .map(str::trim)
        .find(|l| l.starts_with("\"resolved\": \"file:") || l.starts_with("\"link\": true"))
        .map(ToOwned::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"
[[package]]
name = "serde"
version = "1.0.228"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "tetera2-protocol"
version = "0.3.1"

[[package]]
name = "xtask"
version = "0.3.1"

[[package]]
name = "teta-wot"
version = "0.2.0"
"#;

    #[test]
    fn packages_from_a_patch_are_found() {
        assert_eq!(local_cargo_packages(LOCK), vec!["teta-wot".to_owned()]);
    }

    #[test]
    fn the_workspace_s_versions_are_read_from_the_lock() {
        assert_eq!(
            locked_version(LOCK, "tetera2-protocol"),
            Some("0.3.1".into())
        );
        // A package from a registry isn't the workspace's.
        assert_eq!(locked_version(LOCK, "serde"), None);
        assert_eq!(locked_version(LOCK, "nothing"), None);
    }

    #[test]
    fn npm_packages_from_a_folder_are_found() {
        let clean = r#"{ "node_modules/vitest": { "resolved": "https://registry.npmjs.org/vitest/-/vitest-5.1.2.tgz" } }"#;
        assert_eq!(local_npm_package(clean), None);
        let local = "{\n  \"node_modules/@tetera2/render\": {\n    \"resolved\": \"file:../../tetera2-render/pkg\"\n  }\n}";
        assert!(local_npm_package(local).is_some());
    }
}
