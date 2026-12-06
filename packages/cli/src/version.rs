//! The version this executable reports (`projections --version`).
//!
//! A build of a release's commit reports the release (`0.3.3`). Any other
//! commit reports `<next>-dev.<commit>` (`0.3.4-dev.57230f1`): the release it
//! leads to, so it sorts after the last release, and the seven-character commit
//! it was built from. `npm run tools -- install` packs the SDK and the VS Code
//! extension with the same scheme (`devVersion` in `tools/cli/src/lib/install.ts`),
//! adding `.dirty.<timestamp>` for uncommitted changes. A build without Git, such
//! as one from a source archive, reports the crate's version.
//!
//! `build.rs` includes this module to compute [`crate::VERSION`]; its
//! functions read nothing themselves.

/// The release a development build of `version` leads to: `next` when given
/// (`PROJECTIONS_NEXT_VERSION`), else the patch after `version`, or `version`'s
/// own release when it is a prerelease (`0.4.0-rc.1` leads to `0.4.0`).
pub fn next_version(version: &str, next: Option<&str>) -> Result<String, String> {
    if let Some(next) = next {
        return release_parts(next)
            .filter(|_| !next.contains(['-', '+']))
            .map(|_| next.to_owned())
            .ok_or_else(|| format!("PROJECTIONS_NEXT_VERSION must be MAJOR.MINOR.PATCH, not {next:?}"));
    }
    let [major, minor, patch] = release_parts(version).ok_or_else(|| format!("Not a version: {version:?}"))?;
    // Only a prerelease (`-` before any `+build`) leads to its own release; build metadata doesn't order versions.
    let prerelease = version.split('+').next().is_some_and(|release| release.contains('-'));
    Ok(if prerelease {
        format!("{major}.{minor}.{patch}")
    } else {
        format!("{major}.{minor}.{}", patch + 1)
    })
}

/// `<next>-dev.<commit>`. An all-digit commit would be a numeric prerelease
/// identifier, which can't have a leading zero, so it gets `git describe`'s
/// `g` prefix.
pub fn dev_version(next: &str, commit: &str) -> String {
    let id = if commit.bytes().all(|byte| byte.is_ascii_digit()) {
        format!("g{commit}")
    } else {
        commit.to_owned()
    };
    format!("{next}-dev.{id}")
}

/// What a build of `version` reports, given the commit it was built from
/// (`None` without Git), that commit's tags, and `PROJECTIONS_NEXT_VERSION`.
/// A commit tagged `v<version>` or `<version>` is the release.
pub fn reported(version: &str, commit: Option<&str>, tags: &[&str], next: Option<&str>) -> Result<String, String> {
    match commit {
        Some(commit) if !tags.iter().any(|tag| tag.strip_prefix('v').unwrap_or(tag) == version) => {
            Ok(dev_version(&next_version(version, next)?, commit))
        }
        _ => Ok(version.to_owned()),
    }
}

/// `MAJOR.MINOR.PATCH` of a version, ignoring any prerelease or build suffix.
fn release_parts(version: &str) -> Option<[u64; 3]> {
    let release = version.split(['-', '+']).next()?;
    let parts: Vec<u64> = release
        .split('.')
        .map(|part| {
            // SemVer numbers have no leading zeros.
            if !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) && (part == "0" || !part.starts_with('0')) {
                part.parse().ok()
            } else {
                None
            }
        })
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_development_build_reports_the_next_patch_and_its_commit() {
        assert_eq!(reported("0.3.3", Some("57230f1"), &[], None).unwrap(), "0.3.4-dev.57230f1");
        // Another tag on the commit isn't this release.
        assert_eq!(reported("0.3.3", Some("57230f1"), &["v0.3.2"], None).unwrap(), "0.3.4-dev.57230f1");
        assert_eq!(reported("0.4.0-rc.1", Some("a1b2c3d"), &[], None).unwrap(), "0.4.0-dev.a1b2c3d");
        assert_eq!(reported("0.3.3", Some("0123456"), &[], None).unwrap(), "0.3.4-dev.g0123456");
        // Build metadata isn't a prerelease, so it still leads to the next patch.
        assert_eq!(reported("0.3.3+build", Some("57230f1"), &[], None).unwrap(), "0.3.4-dev.57230f1");
        assert_eq!(
            reported("0.4.0-rc.1+build", Some("a1b2c3d"), &[], None).unwrap(),
            "0.4.0-dev.a1b2c3d"
        );
    }

    #[test]
    fn a_release_build_or_one_without_git_reports_the_release() {
        assert_eq!(reported("0.3.3", Some("57230f1"), &["v0.3.3"], None).unwrap(), "0.3.3");
        assert_eq!(reported("0.3.3", Some("57230f1"), &["0.3.3"], None).unwrap(), "0.3.3");
        assert_eq!(reported("0.3.3", None, &[], None).unwrap(), "0.3.3");
    }

    #[test]
    fn the_next_release_can_be_named() {
        assert_eq!(reported("0.3.3", Some("57230f1"), &[], Some("0.4.0")).unwrap(), "0.4.0-dev.57230f1");
        assert!(next_version("0.3.3", Some("0.4")).is_err());
        assert!(next_version("0.3.3", Some("0.4.0-rc.1")).is_err());
        assert!(next_version("0.3.3", Some("0.04.0")).is_err());
    }

    #[test]
    fn this_build_reports_its_release_or_a_development_version_of_it() {
        let version = crate::VERSION;
        assert!(version == env!("CARGO_PKG_VERSION") || version.contains("-dev."), "{version}");
    }
}
