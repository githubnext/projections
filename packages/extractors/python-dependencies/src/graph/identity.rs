//! Package identities that leave versions out, so an upgrade is one modified package.

use crate::model::Locked;
use crate::version::{compare_versions, compatible_line};
use std::collections::{BTreeMap, BTreeSet};

/// Stable IDs for the reached packages that leave the version out, so an
/// upgrade is one modified package: `package:<name>`. When a name is locked at
/// several versions at once (uv forks the resolution by Python version or
/// platform), the highest version, the copy for the newest environments, keeps
/// `package:<name>`, so it keeps its ID when the forks for older environments
/// are dropped; each other copy is `package:<name>@<line>` by its compatible
/// line, or by its full version if another copy shares that line. A copy's ID
/// comes from its own version, never from where the lockfile lists it or how
/// many packages depend on it.
pub(super) fn identities(packages: &[Locked], reached: &BTreeMap<usize, BTreeSet<String>>) -> BTreeMap<usize, String> {
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for index in reached.keys() {
        by_name.entry(&packages[*index].name).or_default().push(*index);
    }
    let mut ids = BTreeMap::new();
    for (name, indexes) in by_name {
        let primary = indexes
            .iter()
            .copied()
            .max_by(|a, b| {
                compare_versions(&packages[*a].version, &packages[*b].version).then_with(|| packages[*b].source.cmp(&packages[*a].source))
            })
            .expect("a name has a package");
        ids.insert(primary, format!("package:{name}"));
        let line = |index: usize| compatible_line(&packages[index].version);
        for index in indexes.iter().copied().filter(|index| *index != primary) {
            let shared = indexes.iter().any(|other| *other != index && line(*other) == line(index));
            let suffix = if shared { packages[index].version.clone() } else { line(index) };
            ids.insert(index, format!("package:{name}@{suffix}"));
        }
    }
    ids
}
