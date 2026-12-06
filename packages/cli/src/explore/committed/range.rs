//! npm version ranges (node-semver's grammar) as the versions they allow: alternatives (`||`) of comparator sets,
//! with caret, tilde, hyphen and X ranges, partial versions and prerelease tags (which bound as their release).

/// A version: major, minor and patch.
pub(in crate::explore) type Version = [u64; 3];

/// Past every version.
const END: Version = [u64::MAX; 3];

/// How the versions a range allows compare with the versions wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::explore) enum Fit {
    /// Every one is wanted.
    Within,
    /// None is wanted, and some are older than every wanted one.
    Below,
    /// None is wanted, and all are newer than every wanted one.
    Above,
}

/// The versions `range` allows, as intervals from a lowest version up to (not including) a highest; none when it
/// isn't a range of versions (a tag such as `latest`, a path, a URL, `workspace:*`).
pub(super) fn parse(range: &str) -> Option<Vec<(Version, Version)>> {
    range.split("||").map(alternative).collect()
}

/// How the versions `allowed` compare with those from `low` up to before `high`: none when some are wanted and some
/// aren't (or it allows none).
pub(super) fn fit(allowed: &[(Version, Version)], low: Version, high: Version) -> Option<Fit> {
    let allowed: Vec<&(Version, Version)> = allowed.iter().filter(|(from, to)| from < to).collect();
    if allowed.is_empty() {
        return None;
    }
    if allowed.iter().all(|(from, to)| *from >= low && *to <= high) {
        Some(Fit::Within)
    } else if allowed.iter().all(|(from, to)| *to <= low || *from >= high) {
        Some(if allowed.iter().any(|(_, to)| *to <= low) {
            Fit::Below
        } else {
            Fit::Above
        })
    } else {
        None
    }
}

/// The version after `version`: its patch, plus one.
pub(super) fn next(version: Version) -> Version {
    [version[0], version[1], version[2].saturating_add(1)]
}

/// One alternative: a hyphen range (`1.2 - 3`) or comparators that must all hold (`>=5.4 <7`).
fn alternative(text: &str) -> Option<(Version, Version)> {
    let text = text.trim();
    if let Some((from, to)) = text.split_once(" - ") {
        let (from, to) = (partial(from.trim())?, partial(to.trim())?);
        return Some((lowest(&from), after(&to)));
    }
    // An operator may stand apart from its version (`>= 5.4`).
    let mut comparators: Vec<String> = Vec::new();
    for token in text.split_whitespace() {
        match comparators.last_mut() {
            Some(last) if last.chars().all(|character| "<>=~^".contains(character)) => last.push_str(token),
            _ => comparators.push(token.to_owned()),
        }
    }
    comparators.iter().try_fold(([0; 3], END), |(from, to), comparator| {
        let (low, high) = comparator_interval(comparator)?;
        Some((from.max(low), to.min(high)))
    })
}

/// The versions one comparator allows.
fn comparator_interval(comparator: &str) -> Option<(Version, Version)> {
    let operator_length = comparator.len() - comparator.trim_start_matches(['<', '>', '=', '~', '^']).len();
    let (operator, version) = comparator.split_at(operator_length);
    let parts = partial(version)?;
    let (low, high) = (lowest(&parts), after(&parts));
    // Versions bound as their release, but a bound below a prerelease (`<7.0.0-beta.2`) allows that release's earlier
    // prereleases (`7.0.0-beta.1`): it bounds as the release itself does from above.
    let prerelease = version.contains('-');
    Some(match operator {
        "" | "=" => (low, high),
        ">=" => (low, END),
        ">" => (high, END),
        "<" if prerelease => ([0; 3], high),
        "<" => ([0; 3], low),
        "<=" => ([0; 3], high),
        "~" | "~>" => match parts.as_slice() {
            [] | [_] => (low, high),
            [major, minor, ..] => (low, [*major, minor + 1, 0]),
        },
        "^" => match parts.as_slice() {
            [] => (low, END),
            [major, ..] if *major > 0 => (low, [major + 1, 0, 0]),
            [_] => (low, [1, 0, 0]),
            [_, minor, ..] if *minor > 0 => (low, [0, minor + 1, 0]),
            [_, _] => (low, [0, 1, 0]),
            [_, _, patch] => (low, [0, 0, patch + 1]),
            _ => return None,
        },
        _ => return None,
    })
}

/// The numbers a version gives, up to its first wildcard (`1.2.x` is `[1, 2]`, `*` none): none when it isn't a
/// version. A prerelease or build tag is left off.
fn partial(version: &str) -> Option<Vec<u64>> {
    let version = version.trim().trim_start_matches(['v', '=']);
    let version = version.split(['-', '+']).next().unwrap_or_default();
    if version.is_empty() {
        return Some(Vec::new());
    }
    let mut parts = Vec::new();
    for part in version.split('.') {
        if matches!(part, "x" | "X" | "*") {
            break;
        }
        parts.push(part.parse().ok()?);
    }
    (parts.len() <= 3).then_some(parts)
}

/// The lowest version `parts` allows.
fn lowest(parts: &[u64]) -> Version {
    let mut version = [0; 3];
    version[..parts.len()].copy_from_slice(parts);
    version
}

/// The first version past those `parts` allows: `1.2` is followed by `1.3.0`, `1.2.3` by `1.2.4`, nothing by the end.
fn after(parts: &[u64]) -> Version {
    match parts {
        [] => END,
        [major] => [major + 1, 0, 0],
        [major, minor] => [*major, minor + 1, 0],
        [major, minor, patch, ..] => [*major, *minor, patch + 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_allow_the_versions_node_semver_says() {
        let allowed = |range: &str| parse(range);
        let typescript = |range: &str| fit(&allowed(range).unwrap(), [5, 0, 0], [7, 0, 0]);
        assert_eq!(typescript("^5.4.2"), Some(Fit::Within));
        assert_eq!(typescript("~6.0"), Some(Fit::Within));
        assert_eq!(typescript("5.x"), Some(Fit::Within));
        assert_eq!(typescript("6.0.2"), Some(Fit::Within));
        assert_eq!(typescript("^7.0.1-dev.1"), Some(Fit::Above));
        assert_eq!(typescript(">6"), Some(Fit::Above));
        assert_eq!(typescript("<8 >=7"), Some(Fit::Above));
        assert_eq!(typescript(">= 7.0.0"), Some(Fit::Above));
        assert_eq!(typescript("4.9.5"), Some(Fit::Below));
        assert_eq!(typescript("<5 || >=7"), Some(Fit::Below));
        assert_eq!(typescript("^5 || ^6"), Some(Fit::Within));
        assert_eq!(typescript("5.0.0 - 6"), Some(Fit::Within));
        // `7.0.0-beta.1` is below `7.0.0-beta.2`, and is TypeScript 7.
        assert_eq!(typescript(">=5.0.0 <7.0.0-beta.2"), None);
        // Some allowed versions are wanted and some aren't: the range alone can't say.
        assert_eq!(typescript(">=5.4 <8"), None);
        assert_eq!(typescript("*"), None);
        assert_eq!(typescript("^4.9 || ^5"), None);
        for tag in ["latest", "workspace:*", "file:../ts", "github:microsoft/TypeScript", "1.2.3.4"] {
            assert_eq!(allowed(tag), None, "{tag}");
        }
        let nest = |range: &str| fit(&allowed(range).unwrap(), [9, 3, 0], END);
        assert_eq!(nest("^8.4.7"), Some(Fit::Below));
        assert_eq!(nest("^9.0.0"), None);
        assert_eq!(nest("^10.4.1"), Some(Fit::Within));
        assert_eq!(nest("~9.2.0"), Some(Fit::Below));
        assert_eq!(nest("^0.9.0"), Some(Fit::Below));
    }
}
