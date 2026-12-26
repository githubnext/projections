//! The installed packages the workspace reaches, their stable identities and
//! the relationships the lockfile records between them.

use crate::Graph;
use crate::declarations::{Declaration, To};
use crate::lockfile::{Installed, Target};
use crate::source::Source;
use crate::workspace::Workspace;
use anyhow::Result;
use projections_extractor_sdk::redaction::url_without_credentials;
use serde_json::json;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// Every installed package a workspace reaches, directly or transitively.
pub(crate) fn reached(installed: &[Installed], declarations: &[Declaration]) -> BTreeSet<usize> {
    let mut reached = BTreeSet::new();
    let mut queue: Vec<usize> = declarations
        .iter()
        .filter_map(|declaration| match declaration.to {
            To::Installed(i) => Some(i),
            _ => None,
        })
        .collect();
    while let Some(next) = queue.pop() {
        if reached.insert(next) {
            for dependency in &installed[next].dependencies {
                if let Some(Target::Package(target)) = dependency.target {
                    queue.push(target);
                }
            }
        }
    }
    reached
}

/// Whether `version` is a full semantic version: `MAJOR.MINOR.PATCH`, each part
/// digits, then optionally a prerelease (`-…`) and build (`+…`) of SemVer's
/// identifier characters.
fn full_semver(version: &str) -> bool {
    let (core, rest) = version.find(['-', '+']).map_or((version, ""), |at| version.split_at(at));
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        && rest
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'+' | b'.'))
}

/// What an ID writes after `@` for `version`: a full semantic version as it is,
/// and any other (a Git or tarball URL, a bare `4`) as `=` and its text with `%`
/// and `#` percent-encoded. So a version that isn't semantic never reads as a
/// line or a semantic version (which start with a digit), as the `unresolved`
/// placeholder, or as a numbered copy's `#<n>`, the only `#` an ID has.
fn version_suffix(version: &str) -> String {
    if full_semver(version) {
        version.to_owned()
    } else {
        format!("={}", version.replace('%', "%25").replace('#', "%23"))
    }
}

/// What an ID writes after `@` for the semver-compatible line a package manager
/// unifies `version` within: `2`, `0.4`, or a `0.0.x` version whole (`^0.0.3`
/// takes 0.0.3 alone, not its prereleases). Only a full semantic version has a
/// line: any other is its own ([`version_suffix`]), so a line never reads as
/// another copy's version.
fn compatible_line(version: &str) -> String {
    if !full_semver(version) {
        return version_suffix(version);
    }
    let core = version.split(['-', '+']).next().unwrap_or(version);
    match core.split('.').collect::<Vec<_>>().as_slice() {
        ["0", "0", ..] => version.to_owned(),
        ["0", minor, ..] => format!("0.{minor}"),
        [major, ..] => (*major).to_owned(),
        [] => version.to_owned(),
    }
}

/// Two versions in semantic-version precedence: the numeric core, then a
/// release above its prereleases, whose identifiers compare numerically or as
/// text (numeric ones first); versions that aren't semantic, and ties, by text.
pub(crate) fn compare_versions(a: &str, b: &str) -> Ordering {
    fn parts(version: &str) -> Option<(Vec<u64>, Vec<&str>)> {
        let version = version.split('+').next().unwrap_or(version);
        let (core, pre) = version.split_once('-').map_or((version, None), |(core, pre)| (core, Some(pre)));
        let core = core.split('.').map(|part| part.parse().ok()).collect::<Option<Vec<u64>>>()?;
        Some((core, pre.map_or_else(Vec::new, |pre| pre.split('.').collect())))
    }
    fn identifier(a: &str, b: &str) -> Ordering {
        match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a.cmp(b),
        }
    }
    let precedence = match (parts(a), parts(b)) {
        (Some((left, left_pre)), Some((right, right_pre))) => {
            left.cmp(&right).then_with(|| match (left_pre.is_empty(), right_pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => left_pre
                    .iter()
                    .zip(&right_pre)
                    .map(|(a, b)| identifier(a, b))
                    .find(|order| order.is_ne())
                    .unwrap_or_else(|| left_pre.len().cmp(&right_pre.len())),
            })
        }
        _ => Ordering::Equal,
    };
    precedence.then_with(|| a.cmp(b))
}

/// The reached installed packages' IDs, and the IDs each also claims.
pub(crate) struct Identities {
    pub ids: BTreeMap<usize, String>,
    /// The IDs a copy would have beside other copies than it has: `previousIds`, so a copy that gains or loses
    /// siblings is still the same package.
    pub claims: BTreeMap<usize, Vec<String>>,
    /// The names installed at several versions at once.
    pub several: BTreeSet<String>,
}

/// Stable IDs for the reached installed packages that leave the version out, so an upgrade is one modified package: a
/// name installed at one version is `package:<name>`. A name installed at several versions at once names every copy
/// `package:<name>@<line>` by semver-compatible line, or by full version where several share a line, and none keeps
/// `package:<name>`. One revision's lockfile can't say which copy it would stay with: the copy the workspace stops
/// declaring, or one a lower or higher version appears beside, would hand it to another copy and draw a false upgrade
/// or downgrade where nothing but that copy's dependents changed. So `package:<name>` only ever names the one installed
/// version. Each copy claims the IDs it would have beside other copies: the one copy of a name its line and version
/// IDs, and a copy named by its line its version ID. A line and a version are written as [`compatible_line`] and
/// [`version_suffix`] write them, so no two kinds of ID can spell the same one, and copies that would share an ID are
/// numbered `#<n>`.
pub(crate) fn identities(installed: &[Installed], reached: &BTreeSet<usize>) -> Identities {
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for index in reached {
        by_name.entry(&installed[*index].name).or_default().push(*index);
    }
    // Bun can record an authenticated Git or tarball URL as a version: IDs use it without its credentials. Copies whose
    // versions read the same are taken in the lockfile's order, by where each was first installed (see
    // `Builder::finish`), so rotating a credential never swaps them.
    let shown = |index: usize| url_without_credentials(&installed[index].version).into_owned();
    let (mut ids, mut claims, mut several) = (BTreeMap::new(), BTreeMap::new(), BTreeSet::new());
    for (name, indexes) in by_name {
        if let [only] = indexes.as_slice() {
            let version = shown(*only);
            let beside: BTreeSet<String> = [compatible_line(&version), version_suffix(&version)]
                .into_iter()
                .map(|suffix| format!("package:{name}@{suffix}"))
                .collect();
            ids.insert(*only, format!("package:{name}"));
            claims.insert(*only, beside.into_iter().collect());
            continue;
        }
        several.insert(name.to_owned());
        let mut on_line: BTreeMap<String, usize> = BTreeMap::new();
        for index in &indexes {
            *on_line.entry(compatible_line(&shown(*index))).or_default() += 1;
        }
        let mut bases: Vec<(usize, String)> = Vec::new();
        for index in indexes {
            let version = version_suffix(&shown(index));
            let line = compatible_line(&shown(index));
            // Alone on its line, a copy is named by it, and claims the ID its version gives it beside another on its line.
            let alone = on_line[&line] == 1;
            if alone && line != version {
                claims.insert(index, vec![format!("package:{name}@{version}")]);
            }
            bases.push((index, format!("package:{name}@{}", if alone { &line } else { &version })));
        }
        // Every unnumbered ID is reserved first, so a numbered copy never takes one a version spells out (`…#2`).
        let mut taken: BTreeSet<String> = bases.iter().map(|(_, base)| base.clone()).collect();
        let mut kept = BTreeSet::new();
        for (index, base) in bases {
            // Versions that differ only in their credentials are numbered, in the lockfile's order.
            let id = if kept.insert(base.clone()) {
                base
            } else {
                (2..)
                    .map(|n| format!("{base}#{n}"))
                    .find(|id| !taken.contains(id))
                    .expect("an unused ID")
            };
            taken.insert(id.clone());
            ids.insert(index, id);
        }
    }
    Identities { ids, claims, several }
}

/// The reached installed packages as entities, with the dependencies the
/// lockfile records for each.
pub(crate) struct Transitive<'a> {
    pub installed: &'a [Installed],
    pub reached: &'a BTreeSet<usize>,
    pub identities: &'a Identities,
    pub workspace: &'a Workspace,
    pub lockfile_path: Option<&'a str>,
}

impl Transitive<'_> {
    pub(crate) fn relate(&self, graph: &mut Graph) -> Result<()> {
        let evidence = json!([{"kind":"lockfile","source":self.lockfile_path}]);
        for index in self.reached {
            let package = &self.installed[*index];
            let from = &self.identities.ids[index];
            let claims = self.identities.claims.get(index);
            let mut data = json!({"name":package.name,"version":url_without_credentials(&package.version)});
            if let Some(source) = package.sources.first() {
                data["source"] = source.to_json();
            }
            // Copies installed from different sources: every one, so a change to any of them shows.
            if package.sources.len() > 1 {
                data["sources"] = package.sources.iter().map(Source::to_json).collect();
            }
            if let Some(integrity) = &package.integrity {
                data["integrity"] = integrity.to_json();
            }
            let mut entity = json!({"id":from,"kind":"external-package","label":package.name,
                "data":data,"confidence":"authoritative","evidence":evidence});
            if let Some(claims) = claims {
                entity["previousIds"] = json!(claims);
            }
            graph.external.insert(from.clone(), entity);
            for dependency in &package.dependencies {
                // The target's version is its own data, so a transitive relationship
                // changes only when the requested range does.
                let Some((to, name)) = self.target(dependency.target.as_ref(), &dependency.key) else {
                    // Optional dependencies for other platforms are never installed.
                    if dependency.target.is_none() && dependency.kind != "optionalDependencies" {
                        graph.unresolved.push(json!([from, dependency.kind, dependency.key]));
                    }
                    continue;
                };
                let mut data = json!({"type":dependency.kind});
                if let Some(range) = &dependency.range {
                    data["version"] = json!(url_without_credentials(range));
                }
                if dependency.key != name {
                    data["alias"] = json!(dependency.key);
                }
                let id = |from: &str| -> Result<String> {
                    Ok(format!(
                        "dependency:{}",
                        serde_json::to_string(&json!([from, dependency.kind, dependency.key]))?
                    ))
                };
                let mut relationship = json!({
                    "id":id(from)?,"from":from,"to":to,"kind":dependency.kind,"data":data,
                    "confidence":"authoritative","evidence":evidence
                });
                // The same dependency of the copy under each ID it claims.
                if let Some(claims) = claims {
                    relationship["previousIds"] = json!(claims.iter().map(|claim| id(claim)).collect::<Result<Vec<_>>>()?);
                }
                // A relationship's label is optional but never null: a lockfile entry without a range has none.
                if let Some(range) = &dependency.range {
                    relationship["label"] = json!(url_without_credentials(range));
                }
                graph.relationships.push(relationship);
            }
        }
        Ok(())
    }

    /// The entity a locked dependency points at, and the name of the package
    /// there; `None` when it points nowhere in the graph.
    fn target<'a>(&'a self, target: Option<&Target>, key: &'a str) -> Option<(String, &'a str)> {
        let workspace = self.workspace;
        match target? {
            Target::Package(target) => Some((self.identities.ids[target].clone(), self.installed[*target].name.as_str())),
            Target::Workspace(directory) => workspace
                .by_directory
                .get(directory.as_str())
                .map(|i| (workspace.package_ids[*i].clone(), key)),
            Target::WorkspaceName => workspace.ids.get(key).map(|i| (workspace.package_ids[*i].clone(), key)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{compare_versions, identities};
    use crate::lockfile::{Dependency, Installed, Target};
    use std::cmp::Ordering;
    use std::collections::BTreeSet;

    fn package(name: &str, version: &str, uses: &[usize]) -> Installed {
        Installed {
            name: name.to_owned(),
            version: version.to_owned(),
            sources: Vec::new(),
            integrity: None,
            dependencies: uses
                .iter()
                .map(|target| Dependency {
                    kind: "dependencies",
                    key: "monaco-editor".to_owned(),
                    range: None,
                    target: Some(Target::Package(*target)),
                })
                .collect(),
        }
    }

    /// Each installed package's ID and claims, by name and version.
    fn ids(installed: &[Installed]) -> Vec<(String, String, Vec<String>)> {
        let reached: BTreeSet<usize> = (0..installed.len()).collect();
        let identities = identities(installed, &reached);
        identities
            .ids
            .into_iter()
            .map(|(index, id)| {
                let claims = identities.claims.get(&index).cloned().unwrap_or_default();
                (format!("{}@{}", installed[index].name, installed[index].version), id, claims)
            })
            .collect()
    }

    #[test]
    fn a_numbered_copy_never_takes_an_id_a_version_spells_out() {
        let installed = [
            package("tool", "1.0.0", &[]),
            package("tool", "https://canary-one@example.test/tool.tgz", &[]),
            package("tool", "https://canary-two@example.test/tool.tgz", &[]),
            package("tool", "https://example.test/tool.tgz#2", &[]),
        ];
        let reached: BTreeSet<usize> = (0..installed.len()).collect();
        let ids = identities(&installed, &reached).ids;
        assert_eq!(ids[&0], "package:tool@1");
        assert_eq!(ids[&1], "package:tool@=https://example.test/tool.tgz");
        assert_eq!(ids[&2], "package:tool@=https://example.test/tool.tgz#2");
        // The URL's own `#` is escaped, so it never reads as a numbered copy.
        assert_eq!(ids[&3], "package:tool@=https://example.test/tool.tgz%232");
    }

    #[test]
    fn a_version_that_is_not_semantic_never_spells_a_line_a_version_or_the_placeholder() {
        // A bare `4` isn't 4.1.2's line, and a version `unresolved` isn't the placeholder for a peer the lockfile
        // doesn't resolve (`package:<name>@unresolved`).
        let installed = [
            package("lib", "4", &[]),
            package("lib", "4.1.2", &[]),
            package("lib", "unresolved", &[]),
            package("lib", "6.0.1", &[]),
        ];
        assert_eq!(
            ids(&installed),
            [
                ("lib@4".to_owned(), "package:lib@=4".to_owned(), vec![]),
                (
                    "lib@4.1.2".to_owned(),
                    "package:lib@4".to_owned(),
                    vec!["package:lib@4.1.2".to_owned()]
                ),
                ("lib@unresolved".to_owned(), "package:lib@=unresolved".to_owned(), vec![]),
                (
                    "lib@6.0.1".to_owned(),
                    "package:lib@6".to_owned(),
                    vec!["package:lib@6.0.1".to_owned()]
                ),
            ]
        );
        // Alone, a copy whose version isn't semantic claims only its version's ID, which is its line.
        assert_eq!(
            ids(&[package("lib", "4", &[])]),
            [("lib@4".to_owned(), "package:lib".to_owned(), vec!["package:lib@=4".to_owned()])]
        );
    }

    #[test]
    fn a_name_installed_at_one_version_is_its_plain_id_and_claims_the_ids_it_has_beside_others() {
        let claims = |line: &str, version: &str| vec![format!("package:lib@{line}"), format!("package:lib@{version}")];
        for (version, line) in [("4.1.2", "4"), ("0.52.2", "0.52"), ("0.0.3", "0.0.3")] {
            let mut expected = claims(line, version);
            expected.dedup();
            assert_eq!(
                ids(&[package("lib", version, &[])]),
                [(format!("lib@{version}"), "package:lib".to_owned(), expected)]
            );
        }
    }

    #[test]
    fn no_copy_of_a_name_installed_at_several_versions_keeps_the_plain_id_whatever_depends_on_which() {
        // Whichever copies the workspace or other packages depend on, each copy is named by its own version alone.
        for uses in [[0, 0, 0], [1, 1, 0], [1, 1, 1]] {
            let installed = [
                package("@babel/core", "7.29.7", &[]),
                package("@babel/core", "8.1.0", &[]),
                package("tool-a", "1.0.0", &[uses[0]]),
                package("tool-b", "1.0.0", &[uses[1]]),
                package("tool-c", "1.0.0", &[uses[2]]),
            ];
            let ids = ids(&installed);
            assert_eq!(
                ids[..2],
                [
                    (
                        "@babel/core@7.29.7".to_owned(),
                        "package:@babel/core@7".to_owned(),
                        vec!["package:@babel/core@7.29.7".to_owned()]
                    ),
                    (
                        "@babel/core@8.1.0".to_owned(),
                        "package:@babel/core@8".to_owned(),
                        vec!["package:@babel/core@8.1.0".to_owned()]
                    ),
                ],
                "{uses:?}"
            );
        }
    }

    #[test]
    fn only_copies_that_share_a_line_are_named_by_their_full_version() {
        // A third copy on 4's line names 4's copies by version; 6.0.1, alone on its line, keeps its ID.
        let installed = [
            package("lib", "4.1.2", &[]),
            package("lib", "4.2.0", &[]),
            package("lib", "6.0.1", &[]),
        ];
        assert_eq!(
            ids(&installed),
            [
                ("lib@4.1.2".to_owned(), "package:lib@4.1.2".to_owned(), Vec::new()),
                ("lib@4.2.0".to_owned(), "package:lib@4.2.0".to_owned(), Vec::new()),
                (
                    "lib@6.0.1".to_owned(),
                    "package:lib@6".to_owned(),
                    vec!["package:lib@6.0.1".to_owned()]
                ),
            ]
        );
        // Each 0.0.x version is its own line, as `^0.0.3` takes 0.0.3 alone, so no copy's line is another's version.
        let zero = [package("lib", "0.0.3-beta.1", &[]), package("lib", "0.0.3", &[])];
        assert_eq!(
            ids(&zero),
            [
                ("lib@0.0.3-beta.1".to_owned(), "package:lib@0.0.3-beta.1".to_owned(), Vec::new()),
                ("lib@0.0.3".to_owned(), "package:lib@0.0.3".to_owned(), Vec::new()),
            ]
        );
        assert_eq!(ids(&zero[..1])[0].2, ["package:lib@0.0.3-beta.1"]);
    }

    #[test]
    fn a_version_that_isn_t_semantic_is_its_own_line_and_never_claims_another_copy_s_id() {
        // Cut at its first `-` as a semantic version would be, `pkg-next.tgz` would share `pkg.tgz`'s line, and once
        // it's the only copy it would claim the other copy's ID too.
        let (old, next) = ("https://artifacts.test/pkg.tgz", "https://artifacts.test/pkg-next.tgz");
        let both = [package("pkg", old, &[]), package("pkg", next, &[])];
        assert_eq!(ids(&both)[0].1, format!("package:pkg@={old}"));
        assert_eq!(ids(&both)[1].1, format!("package:pkg@={next}"));
        assert_eq!(ids(&[package("pkg", next, &[])])[0].2, [format!("package:pkg@={next}")]);
    }

    #[test]
    fn versions_compare_in_semantic_version_precedence() {
        for (lower, higher) in [
            ("1.0.0-rc.1", "1.0.0"),
            ("1.0.0-rc.2", "1.0.0-rc.10"),
            ("1.0.0-2", "1.0.0-alpha"),
            ("2.0.0", "10.0.0"),
        ] {
            assert_eq!(compare_versions(lower, higher), Ordering::Less, "{lower} < {higher}");
        }
    }
}
