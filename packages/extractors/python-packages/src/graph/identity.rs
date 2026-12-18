//! Package identities that leave versions out, so an upgrade is one modified package.

use crate::model::Locked;
use crate::version::{compare_versions, compatible_line};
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
///
/// Sources are compared without their credentials (see [`Locked::source`]), so
/// rotating one never changes which copy keeps an ID. Copies whose sources
/// differ only in their credentials read the same once those are dropped: the
/// first in the lockfile's order keeps the ID they share, and the others are
/// numbered (`#2`), skipping any ID another copy already takes.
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
        // Highest first; a stable sort, so copies that compare equal keep the lockfile's order.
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
        let bases: Vec<(usize, String)> = named
            .iter()
            .flat_map(|(id, copies)| {
                copies.iter().map(move |index| {
                    let source = packages[*index].source.as_deref().filter(|_| copies.len() > 1);
                    (*index, source.map_or_else(|| id.clone(), |source| format!("{id}@{source}")))
                })
            })
            .collect();
        // Every unnumbered ID is reserved first, so a numbered copy never takes one a source spells out (`…#2`).
        let mut taken: BTreeSet<String> = bases.iter().map(|(_, base)| base.clone()).collect();
        taken.insert(format!("package:{name}"));
        let mut kept = BTreeSet::new();
        for (index, base) in bases {
            let id = if kept.insert(base.clone()) {
                base
            } else {
                (2..)
                    .map(|count| format!("{base}#{count}"))
                    .find(|id| !taken.contains(id))
                    .expect("an unused ID")
            };
            taken.insert(id.clone());
            ids.insert(index, id);
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::identities;
    use crate::model::Locked;
    use std::collections::{BTreeMap, BTreeSet};

    fn ids(copies: &[(&str, &str)]) -> Vec<String> {
        let packages: Vec<Locked> = copies
            .iter()
            .map(|(version, source)| Locked {
                name: "tool".into(),
                label: "tool".into(),
                version: (*version).into(),
                source: Some((*source).into()),
                ..Locked::default()
            })
            .collect();
        let reached: BTreeMap<usize, BTreeSet<String>> = (0..packages.len()).map(|index| (index, BTreeSet::new())).collect();
        let ids = identities(&packages, &reached);
        (0..packages.len()).map(|index| ids[&index].clone()).collect()
    }

    #[test]
    fn copies_whose_sources_read_the_same_are_numbered_in_the_lockfile_s_order() {
        let simple = "https://files.example.test/simple";
        assert_eq!(
            ids(&[
                ("2.0.0", simple),
                ("1.0.0", "https://a.example.test/simple"),
                ("1.0.0", simple),
                ("1.0.0", simple)
            ]),
            [
                "package:tool".to_owned(),
                "package:tool@1".to_owned(),
                format!("package:tool@1.0.0@{simple}"),
                format!("package:tool@1.0.0@{simple}#2"),
            ]
        );
    }

    #[test]
    fn a_numbered_copy_never_takes_an_id_a_source_spells_out() {
        let simple = "https://files.example.test/simple";
        let numbered = format!("{simple}#2");
        let ids = ids(&[
            ("2.0.0", simple),
            ("1.0.0", "https://a.example.test/simple"),
            ("1.0.0", simple),
            ("1.0.0", &numbered),
            ("1.0.0", simple),
        ]);
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len(), "{ids:?}");
        assert_eq!(ids[3], format!("package:tool@1.0.0@{numbered}"));
        assert_eq!(ids[4], format!("package:tool@1.0.0@{simple}#3"));
    }
}
