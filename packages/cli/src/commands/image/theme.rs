//! `--theme` on `show`, `compare` and `view screenshot`: the theme images and the `--html` page are drawn in, a built-in
//! theme's name or a theme seed, as `view --theme` takes one (docs/concepts/themes.md). It takes no color mode: that is
//! `--color-mode`.

use std::path::Path;

use anyhow::{Result, ensure};

use super::{ColorMode, Png};

/// One `--theme`, as given: a built-in theme's name, inline JSON or a JSON file, read once the command knows its -C
/// directory ([`Png::resolve_theme`]). `light`, `dark` or both are color modes, so they are refused, naming
/// `--color-mode`; a seed file named `light` or `dark` is `./light`.
pub(in crate::commands) fn theme_argument(text: &str) -> Result<String, String> {
    let color_modes = text.split(',').all(|name| matches!(name.trim(), "light" | "dark"));
    if color_modes {
        return Err(format!(
            "{} names color modes, not a theme: use --color-mode {}",
            text.trim(),
            text.trim()
        ));
    }
    Ok(text.to_owned())
}

impl Png {
    /// Reads and checks the theme `--theme` gives, a seed file's path as the -C directory `directory` has it, so a theme
    /// the page would refuse fails before any work; it then holds the theme as the page's `?theme=` takes it
    /// (`view::theme::read`), a built-in theme's name or a seed's compact JSON.
    pub fn resolve_theme(&mut self, directory: &Path) -> Result<()> {
        if let Some(theme) = &mut self.theme {
            *theme = crate::view::theme::read(&crate::view::theme::in_directory(theme, directory))?;
        }
        Ok(())
    }

    /// Fails when `--theme` is given where nothing takes it: a theme colors images and the `--html` page.
    pub(super) fn check_theme(&self) -> Result<()> {
        let images = self.png.is_some() || self.plays();
        ensure!(
            self.theme.is_none() || images || self.html.is_some(),
            "A theme colors images and the --html page, so --theme needs --png, --apng, --frames or --html FILE{}",
            if self.pr_artifact.is_some() {
                "; the --pr-artifact page is drawn in GitHub's theme"
            } else {
                ""
            }
        );
        Ok(())
    }
}

/// `view screenshot`'s `--theme`, read and checked with a seed file's path in the -C directory `directory`, as the
/// snapshot page's `?theme=` takes it. `--page` takes none, since it captures the page as it is.
pub(in crate::commands) fn screenshot_theme(theme: Option<&str>, page: bool, directory: &Path) -> Result<Option<String>> {
    let Some(given) = theme else { return Ok(None) };
    ensure!(!page, "--page captures the viewer's page as it is, so it takes no --theme");
    Ok(Some(crate::view::theme::read(&crate::view::theme::in_directory(given, directory))?))
}

/// The color modes `--color-mode` gives, in order; light without it.
pub(super) fn color_modes(given: &[ColorMode]) -> Vec<ColorMode> {
    if given.is_empty() { vec![ColorMode::Light] } else { given.to_vec() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_is_a_built_in_name_or_a_seed_and_never_a_color_mode() {
        for modes in ["light", " dark ", "light,dark"] {
            let refused = theme_argument(modes).unwrap_err();
            assert!(refused.contains("use --color-mode"), "{refused}");
        }
        // Anything else is a theme, read once the command knows its -C directory.
        assert_eq!(theme_argument("site.json").unwrap(), "site.json");
        assert_eq!(theme_argument("light,sepia").unwrap(), "light,sepia");
        /// The image options `--theme given --html page.html` parse to.
        #[derive(clap::Parser)]
        struct Given {
            #[command(flatten)]
            png: Png,
        }
        let resolved = |given: &str, directory: &Path| {
            let mut png = <Given as clap::Parser>::parse_from(["projections", "--html", "page.html", "--theme", given]).png;
            png.resolve_theme(directory).map(|()| png.theme.unwrap())
        };
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(resolved("github", directory.path()).unwrap(), "github");
        assert_eq!(
            resolved(r##"{"dark": {"background": "#000"}}"##, directory.path()).unwrap(),
            r##"{"dark":{"background":"#000"}}"##
        );
        // A seed file's path is the -C directory's, and one named like a color mode is read by its path.
        std::fs::write(directory.path().join("light"), r##"{"light":{"background":"#fff"}}"##).unwrap();
        assert_eq!(
            resolved("./light", directory.path()).unwrap(),
            r##"{"light":{"background":"#fff"}}"##
        );
        // Neither: a word that names no built-in theme and no file, or a seed the page would refuse.
        let error = format!("{:#}", resolved("sepia", directory.path()).unwrap_err());
        assert!(error.contains("neither a built-in theme") && error.contains("projector"), "{error}");
        let error = format!(
            "{:#}",
            resolved(r##"{"light": {"background": "white"}}"##, directory.path()).unwrap_err()
        );
        assert!(error.contains("theme.light.background isn't a color"), "{error}");
    }
}
