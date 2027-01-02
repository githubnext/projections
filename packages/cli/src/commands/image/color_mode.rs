//! The color mode images draw in (`--color-mode`): light or dark (docs/concepts/themes.md: a color mode is light or
//! dark, and a theme is what Projections looks like in both).

use clap::ValueEnum;

use crate::snapshot;

/// Light or dark: which of a theme's two variants an image draws in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ColorMode {
    Light,
    Dark,
}

impl ColorMode {
    pub(in crate::commands) fn name(self) -> &'static str {
        match self {
            ColorMode::Light => "light",
            ColorMode::Dark => "dark",
        }
    }

    pub(in crate::commands) fn snapshot(self) -> snapshot::ColorMode {
        match self {
            ColorMode::Light => snapshot::ColorMode::Light,
            ColorMode::Dark => snapshot::ColorMode::Dark,
        }
    }
}
