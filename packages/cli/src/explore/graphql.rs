//! `graphql-schema` proposals need schema files: its detection patterns match every `.graphql`, `.graphqls` and `.gql`
//! file, so a candidate keeps those that define or extend part of a schema, as the extractor reads them, and names their
//! folders. A client's files of operations and fragments don't, and neither do the test fixtures explore leaves out.

use super::policies::Policy;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

const EXTRACTOR: &str = "graphql-schema";

/// The largest schema file read: a printed schema can be large, and one is parsed whole.
const MAX_SCHEMA: u64 = 32 * 1024 * 1024;

/// Proposed for the files that define a schema, reading their folders.
pub(super) const POLICIES: &[Policy] = &[Policy::template(EXTRACTOR)
    .detect(|scan, matched| schemas(scan.root, matched))
    .prepare(|definition, _, matched, _| {
        definition["inputs"]["paths"] = paths(matched);
        None
    })];

/// The files of `matched` that define or extend part of a schema.
fn schemas<'a>(root: &Path, matched: Vec<(&'a str, &'a String)>) -> Vec<(&'a str, &'a String)> {
    let project = crate::project::directory(root);
    matched
        .into_iter()
        .filter(|(_, file)| {
            super::files::whole(&project, file, MAX_SCHEMA)
                .is_some_and(|text| projections_extractor_catalog::candidacy::declares_graphql_schema(file, &text))
        })
        .collect()
}

/// The globs a proposal reads: each schema file's folder's files of its extension (`schema/*.graphql`), so a file
/// added beside them later is read too, or a file at the root by its name.
fn paths(matched: &[(&str, &String)]) -> Value {
    let globs: BTreeSet<String> = matched
        .iter()
        .map(|(_, file)| match (file.rsplit_once('/'), file.rsplit_once('.')) {
            (Some((folder, _)), Some((_, extension))) => format!("{folder}/*.{extension}"),
            _ => (*file).clone(),
        })
        .collect();
    json!(globs)
}

#[cfg(test)]
mod tests {
    use super::{paths, schemas};
    use serde_json::json;
    use std::fs;

    #[test]
    fn only_files_that_define_a_schema_are_proposed_by_their_folders() {
        let root = tempfile::tempdir().unwrap();
        let mut files = vec![];
        for (file, text) in [
            ("schema.graphql", "type Query { ok: Boolean }"),
            ("api/schema/users.graphqls", "extend type Query { me: User }\ntype User { id: ID! }"),
            ("api/schema/posts.graphqls", "type Post { id: ID! }"),
            ("web/queries/me.graphql", "query Me { me { id } }"),
            ("web/broken.gql", "type {"),
        ] {
            let path = root.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
            files.push(file.to_owned());
        }
        let matched: Vec<_> = files.iter().map(|file| ("**/*.graphql", file)).collect();
        let kept = schemas(root.path(), matched);
        assert_eq!(
            kept,
            [
                ("**/*.graphql", &files[0]),
                ("**/*.graphql", &files[1]),
                ("**/*.graphql", &files[2])
            ]
        );
        assert_eq!(paths(&kept), json!(["api/schema/*.graphqls", "schema.graphql"]));
    }
}
