//! The pages `show` and `compare` export beside an image: `--html` and `--pr-artifact`.

use anyhow::{Result, ensure};

use super::Png;

/// Fails before any extraction when a page can't be written: its file exists, or another output writes the same path.
pub(super) fn ready(png: &Png) -> Result<()> {
    let pages = [("--html", &png.html), ("--pr-artifact", &png.pr_artifact)];
    for (flag, path) in pages {
        let Some(path) = path else { continue };
        ensure!(
            std::fs::symlink_metadata(path).is_err(),
            "{} already exists; {flag} never overwrites files",
            path.display()
        );
        ensure!(
            png.images().iter().all(|(_, image)| image != path) && ![&png.frames, &png.apng].contains(&&Some(path.clone())),
            "{flag} and the image need different paths"
        );
    }
    ensure!(
        png.html.is_none() || png.html != png.pr_artifact,
        "--html and --pr-artifact need different paths"
    );
    Ok(())
}
