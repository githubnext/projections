//! What this CLI can do, which `projections --version --json` lists (a `projections.version` document), so a script or
//! host running a CLI it didn't build asks it, rather than trying an option and reading the words it's refused in
//! (decision 0234).

use serde_json::{Value, json};

/// What this CLI can do, each a stable name a consumer checks for before relying on it. An option or output a consumer
/// needs to detect adds one; none is removed while what it names is still accepted.
pub const CAPABILITIES: &[&str] = &[
    // `--apng FILE` records a comparison's playback as an animated PNG.
    "apng",
    // `--apng` and `--frames` record each of two color modes (`--color-mode light,dark`) in one run.
    "apng-color-modes",
    // `--color-mode MODE` chooses light or dark, in `show`, `compare` and `view screenshot`.
    "color-mode",
    // `--png` draws each of two color modes (`--color-mode light,dark`) in one run.
    "color-modes",
    // `--theme` takes a theme's name or seed for images, not only a color mode.
    "image-themes",
    // `init --json` prints a `projections.init` document, and a refusal's `projections.error` code.
    "init-json",
    // `--locale TAG` words images and pages in a language.
    "locale",
    // `--max-width WIDTH` caps an image's width.
    "max-width",
    // `compare` refuses two extractions it can't compare with the code `NOT_COMPARABLE` and the `part` that differs.
    "not-comparable",
    // `--notes FILE` writes the notes and warnings drawing gives as a `projections.notes` document.
    "notes-file",
    // `--no-pr-artifact-art` leaves the Projections mark out of a `--pr-artifact` page.
    "pr-artifact-art",
    // `--renderer-bundle FILE` draws with a custom renderer's bundle.
    "renderer-bundle",
];

/// The `projections.version` document: this CLI's version, its capabilities and the sets of extractor helpers it
/// embeds ([`crate::assets::embedded_helper_sets`]).
pub fn document() -> Value {
    json!({
        "format": "projections.version",
        "version": 0,
        "cli": crate::VERSION,
        "capabilities": CAPABILITIES,
        "helpers": crate::assets::embedded_helper_sets(),
    })
}

/// Whether `arguments` (the command line after the program) ask for the `projections.version` document: `--version` (or
/// `-V`) and `--json`, in either order, and nothing else.
pub fn asks_for_document<S: AsRef<std::ffi::OsStr>>(arguments: &[S]) -> bool {
    let is = |argument: &S, names: &[&str]| names.iter().any(|name| argument.as_ref() == std::ffi::OsStr::new(name));
    arguments.len() == 2
        && arguments.iter().any(|argument| is(argument, &["--version", "-V"]))
        && arguments.iter().any(|argument| is(argument, &["--json"]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_document_is_asked_for_by_version_and_json_alone() {
        assert!(asks_for_document(&["--version", "--json"]));
        assert!(asks_for_document(&["--json", "-V"]));
        assert!(!asks_for_document(&["--version"]));
        assert!(!asks_for_document(&["show", "--json"]));
        assert!(!asks_for_document(&["--version", "--json", "show"]));
    }

    #[test]
    fn capabilities_are_sorted_and_unique() {
        let mut sorted = CAPABILITIES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, CAPABILITIES);
        let document = document();
        assert_eq!(document["format"], "projections.version");
        assert_eq!(document["capabilities"].as_array().unwrap().len(), CAPABILITIES.len());
    }
}
