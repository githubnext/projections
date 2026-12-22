//! A version 3 artifact's custom renderers: every renderer file it lists is there, as large and with the SHA-256 the
//! manifest says, under the name that digest gives it, and no other file is in their folders. Drawing one is the
//! consumer's decision (the base branch's push run, with `trust`); a reader only refuses an artifact that doesn't hold
//! what its manifest says.

use super::CONTRACT;
use crate::artifact;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

/// The kinds of a renderer entry's files, and of the runtimes'.
const FILES: [&str; 4] = ["document", "module", "stylesheet", "notices"];

/// Checks the renderers a manifest of `version` lists against the files in `directory`.
pub(super) fn verify(directory: &Path, manifest: &Value, version: u64) -> Result<()> {
    let layout = &CONTRACT.renderer;
    if version < layout.since {
        return Ok(());
    }
    // Each file once, by name, with its size: every entry that lists it is checked against that size.
    let mut listed = BTreeMap::new();
    let mut check = |kind: &str, file: &Value, what: &str| -> Result<()> {
        let location = &layout.files[kind];
        let digest = file["sha256"].as_str().context("Missing renderer file digest")?;
        ensure!(
            digest.len() == 64 && digest.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "Invalid renderer file digest"
        );
        let name = format!("{}{digest}{}", location.prefix, location.suffix);
        let size = match listed.get(&name) {
            Some(&size) => size,
            None => {
                let bytes = artifact::read_artifact(&directory.join(&name), location.max_bytes)?;
                ensure!(artifact::byte_sha256(&bytes) == digest, "{what} doesn't match its manifest");
                listed.insert(name, bytes.len());
                bytes.len()
            }
        };
        ensure!(file["bytes"] == size, "Wrong size for {what}");
        Ok(())
    };
    let renderers = manifest["renderers"].as_array().context("Missing renderers list")?;
    ensure!(renderers.len() <= CONTRACT.import().projections, "Too many renderers");
    let mut paths = BTreeSet::new();
    for entry in renderers {
        let path = entry["path"].as_str().context("Missing renderer path")?;
        ensure!(
            path == "."
                || (path.chars().count() <= layout.max_path_length
                    && !path.contains(['\\', '\0'])
                    && !(path.starts_with(|c: char| c.is_ascii_alphabetic()) && path.as_bytes().get(1) == Some(&b':'))
                    && !path.split('/').any(|part| matches!(part, "" | "." | ".."))),
            "Invalid renderer path {path}"
        );
        ensure!(paths.insert(path.to_owned()), "Duplicate renderer {path}");
        for kind in FILES {
            if let Some(file) = entry.get(kind) {
                check(kind, file, &format!("The renderer {path}'s {kind}"))?;
            }
        }
    }
    for runtime in manifest["runtimes"].as_array().context("Missing runtimes list")? {
        let name = runtime["name"].as_str().unwrap_or_default();
        check("runtime", runtime, &format!("The {name} runtime"))?;
    }
    // Nothing else is in the renderers' folders: an unlisted file is one the manifest doesn't vouch for.
    let folders: BTreeSet<&str> = layout
        .files
        .values()
        .map(|location| location.prefix.trim_end_matches('/'))
        .collect();
    for folder in folders {
        let folder_path = directory.join(folder);
        match fs::symlink_metadata(&folder_path) {
            Ok(metadata) => ensure!(metadata.is_dir() && !metadata.is_symlink(), "Invalid renderer directory {folder}"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        }
        for file in fs::read_dir(folder_path)? {
            let file = file?;
            ensure!(file.file_type()?.is_file(), "Expected a regular renderer file in {folder}");
            let name = format!("{folder}/{}", file.file_name().to_string_lossy());
            ensure!(listed.contains_key(&name), "Unlisted renderer file {name}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn written(directory: &Path, name: &str, bytes: &[u8]) -> Value {
        let path = directory.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
        json!({"sha256": artifact::byte_sha256(bytes), "bytes": bytes.len()})
    }

    #[test]
    fn a_version_3_artifact_holds_exactly_the_renderer_files_its_manifest_lists() {
        let directory = tempfile::tempdir().unwrap();
        let directory = directory.path();
        let html = b"<p>flags</p>";
        let document = written(directory, &format!("renderers/{}.html", artifact::byte_sha256(html)), html);
        let manifest = json!({
            "runtimes": [],
            "renderers": [
                {"path": "renderers/flags", "status": "built", "inputs": "a".repeat(64), "document": document, "manifest": {}},
                {"path": ".", "status": "not-produced", "diagnostics": []},
            ],
        });
        verify(directory, &manifest, 3).unwrap();
        // Versions before 3 carry none, whatever is there.
        verify(directory, &json!({}), 2).unwrap();
        let mut wrong = manifest.clone();
        wrong["renderers"][0]["document"]["bytes"] = json!(html.len() + 1);
        assert!(format!("{:#}", verify(directory, &wrong, 3).unwrap_err()).contains("Wrong size"));
        // A second entry that shares the first's document is checked against its size too.
        let mut shared = manifest.clone();
        let mut second = manifest["renderers"][0].clone();
        second["path"] = json!("renderers/other");
        second["document"]["bytes"] = json!(html.len() + 1);
        shared["renderers"].as_array_mut().unwrap().push(second);
        assert!(format!("{:#}", verify(directory, &shared, 3).unwrap_err()).contains("Wrong size for The renderer renderers/other"));
        let mut escaping = manifest.clone();
        escaping["renderers"][0]["path"] = json!("../outside");
        assert!(verify(directory, &escaping, 3).is_err());
        fs::write(directory.join("renderers/extra.js"), "alert(1)").unwrap();
        assert!(format!("{:#}", verify(directory, &manifest, 3).unwrap_err()).contains("Unlisted renderer file renderers/extra.js"));
        fs::remove_file(directory.join("renderers/extra.js")).unwrap();
        fs::write(
            directory.join(format!("renderers/{}.html", artifact::byte_sha256(html))),
            b"<p>other</p>",
        )
        .unwrap();
        assert!(verify(directory, &manifest, 3).is_err(), "a file that doesn't match its digest");
    }
}
