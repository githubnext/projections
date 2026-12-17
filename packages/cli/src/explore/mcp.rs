//! `mcp-server` proposals need a server that runs the repository's own code: its detection patterns match every
//! dependency manifest and MCP client configuration, so a candidate is the extractor's own detection
//! (`candidacy::mcp_server`): a project that depends on an MCP SDK or publishes a server manifest, and one proposal
//! per stdio entry point it identifies, named for its server when there are several.

use super::policies::{Outcome, Policy, Scan};
use projections_extractor_catalog::candidacy::mcp_server as detect;
use serde_json::{Value, json};

const EXTRACTOR: &str = "mcp-server";

/// Bytes of a manifest or client configuration read at most.
const MAX_MANIFEST: u64 = 1024 * 1024;

/// Proposed per entry point, wherever its project shows it is an MCP server.
pub(super) const POLICIES: &[Policy] = &[Policy::template(EXTRACTOR).propose(|scan, _| Outcome::of(proposals(scan)))];

/// One proposal per stdio entry point the project's files identify.
fn proposals(scan: &Scan) -> Vec<Value> {
    let project = crate::project::directory(scan.root);
    let read = |file: &str| super::files::whole(&project, file, MAX_MANIFEST);
    let files = scan.listing.files;
    let signal = detect::signals(files, &read).into_iter().next();
    let entries = detect::entry_points(files, &read);
    let several = entries.len() > 1;
    let mut taken = std::collections::BTreeSet::new();
    entries
        .into_iter()
        .map(|entry| {
            let id = proposal_id(&entry, several, &mut taken);
            let mut definition = scan.descriptor["template"].clone();
            definition["id"] = json!(id);
            definition["title"] = json!(format!("MCP server: {}", entry.name));
            definition["inputs"] = entry.inputs.clone();
            let adopted = scan
                .authored
                .iter()
                .find(|item| item["id"] == id.as_str() || (item["extractor"] == EXTRACTOR && item["inputs"] == entry.inputs))
                .and_then(|item| item["id"].as_str());
            let mut basis = json!({"pattern": entry.file, "count": 1, "examples": [entry.file], "file": entry.file});
            if let Some(signal) = &signal {
                basis["signal"] = json!({"file": signal.file, "what": signal.what});
            }
            super::candidate(scan.descriptor, &id, basis, adopted, definition)
        })
        .collect()
}

/// A proposal's ID, never one already `taken`: `mcp-server` for a project's only server; else its server's name, then
/// that with the file it was found in (two packages can name their bins alike), then numbered.
fn proposal_id(entry: &detect::EntryPoint, several: bool, taken: &mut std::collections::BTreeSet<String>) -> String {
    let named = format!("{EXTRACTOR}-{}", super::slug(&entry.name));
    let placed = format!("{named}-{}", super::slug(entry.file.trim_end_matches(".json")));
    let first = if several { named } else { EXTRACTOR.to_owned() };
    [first, placed.clone()]
        .into_iter()
        .chain((2..).map(|number| format!("{placed}-{number}")))
        .find(|id| taken.insert(id.clone()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_that_slug_alike_get_distinct_ids() {
        let entry = |name: &str, file: &str| detect::EntryPoint {
            name: name.to_owned(),
            inputs: serde_json::Value::Null,
            file: file.to_owned(),
        };
        let mut taken = std::collections::BTreeSet::new();
        let ids: Vec<String> = [
            entry("notes", "a/package.json"),
            entry("Notes", "b/package.json"),
            entry("notes", "b/package.json"),
            entry("tasks", ".mcp.json"),
        ]
        .iter()
        .map(|entry| proposal_id(entry, true, &mut taken))
        .collect();
        assert_eq!(
            ids,
            [
                "mcp-server-notes",
                "mcp-server-notes-b-package",
                "mcp-server-notes-b-package-2",
                "mcp-server-tasks"
            ]
        );
        assert_eq!(
            proposal_id(&entry("notes", ".vscode/mcp.json"), false, &mut Default::default()),
            "mcp-server"
        );
    }
}
