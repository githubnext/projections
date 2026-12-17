//! Package identities that leave versions out, so an upgrade is one modified package.

use crate::model::Locked;
use crate::version::{compare_versions, compatible_line};
use projections_extractor_sdk::redaction::without_credentials;
use std::collections::{BTreeMap, BTreeSet};

/// Stable IDs for the reached packages that leave the version out, so an
/// upgrade is one modified package: `package:<name>`. When a name is locked at
/// several versions at once (uv forks the resolution by Python version or
/// platform), the highest version, the copy for the newest environments, keeps
/// `package:<name>`, so it keeps its ID when the forks for older environments
/// are dropped. Of each other compatible line, the highest copy is
/// `package:<name>@<line>`; the rest, and the others of the highest's line, are
/// `package:<name>@<version>` (`@==<version>` where the version reads as a
/// line, `0.1`), with `@<source>` added where one version is locked from
/// several sources. So no copy's ID depends on where the lockfile
/// lists it, how many packages depend on it, or a lower copy beside it.
pub(super) fn identities(packages: &[Locked], reached: &BTreeMap<usize, BTreeSet<String>>) -> BTreeMap<usize, String> {
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for index in reached.keys() {
        by_name.entry(&packages[*index].name).or_default().push(*index);
    }
    let order = |a: &usize, b: &usize| {
        compare_versions(&packages[*a].version, &packages[*b].version).then_with(|| packages[*b].source.cmp(&packages[*a].source))
    };
    let mut ids = BTreeMap::new();
    for (name, mut indexes) in by_name {
        // Highest first.
        indexes.sort_by(|a, b| order(b, a));
        let line = |index: usize| compatible_line(&packages[index].version);
        let mut named: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut lines = BTreeSet::from([line(indexes[0])]);
        ids.insert(indexes[0], format!("package:{name}"));
        for index in indexes.iter().copied().skip(1) {
            let version = &packages[index].version;
            let suffix = if lines.insert(line(index)) {
                line(index)
            } else if *version == line(index) {
                format!("=={version}")
            } else {
                version.clone()
            };
            named.entry(format!("package:{name}@{suffix}")).or_default().push(index);
        }
        for (id, copies) in named {
            // Sources that differ only in their credentials read the same once those are dropped, so copies that would
            // still share an ID are numbered in the order above.
            let mut taken: BTreeMap<String, usize> = BTreeMap::new();
            for index in &copies {
                let source = packages[*index].source.as_deref().filter(|_| copies.len() > 1);
                let base = source.map_or_else(|| id.clone(), |source| format!("{id}@{}", without_credentials(source)));
                let count = taken.entry(base.clone()).or_default();
                *count += 1;
                ids.insert(*index, if *count == 1 { base } else { format!("{base}#{count}") });
            }
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::identities;
    use crate::model::Locked;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn copies_whose_sources_differ_only_in_credentials_get_their_own_ids() {
        let locked = |version: &str, source: &str| Locked {
            name: "tool".into(),
            label: "tool".into(),
            version: version.into(),
            source: Some(source.into()),
            ..Locked::default()
        };
        let packages = [
            locked("2.0.0", "https://pypi.example.test/simple"),
            locked("1.0.0", "https://pypi.example.test/simple"),
            locked("1.0.0", "https://canary-one@files.example.test/simple"),
            locked("1.0.0", "https://canary-two@files.example.test/simple"),
        ];
        let reached: BTreeMap<usize, BTreeSet<String>> = (0..packages.len()).map(|index| (index, BTreeSet::new())).collect();
        let ids: BTreeSet<String> = identities(&packages, &reached).into_values().collect();
        assert_eq!(ids.len(), 4, "{ids:?}");
        assert!(ids.iter().all(|id| !id.contains("canary")), "{ids:?}");
    }
}
