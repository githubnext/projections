//! npm version ranges (node-semver's grammar) as the versions they allow: alternatives (`||`) of comparator sets,
//! with caret, tilde, hyphen and X ranges, partial versions and prereleases. A version is a point that orders a
//! release's prereleases, all together, just below the release: precise enough to tell TypeScript 7's prereleases from
//! TypeScript 6, and conservative (allowing more) wherever prereleases of one release must be told apart.

/// A release: major, minor and patch.
pub(in crate::explore) type Version = [u64; 3];

/// A version as a point: major, minor, patch, then 0 for its release's prereleases, 1 for the release itself and 2 for
/// just past it.
pub(super) type Point = [u64; 4];

/// Past every version.
const END: Point = [u64::MAX; 4];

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

/// The versions `range` allows, as intervals from a lowest point up to (not including) a highest; none when it isn't
/// a range of versions (a tag such as `latest`, a path, a URL, `workspace:*`).
pub(super) fn parse(range: &str) -> Option<Vec<(Point, Point)>> {
    range.split("||").map(alternative).collect()
}

/// A version as written in a lockfile (`5.9.3`, `7.0.0-dev.1`, `1.2.3+build`), as a point.
pub(super) fn exact(version: &str) -> Option<Point> {
    let (parts, prerelease) = partial(version)?;
    let [major, minor, patch] = <[u64; 3]>::try_from(parts.as_slice()).ok()?;
    Some([major, minor, patch, u64::from(!prerelease)])
}

/// The interval holding just `point`.
pub(super) fn at(point: Point) -> (Point, Point) {
    (point, [point[0], point[1], point[2], point[3] + 1])
}

/// How the versions `allowed` compare with the releases from `low` up to before `high`, prereleases of `low` included
/// and of `high` not: none when some are wanted and some aren't (or it allows none).
pub(super) fn fit(allowed: &[(Point, Point)], low: Version, high: Version) -> Option<Fit> {
    let point = |version: Version| [version[0], version[1], version[2], 0];
    let (low, high) = (point(low), if high == [u64::MAX; 3] { END } else { point(high) });
    let allowed: Vec<&(Point, Point)> = allowed.iter().filter(|(from, to)| from < to).collect();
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

/// One alternative: a hyphen range (`1.2 - 3`) or comparators that must all hold (`>=5.4 <7`). One that names a
/// prerelease allows prereleases next to its bounds, as node-semver does.
fn alternative(text: &str) -> Option<(Point, Point)> {
    let text = text.trim();
    if let Some((from, to)) = text.split_once(" - ") {
        let (from, to) = (partial(from.trim())?, partial(to.trim())?);
        return Some((lowest(&from), highest(&to)));
    }
    let prereleases = text.contains('-');
    // An operator may stand apart from its version (`>= 5.4`).
    let mut comparators: Vec<String> = Vec::new();
    for token in text.split_whitespace() {
        match comparators.last_mut() {
            Some(last) if last.chars().all(|character| "<>=~^".contains(character)) => last.push_str(token),
            _ => comparators.push(token.to_owned()),
        }
    }
    comparators.iter().try_fold(([0; 4], END), |(from, to), comparator| {
        let (low, high) = comparator_interval(comparator, prereleases)?;
        Some((from.max(low), to.min(high)))
    })
}

/// The versions one comparator allows; `prereleases` when its alternative allows those next to its bounds.
fn comparator_interval(comparator: &str, prereleases: bool) -> Option<(Point, Point)> {
    let operator_length = comparator.len() - comparator.trim_start_matches(['<', '>', '=', '~', '^']).len();
    let (operator, version) = comparator.split_at(operator_length);
    let written = partial(version)?;
    let (parts, prerelease) = (&written.0, written.1);
    let low = lowest(&written);
    let release = |tier| {
        let mut point = lowest(&(parts.clone(), false));
        point[3] = tier;
        point
    };
    let bump = |index: usize| {
        let mut point = [0; 4];
        point[..index].copy_from_slice(&parts[..index]);
        point[index - 1] += 1;
        point
    };
    Some(match operator {
        "" | "=" => (low, highest(&written)),
        ">=" => (low, END),
        // Past a prerelease may be a later prerelease of its release.
        ">" if prerelease => (release(0), END),
        ">" => (highest(&written), END),
        // Below a release are its prereleases, when the alternative allows them.
        "<" if prerelease || prereleases => ([0; 4], release(1)),
        "<" => ([0; 4], release(0)),
        "<=" => ([0; 4], highest(&written)),
        "~" | "~>" => match parts.len() {
            0 => (low, END),
            1 => (low, bump(1)),
            _ => (low, bump(2)),
        },
        "^" => match parts.as_slice() {
            [] => (low, END),
            [major, ..] if *major > 0 => (low, bump(1)),
            [_] => (low, bump(1)),
            [_, minor, ..] if *minor > 0 => (low, bump(2)),
            [_, _] => (low, bump(2)),
            [_, _, _] => (low, bump(3)),
            _ => return None,
        },
        _ => return None,
    })
}

/// The numbers a version gives, up to its first wildcard (`1.2.x` is `[1, 2]`, `*` none), and whether it is a
/// prerelease: none when it isn't a version. A build tag is left off.
fn partial(version: &str) -> Option<(Vec<u64>, bool)> {
    let version = version.trim().trim_start_matches(['v', '=']);
    let version = version.split('+').next().unwrap_or_default();
    let (release, prerelease) = match version.split_once('-') {
        Some((release, _)) => (release, true),
        None => (version, false),
    };
    if release.is_empty() {
        return Some((Vec::new(), false));
    }
    let mut parts = Vec::new();
    for part in release.split('.') {
        if matches!(part, "x" | "X" | "*") {
            break;
        }
        parts.push(part.parse().ok()?);
    }
    (parts.len() <= 3 && !(prerelease && parts.len() < 3)).then_some((parts, prerelease))
}

/// The lowest version a written version allows: its prerelease, else its release (`1.2` is `1.2.0`).
fn lowest((parts, prerelease): &(Vec<u64>, bool)) -> Point {
    let mut point = [0, 0, 0, u64::from(!prerelease)];
    point[..parts.len()].copy_from_slice(parts);
    point
}

/// Just past the highest version a written version allows: past its prerelease's release, or before the next
/// release's prereleases (`1.2` is followed by `1.3.0`'s, `1.2.3` by `1.2.4`'s, nothing by the end).
fn highest((parts, prerelease): &(Vec<u64>, bool)) -> Point {
    match parts.as_slice() {
        [] => END,
        [major] => [major + 1, 0, 0, 0],
        [major, minor] => [*major, minor + 1, 0, 0],
        [major, minor, patch, ..] if *prerelease => [*major, *minor, *patch, 1],
        [major, minor, patch, ..] => [*major, *minor, patch + 1, 0],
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
        // TypeScript 5's prereleases are TypeScript 5; TypeScript 7's are TypeScript 7.
        assert_eq!(typescript("5.0.0-beta"), Some(Fit::Within));
        assert_eq!(typescript(">=7.0.0-dev.1 <7.0.0"), Some(Fit::Above));
        // `7.0.0-beta.1` is below `7.0.0-beta.2`, and is TypeScript 7.
        assert_eq!(typescript(">=5.0.0 <7.0.0-beta.2"), None);
        // Some allowed versions are wanted and some aren't: the range alone can't say.
        assert_eq!(typescript(">6.0.0-beta.1 <6.0.1 || ^7"), None);
        assert_eq!(typescript(">=5.4 <8"), None);
        assert_eq!(typescript("*"), None);
        assert_eq!(typescript("^4.9 || ^5"), None);
        for tag in ["latest", "workspace:*", "file:../ts", "github:microsoft/TypeScript", "1.2.3.4"] {
            assert_eq!(allowed(tag), None, "{tag}");
        }
        let nest = |range: &str| fit(&allowed(range).unwrap(), [9, 3, 0], [u64::MAX; 3]);
        assert_eq!(nest("^8.4.7"), Some(Fit::Below));
        assert_eq!(nest("^9.0.0"), None);
        assert_eq!(nest("^10.4.1"), Some(Fit::Within));
        assert_eq!(nest("~9.2.0"), Some(Fit::Below));
        assert_eq!(nest("^0.9.0"), Some(Fit::Below));

        let point = |version: &str| exact(version).unwrap();
        assert!(point("7.0.0-dev.1") < point("7.0.0") && point("6.9.9") < point("7.0.0-dev.1"));
        assert_eq!(fit(&[at(point("7.0.0-dev.1"))], [5, 0, 0], [7, 0, 0]), Some(Fit::Above));
        assert_eq!(fit(&[at(point("5.9.3"))], [5, 0, 0], [7, 0, 0]), Some(Fit::Within));
    }
}
