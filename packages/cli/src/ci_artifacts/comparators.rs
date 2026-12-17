//! A repository path identifies a comparator. Only a checked digest names a file on disk.

use super::CONTRACT;
use crate::artifact;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path, sync::Arc};

pub(super) type Files = BTreeMap<String, Arc<[u8]>>;

pub(super) fn read(directory: &Path, manifest: &Value, version: u64) -> Result<Files> {
    let layout = &CONTRACT.comparator;
    let mut files = Files::new();
    let mut copies = Files::new();
    let folder = directory.join(layout.prefix.trim_end_matches('/'));
    let present = match fs::symlink_metadata(&folder) {
        Ok(metadata) => {
            ensure!(metadata.is_dir() && !metadata.is_symlink(), "Invalid comparator directory");
            true
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    if version >= layout.since {
        let listed = manifest["comparators"].as_array().context("Missing comparators list")?;
        ensure!(listed.len() <= CONTRACT.import().projections, "Too many comparator files");
        for entry in listed {
            let path = entry["path"].as_str().context("Missing comparator path")?;
            ensure!(
                path.chars().count() <= layout.max_path_length
                    && !path.contains(['\\', '\0'])
                    && !(path.starts_with(|c: char| c.is_ascii_alphabetic()) && path.as_bytes().get(1) == Some(&b':'))
                    && !path.split('/').any(|part| matches!(part, "" | "." | ".."))
                    && projections_comparator_runtime::is_comparator_file(path),
                "Invalid comparator path {path}"
            );
            let digest = entry["sha256"].as_str().context("Missing comparator digest")?;
            ensure!(
                digest.len() == 64 && digest.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                "Invalid comparator digest"
            );
            let name = format!("{digest}{}", layout.suffix);
            if !copies.contains_key(&name) {
                let bytes = artifact::read_artifact(&folder.join(&name), layout.max_bytes)?;
                ensure!(
                    artifact::byte_sha256(&bytes) == digest,
                    "Comparator {path} doesn't match its manifest"
                );
                copies.insert(name.clone(), bytes.into());
            }
            let bytes = &copies[&name];
            ensure!(entry["bytes"] == bytes.len(), "Wrong comparator size for {path}");
            ensure!(
                files.insert(path.to_owned(), bytes.clone()).is_none(),
                "Duplicate comparator {path}"
            );
        }
    }
    if present {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            ensure!(entry.file_type()?.is_file(), "Expected a regular comparator file");
            let name = entry.file_name();
            ensure!(
                name.to_str().is_some_and(|name| copies.contains_key(name)),
                "Unlisted comparator {name:?}"
            );
        }
    }
    Ok(files)
}
