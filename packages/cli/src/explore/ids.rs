//! Candidate IDs a definition may have: one built from a long path is shortened, and a candidate whose definition is
//! still invalid is left out, so it can't fail a sweep, trial or adoption of the others.

use serde_json::{Value, json};

/// The longest projection ID a definition may have.
const MAX_ID: usize = 100;
/// Hexadecimal digits of the hash that keeps a shortened ID distinct.
const ID_HASH: usize = 8;

/// `candidates` with IDs a definition may have ([`capped`]), leaving out any whose definition is still invalid, so
/// one bad proposal can't fail a sweep, trial or adoption of the others.
pub(super) fn usable(candidates: Vec<Value>) -> Vec<Value> {
    candidates
        .into_iter()
        .filter_map(|mut candidate| {
            let id = capped(candidate["id"].as_str().unwrap_or_default());
            candidate["id"] = json!(id);
            if candidate["definition"].get("id").is_some() {
                candidate["definition"]["id"] = json!(id);
            }
            match crate::artifact::validate_definition(&candidate["definition"]) {
                Ok(_) => Some(candidate),
                Err(error) => {
                    let basis = &candidate["basis"];
                    let source = basis["file"].as_str().or_else(|| basis["examples"][0].as_str());
                    eprintln!(
                        "projections: warning: explore left out its candidate {id}{}: {error:#}",
                        source.map(|source| format!(" (from {source})")).unwrap_or_default()
                    );
                    None
                }
            }
        })
        .collect()
}

/// `id`, or, when it is longer than a definition's ID may be, its start and a hash of the whole of it: the same every
/// time, and different for different IDs.
fn capped(id: &str) -> String {
    use sha2::{Digest, Sha256};
    if id.len() <= MAX_ID {
        return id.to_owned();
    }
    let hash: String = Sha256::digest(id.as_bytes())
        .iter()
        .take(ID_HASH / 2)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let start: String = id.chars().take(MAX_ID - ID_HASH - 1).collect();
    format!("{}-{hash}", start.trim_end_matches(['-', '.', '_']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::trials;

    #[test]
    fn long_ids_are_shortened_the_same_way_every_time_and_stay_distinct() {
        let long = format!(
            "dotnet-public-api-{}-apphost-csproj",
            "src-installer-managed-microsoft-net-hostmodel".repeat(3)
        );
        let other = format!("{long}-2");
        let (first, second) = (capped(&long), capped(&other));
        assert_eq!(first, capped(&long));
        assert_ne!(first, second);
        assert!(
            first.len() <= MAX_ID && first.starts_with("dotnet-public-api-src-installer"),
            "{first}"
        );
        assert_eq!(capped("rust-public-api-core"), "rust-public-api-core");
        // A shortened ID is a valid definition's, and one candidate that is still invalid is left out, not fatal.
        let candidate = |id: &str| json!({"id": id, "definition": {"id": id, "extractor": "dotnet-public-api", "renderer": "api"}});
        let kept = usable(vec![candidate(&long), candidate("bad id"), candidate("dotnet-public-api-app")]);
        let ids: Vec<&str> = kept.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect();
        assert_eq!(ids, [first.as_str(), "dotnet-public-api-app"]);
        assert_eq!(kept[0]["definition"]["id"], first);
        assert_eq!(trials(&kept).len(), 2);
        assert!(trials(&[candidate("bad id")]).is_empty());
    }
}
