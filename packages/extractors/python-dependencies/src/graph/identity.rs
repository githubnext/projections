//! Package identities that leave versions out, so an upgrade is one modified package.

use super::{Builder, Target};
use crate::version::{compare_versions, compatible_line};
use std::collections::{BTreeMap, BTreeSet};

/// Stable IDs for the reached packages that leave the version out, so an
/// upgrade is one modified package: `package:<name>`. When a name is locked at
/// several versions at once (uv forks the resolution by Python version or
/// platform), the copy most packages depend on keeps `package:<name>` (the
/// lowest version of those tied), so the copy already there keeps its ID when
/// another version appears beside it, and each other copy is
/// `package:<name>@<line>` by compatible line, or by full version if two share one.
pub(super) fn identities(builder: &Builder, reached: &BTreeMap<usize, BTreeSet<String>>) -> BTreeMap<usize, String> {
    let mut dependents: BTreeMap<usize, usize> = BTreeMap::new();
    let declared = builder
        .projects
        .iter()
        .flat_map(|p| &p.declarations)
        .flat_map(|d| builder.resolve(&d.dependency, d.pinned));
    let transitive = reached
        .iter()
        .flat_map(|(index, extras)| builder.active(*index, extras).map(|(_, d)| d).collect::<Vec<_>>())
        .flat_map(|d| builder.resolve(d, None));
    for target in declared.chain(transitive) {
        if let Target::Package(index) = target {
            *dependents.entry(index).or_default() += 1;
        }
    }
    let packages = builder.packages;
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for index in reached.keys() {
        by_name.entry(&packages[*index].name).or_default().push(*index);
    }
    let mut ids = BTreeMap::new();
    for (name, indexes) in by_name {
        let count = |index: &usize| dependents.get(index).copied().unwrap_or(0);
        let primary = indexes
            .iter()
            .copied()
            .min_by(|a, b| {
                count(b)
                    .cmp(&count(a))
                    .then_with(|| compare_versions(&packages[*a].version, &packages[*b].version))
            })
            .expect("a name has a package");
        ids.insert(primary, format!("package:{name}"));
        let lines: BTreeSet<String> = indexes.iter().map(|i| compatible_line(&packages[*i].version)).collect();
        for index in indexes.iter().copied().filter(|index| *index != primary) {
            let version = &packages[index].version;
            let suffix = if lines.len() == indexes.len() {
                compatible_line(version)
            } else {
                version.clone()
            };
            ids.insert(index, format!("package:{name}@{suffix}"));
        }
    }
    ids
}
