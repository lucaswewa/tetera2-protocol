//! `release`: a tag's deliverables, built and checked on this machine (tetera2's ADR-0006).
//!
//! The crate is released by its tag alone: the core, the renderer and the devices depend on it
//! by git tag (tetera2's ADR-0003). The package is released as a tarball. On a fresh clone of the
//! tag, the tag's own xtask checks that the tag names the crate's and the package's version,
//! which the CHANGELOG dates, runs every check as `ci` does, and, only if all of that passed,
//! packs the package with `npm pack`, as `tetera2-protocol-<version>.tgz`, and writes its
//! `SHA256SUMS`. They are copied to `dist/<tag>/`. Publishing them is the owner's: pushing the tag
//! and making the GitHub release.

use std::path::Path;

use sha2::{Digest, Sha256};

use crate::ci::{self, Job, Source};
use crate::exec;
use crate::gate;
use crate::steps::Step;

const TAG: &str = "the tag names the version: the crate's, the package's and the CHANGELOG's";
const PACK: &str = "ts: npm pack";
const SUMS: &str = "checksums: SHA256SUMS";

/// The checksums' file, as `sha256sum` writes it.
pub const SHA256SUMS: &str = "SHA256SUMS";

/// Builds `tag`'s deliverables on a fresh clone of it, into `dist/<tag>/`.
pub fn run(root: &Path, tag: &str) -> Result<(), String> {
    let tag_ref = format!("refs/tags/{tag}");
    ci::git(root, &["rev-parse", "--verify", "--quiet", &tag_ref]).map_err(|_| {
        format!(
            "`{tag}` isn't a tag of this repository: tag the commit first, with the owner's word"
        )
    })?;
    let job = Job::Release(tag.to_owned());
    let finished = ci::on_clone(root, &tag_ref, &Source::Given(tag.to_owned()), &job)?;
    if finished.failed > 0 {
        return Err(format!(
            "release {tag} failed: {} of {} steps; nothing was copied to dist/",
            finished.failed, finished.steps
        ));
    }

    let from = finished.clone.join("dist");
    let to = root.join("dist").join(tag);
    if to.exists() {
        std::fs::remove_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&from).map_err(|e| format!("{}: {e}", from.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_file() {
            let name = path.file_name().ok_or("a file without a name")?;
            std::fs::copy(&path, to.join(name)).map_err(|e| format!("{}: {e}", path.display()))?;
            files.push(name.to_string_lossy().into_owned());
        }
    }
    files.sort();
    let summary = finished.out.join("summary.md");
    println!("==> {tag}'s deliverables, in {}:", to.display());
    for file in &files {
        println!("      {file}");
    }
    println!(
        "==> To publish them, with the owner's word:\n\
         \x20     git push origin {tag}, which releases the crate\n\
         \x20     then make the GitHub release of {tag} with these files, and its summary,\n\
         \x20     {}, as its notes",
        summary.display()
    );
    Ok(())
}

/// Inside the clone: every step of the release, recorded in `out` for the xtask that cloned it.
pub fn in_clone(root: &Path, out: &Path, tag: &str) -> Result<(), String> {
    let (tag_root, tag_name) = (root.to_owned(), tag.to_owned());
    let mut steps = vec![Step::check(TAG, move || check_tag(&tag_root, &tag_name))];
    steps.extend(ci::install_and_checks(root));

    let dist = root.join("dist");
    std::fs::create_dir_all(&dist).map_err(|e| format!("{}: {e}", dist.display()))?;
    // `prepack` builds the package first (ts/package.json).
    let mut pack = exec::npm();
    pack.current_dir(root.join("ts"))
        .args(["pack", "--pack-destination"])
        .arg(&dist);
    // A release is packed only from a commit that passed everything.
    let mut packing = Step::run(PACK, pack);
    packing.needs = steps.iter().map(|step| step.name.clone()).collect();
    steps.push(packing);
    let tarball = tarball(tag.strip_prefix('v').unwrap_or(tag));
    steps.push(Step::check(SUMS, move || write_sums(&dist, &[tarball])).needing(PACK));
    ci::record(steps, out)
}

/// The tarball `npm pack` makes of the package at `version`: the scope's `@` dropped, its `/` a
/// `-`.
fn tarball(version: &str) -> String {
    format!("tetera2-protocol-{version}.tgz")
}

/// The tag must be `v` and the version, which the crate and the package share: the tarball is
/// named for it. The CHANGELOG must date it.
fn check_tag(root: &Path, tag: &str) -> Result<(), String> {
    // Cargo.lock as Cargo wrote it, which every `--locked` step, the commit's xtask's build
    // first, holds to Cargo.toml.
    let lock =
        std::fs::read_to_string(root.join("Cargo.lock")).map_err(|e| format!("Cargo.lock: {e}"))?;
    let crate_version = gate::locked_version(&lock, "tetera2-protocol")
        .ok_or("Cargo.lock has no tetera2-protocol of the workspace's own")?;
    let package_version = package_version(&root.join("ts"))?;
    versions_match(tag, &crate_version, &package_version)?;
    let changelog = std::fs::read_to_string(root.join("CHANGELOG.md"))
        .map_err(|e| format!("CHANGELOG.md: {e}"))?;
    changelog_dates(&changelog, &crate_version)
}

/// The CHANGELOG must have the version's section, dated, as Keep a Changelog heads it:
/// `## [0.1.0] - 2026-12-19`.
fn changelog_dates(changelog: &str, version: &str) -> Result<(), String> {
    let heading = format!("## [{version}] - ");
    let dated = changelog
        .lines()
        .filter_map(|line| line.strip_prefix(&heading))
        .any(is_date);
    if dated {
        Ok(())
    } else {
        Err(format!(
            "CHANGELOG.md has no section for {version}: `{heading}` then its date, YYYY-MM-DD"
        ))
    }
}

/// A date as `YYYY-MM-DD`: digits, with a dash after the year and the month.
fn is_date(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

fn versions_match(tag: &str, crate_version: &str, package_version: &str) -> Result<(), String> {
    if crate_version != package_version {
        return Err(format!(
            "the crate is {crate_version} (Cargo.toml) and the package {package_version} \
             (ts/package.json): they must be one version"
        ));
    }
    if tag == format!("v{crate_version}") {
        Ok(())
    } else {
        Err(format!(
            "the tag {tag} isn't v{crate_version}, the crate's and the package's version"
        ))
    }
}

/// The package's version, as npm reads it from `package.json` in `ts`.
fn package_version(ts: &Path) -> Result<String, String> {
    let output = exec::npm()
        .current_dir(ts)
        .args(["pkg", "get", "version"])
        .output()
        .map_err(|e| format!("npm pkg get version: {e}"))?;
    // npm writes it as JSON: `"0.1.0"`, or `{}` when there is none.
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim()
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .filter(|version| !version.is_empty() && !version.contains('"'))
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("ts/package.json has no version: npm said {}", text.trim()))
}

/// Writes `SHA256SUMS` beside the deliverables in `dist`, as `sha256sum` writes it. `dist` must
/// hold the `deliverables` and nothing else.
fn write_sums(dist: &Path, deliverables: &[String]) -> Result<(), String> {
    let mut names: Vec<String> = std::fs::read_dir(dist)
        .map_err(|e| format!("{}: {e}", dist.display()))?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != SHA256SUMS)
        .collect();
    names.sort();
    let mut expected = deliverables.to_vec();
    expected.sort();
    if names != expected {
        return Err(format!(
            "{} holds [{}], not the deliverables [{}]",
            dist.display(),
            names.join(", "),
            expected.join(", ")
        ));
    }
    let mut sums = String::new();
    for name in &names {
        let bytes = std::fs::read(dist.join(name)).map_err(|e| format!("{name}: {e}"))?;
        sums += &format!("{}  {name}\n", sha256(&bytes));
    }
    std::fs::write(dist.join(SHA256SUMS), sums).map_err(|e| format!("{SHA256SUMS}: {e}"))
}

/// The SHA-256 of `bytes`, in lower-case hex.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(test: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tetera2-protocol-xtask-release-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_tag_must_name_the_version() {
        assert_eq!(versions_match("v0.3.1", "0.3.1", "0.3.1"), Ok(()));
        assert!(
            versions_match("v0.3.2", "0.3.1", "0.3.1")
                .unwrap_err()
                .contains("isn't v0.3.1")
        );
        assert!(versions_match("0.3.1", "0.3.1", "0.3.1").is_err());
    }

    #[test]
    fn the_crate_and_the_package_share_one_version() {
        assert!(
            versions_match("v0.3.1", "0.3.1", "0.3.0")
                .unwrap_err()
                .contains("must be one version")
        );
    }

    #[test]
    fn the_changelog_must_date_the_version() {
        let changelog = "# Changelog\n\n## [Unreleased]\n\n## [0.3.1] - 2026-12-19\n\n### Added\n";
        assert_eq!(changelog_dates(changelog, "0.3.1"), Ok(()));
        for (changelog, version) in [
            (changelog, "0.3.0"),
            ("## [Unreleased]\n", "0.3.1"),
            ("## [0.3.1]\n", "0.3.1"),
            ("## [0.3.1] - soon\n", "0.3.1"),
            ("## [0.3.1] - 2026-12-1\n", "0.3.1"),
            ("## [0.3.1] - 2026/12/19\n", "0.3.1"),
            ("### [0.3.1] - 2026-12-19\n", "0.3.1"),
            ("## [0.3.10] - 2026-12-19\n", "0.3.1"),
        ] {
            assert!(
                changelog_dates(changelog, version)
                    .unwrap_err()
                    .contains("no section for"),
                "{changelog:?}"
            );
        }
    }

    #[test]
    fn the_package_s_version_is_read_as_npm_reads_it() {
        let ts = folder("package");
        std::fs::write(
            ts.join("package.json"),
            "{ \"name\": \"@tetera2/protocol\", \"version\": \"0.3.1\" }\n",
        )
        .unwrap();
        assert_eq!(package_version(&ts), Ok("0.3.1".into()));
        std::fs::write(
            ts.join("package.json"),
            "{ \"name\": \"@tetera2/protocol\" }\n",
        )
        .unwrap();
        assert!(package_version(&ts).unwrap_err().contains("no version"));
        std::fs::remove_dir_all(&ts).unwrap();
    }

    #[test]
    fn the_tarball_is_named_as_npm_names_it() {
        assert_eq!(tarball("0.3.1"), "tetera2-protocol-0.3.1.tgz");
    }

    #[test]
    fn checksums_cover_every_deliverable() {
        let dist = folder("sums");
        std::fs::write(dist.join("b.tgz"), b"abc").unwrap();
        std::fs::write(dist.join("a.tgz"), b"").unwrap();
        std::fs::create_dir(dist.join("not-a-file")).unwrap();
        let both = ["b.tgz".to_owned(), "a.tgz".to_owned()];
        write_sums(&dist, &both).unwrap();
        // Written twice, SHA256SUMS doesn't list itself.
        write_sums(&dist, &both).unwrap();
        let sums = std::fs::read_to_string(dist.join(SHA256SUMS)).unwrap();
        assert_eq!(
            sums,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  a.tgz\n\
             ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  b.tgz\n"
        );
        std::fs::remove_dir_all(&dist).unwrap();
    }

    #[test]
    fn a_missing_or_a_stray_file_is_refused() {
        let dist = folder("stray");
        assert!(write_sums(&dist, &["a.tgz".to_owned()]).is_err());
        std::fs::write(dist.join("a.tgz"), b"").unwrap();
        std::fs::write(dist.join("stray.txt"), b"").unwrap();
        assert!(
            write_sums(&dist, &["a.tgz".to_owned()])
                .unwrap_err()
                .contains("stray.txt")
        );
        std::fs::remove_dir_all(&dist).unwrap();
    }
}
