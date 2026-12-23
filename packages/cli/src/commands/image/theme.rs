//! `--theme` on `show` and `compare`: the themes images draw in (`light`, `dark` or both), or a theme seed that colors
//! the `--html` page, as `view --theme` takes one.

use std::path::Path;

use anyhow::{Result, ensure};

use super::{Png, Theme};

/// What one `--theme` gives: the themes images draw in, or a theme seed that colors the `--html` page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeOption {
    /// `light`, `dark` or both, comma-separated: what `--png`, `--apng` and `--frames` draw in.
    Images(Vec<Theme>),
    /// A theme seed, checked, as its compact JSON (`view::theme::read`).
    Seed(String),
}

/// One `--theme`: `light`, `dark` or a comma-separated list of them, else a theme seed as `view --theme` takes it (a
/// built-in seed's name, inline JSON or a JSON file). The two never overlap: no seed's name is `light` or `dark`, JSON
/// starts with `{`, and a seed file named `light` or `dark` is `./light`.
pub(super) fn theme_option(text: &str) -> Result<ThemeOption, String> {
    let named: Option<Vec<Theme>> = text
        .split(',')
        .map(|name| match name.trim() {
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        })
        .collect();
    if let Some(themes) = named {
        return Ok(ThemeOption::Images(themes));
    }
    let trimmed = text.trim();
    let preset = crate::view::theme::PRESETS.iter().any(|(name, _)| *name == trimmed);
    if !preset && !trimmed.starts_with('{') && !Path::new(text).is_file() {
        let presets: Vec<&str> = crate::view::theme::PRESETS.iter().map(|(name, _)| *name).collect();
        return Err(format!(
            "{text} is neither light, dark nor light,dark (the themes images draw in) nor a theme seed for --html: a built-in seed's name ({}), inline JSON or a JSON file",
            presets.join(", ")
        ));
    }
    crate::view::theme::read(text)
        .map(ThemeOption::Seed)
        .map_err(|error| format!("{error:#}"))
}

impl Png {
    /// The themes images draw in, in `--theme`'s order: light when it names none.
    pub(super) fn image_themes(&self) -> Vec<Theme> {
        let themes: Vec<Theme> = self
            .theme
            .iter()
            .flat_map(|option| match option {
                ThemeOption::Images(themes) => themes.clone(),
                ThemeOption::Seed(_) => Vec::new(),
            })
            .collect();
        if themes.is_empty() { vec![Theme::Light] } else { themes }
    }

    /// The theme seed `--theme` gives the `--html` page, as its compact JSON.
    pub(super) fn seed(&self) -> Option<&str> {
        self.theme.iter().find_map(|option| match option {
            ThemeOption::Seed(seed) => Some(seed.as_str()),
            ThemeOption::Images(_) => None,
        })
    }

    /// Fails when `--theme` mixes its two forms, or gives one where nothing takes it: the themes images draw in need an
    /// image, and a seed colors only the `--html` page.
    pub(super) fn check_theme(&self) -> Result<()> {
        let seeds = self.theme.iter().filter(|option| matches!(option, ThemeOption::Seed(_))).count();
        let named = self.theme.len() > seeds;
        let images = self.png.is_some() || self.plays();
        ensure!(
            seeds == 0 || (seeds == 1 && !named),
            "--theme takes light, dark or light,dark (the themes images draw in), or one theme seed (the --html page's colors), not both"
        );
        ensure!(
            !named || images,
            "--theme light, dark or light,dark is the theme images draw in, so it needs --png, --apng or --frames; to color the --html page, give --theme a theme seed"
        );
        if seeds == 0 {
            return Ok(());
        }
        ensure!(
            !images,
            "A theme seed colors the --html page; --png, --apng and --frames draw in light, dark or light,dark, so write the image in another run"
        );
        ensure!(
            self.html.is_some(),
            "A theme seed colors the --html page, so --theme with one needs --html FILE{}",
            if self.pr_artifact.is_some() {
                "; the --pr-artifact page takes GitHub's look"
            } else {
                ""
            }
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_is_the_themes_images_draw_in_or_a_seed_for_the_page() {
        assert_eq!(
            theme_option("light,dark").unwrap(),
            ThemeOption::Images(vec![Theme::Light, Theme::Dark])
        );
        assert_eq!(theme_option(" dark ").unwrap(), ThemeOption::Images(vec![Theme::Dark]));
        let ThemeOption::Seed(seed) = theme_option("claude").unwrap() else {
            panic!("a built-in seed's name is a seed");
        };
        assert!(seed.contains(r##""background":"#191919""##), "{seed}");
        assert_eq!(
            theme_option(r##"{"dark": {"background": "#000"}}"##).unwrap(),
            ThemeOption::Seed(r##"{"dark":{"background":"#000"}}"##.into())
        );
        // A file named like a theme is read by its path.
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("light");
        std::fs::write(&file, r##"{"light":{"background":"#fff"}}"##).unwrap();
        assert_eq!(
            theme_option(file.to_str().unwrap()).unwrap(),
            ThemeOption::Seed(r##"{"light":{"background":"#fff"}}"##.into())
        );
        // Neither form: a word that names no theme and no seed, or a seed the page would refuse.
        let error = theme_option("sepia").unwrap_err();
        assert!(
            error.contains("neither light, dark nor light,dark") && error.contains("claude"),
            "{error}"
        );
        assert!(theme_option("light,sepia").unwrap_err().contains("neither"));
        let error = theme_option(r##"{"light": {"background": "white"}}"##).unwrap_err();
        assert!(error.contains("theme.light.background isn't a color"), "{error}");
    }
}
