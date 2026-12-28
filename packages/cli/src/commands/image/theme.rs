//! `--theme` on `show` and `compare`: the theme the `--html` page is drawn in, a built-in theme's name or a theme seed as
//! `view --theme` takes one (decision 0079); or, deprecated, `light`, `dark` or both, the color modes images draw in
//! under `--color-mode`'s former name.

use anyhow::{Result, ensure};

use super::{ColorMode, Png};

/// What one `--theme` gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeArgument {
    /// `light`, `dark` or both, comma-separated: `--color-mode`'s former form, deprecated.
    ColorModes(Vec<ColorMode>),
    /// A theme, as the page's `?theme=` takes it (`view::theme::read`): a built-in theme's name, or a seed's compact JSON.
    Theme(String),
}

/// One `--theme`: `light`, `dark` or a comma-separated list of them, else a theme as `view --theme` takes it (a built-in
/// theme's name, inline JSON or a JSON file). The two never overlap: no built-in theme is named `light` or `dark`, JSON
/// starts with `{`, and a seed file named `light` or `dark` is `./light`.
pub(super) fn theme_argument(text: &str) -> Result<ThemeArgument, String> {
    let named: Option<Vec<ColorMode>> = text
        .split(',')
        .map(|name| match name.trim() {
            "light" => Some(ColorMode::Light),
            "dark" => Some(ColorMode::Dark),
            _ => None,
        })
        .collect();
    if let Some(modes) = named {
        return Ok(ThemeArgument::ColorModes(modes));
    }
    crate::view::theme::read(text)
        .map(ThemeArgument::Theme)
        .map_err(|error| format!("{error:#}"))
}

impl Png {
    /// The color modes `--theme` gives in its deprecated form, `--color-mode`'s former name, in order.
    pub(super) fn former_color_modes(&self) -> Vec<ColorMode> {
        self.theme
            .iter()
            .flat_map(|argument| match argument {
                ThemeArgument::ColorModes(modes) => modes.clone(),
                ThemeArgument::Theme(_) => Vec::new(),
            })
            .collect()
    }

    /// The theme `--theme` gives the `--html` page, as the page's `?theme=` takes it.
    pub(super) fn page_theme(&self) -> Option<&str> {
        self.theme.iter().find_map(|argument| match argument {
            ThemeArgument::Theme(theme) => Some(theme.as_str()),
            ThemeArgument::ColorModes(_) => None,
        })
    }

    /// Fails when `--theme` is given twice over, or where nothing takes it: its former form, color modes, needs an image
    /// and no `--color-mode`, and a theme colors only the `--html` page.
    pub(super) fn check_theme(&self) -> Result<()> {
        let themes = self
            .theme
            .iter()
            .filter(|argument| matches!(argument, ThemeArgument::Theme(_)))
            .count();
        let former = self.theme.len() > themes;
        let images = self.png.is_some() || self.plays();
        ensure!(
            themes == 0 || (themes == 1 && !former),
            "--theme takes one theme: a built-in theme's name or a theme seed"
        );
        ensure!(
            !former || self.color_mode.is_empty(),
            "--theme light, dark or light,dark is --color-mode's former name: give --color-mode alone"
        );
        ensure!(
            !former || images,
            "--color-mode (formerly --theme light, dark or light,dark) is the color mode images draw in, so it needs --png, --apng or --frames"
        );
        if themes == 0 {
            return Ok(());
        }
        ensure!(
            !images,
            "A theme colors the --html page; --png, --apng and --frames don't take one, so write the image in another run"
        );
        ensure!(
            self.html.is_some(),
            "A theme colors the --html page, so --theme with one needs --html FILE{}",
            if self.pr_artifact.is_some() {
                "; the --pr-artifact page is drawn in GitHub's theme"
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
    fn a_theme_is_a_built_in_name_or_a_seed_and_light_or_dark_is_the_former_color_mode() {
        assert_eq!(
            theme_argument("light,dark").unwrap(),
            ThemeArgument::ColorModes(vec![ColorMode::Light, ColorMode::Dark])
        );
        assert_eq!(theme_argument(" dark ").unwrap(), ThemeArgument::ColorModes(vec![ColorMode::Dark]));
        assert_eq!(theme_argument("github").unwrap(), ThemeArgument::Theme("github".into()));
        assert_eq!(theme_argument("projector").unwrap(), ThemeArgument::Theme("projector".into()));
        assert_eq!(
            theme_argument(r##"{"dark": {"background": "#000"}}"##).unwrap(),
            ThemeArgument::Theme(r##"{"dark":{"background":"#000"}}"##.into())
        );
        // A file named like a color mode is read by its path.
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("light");
        std::fs::write(&file, r##"{"light":{"background":"#fff"}}"##).unwrap();
        assert_eq!(
            theme_argument(file.to_str().unwrap()).unwrap(),
            ThemeArgument::Theme(r##"{"light":{"background":"#fff"}}"##.into())
        );
        // Neither: a word that names no built-in theme, or a seed the page would refuse.
        let error = theme_argument("sepia").unwrap_err();
        assert!(error.contains("neither a built-in theme") && error.contains("projector"), "{error}");
        assert!(theme_argument("light,sepia").is_err());
        let error = theme_argument(r##"{"light": {"background": "white"}}"##).unwrap_err();
        assert!(error.contains("theme.light.background isn't a color"), "{error}");
    }
}
