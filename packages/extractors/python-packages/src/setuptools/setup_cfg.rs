//! What `setup.cfg` declares, read as Python's `configparser` reads it for setuptools.

use super::without_comment;

/// A `setup.cfg` value: the line its key is on, its nonempty lines (the key's own, then each continuation line)
/// without comment lines, and whether it continues past its key's line, which makes it a list of lines rather than of
/// `;`-separated items.
#[derive(Clone, Debug, Default)]
pub(super) struct CfgValue {
    pub(super) line: usize,
    pub(super) lines: Vec<(usize, String)>,
    pub(super) multiline: bool,
}

/// What `setup.cfg` declares: `[options] install_requires` and each extra of `[options.extras_require]`.
#[derive(Debug, Default)]
pub(super) struct SetupCfg {
    pub(super) install_requires: Option<CfgValue>,
    pub(super) extras_require: Vec<(String, CfgValue)>,
}

impl SetupCfg {
    fn finish(&mut self, section: &str, current: Option<(String, CfgValue)>) {
        let Some((key, mut value)) = current else {
            return;
        };
        value.lines.retain(|(_, text)| !text.is_empty());
        match section {
            "options" if key == "install_requires" => self.install_requires = Some(value),
            "options.extras_require" => {
                self.extras_require.retain(|(extra, _)| *extra != key);
                self.extras_require.push((key, value));
            }
            _ => {}
        }
    }
}

/// Reads `setup.cfg` as Python's `configparser` does for setuptools: sections, `key = value` (or `key: value`) with
/// keys in any case and `-` for `_`, indented continuation lines, and whole-line `#` and `;` comments.
pub(super) fn setup_cfg(text: &str) -> SetupCfg {
    let mut cfg = SetupCfg::default();
    let mut section = String::new();
    let mut current: Option<(String, CfgValue)> = None;
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if raw.starts_with([' ', '\t'])
            && let Some((_, value)) = current.as_mut()
        {
            if !trimmed.starts_with(['#', ';']) {
                value.lines.push((number, without_comment(trimmed).to_owned()));
                value.multiline = true;
            }
            continue;
        }
        cfg.finish(&section, current.take());
        if trimmed.starts_with(['#', ';']) {
            continue;
        }
        if let Some(name) = trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            section = name.trim().to_lowercase();
            continue;
        }
        let Some(at) = trimmed.find(['=', ':']) else {
            continue;
        };
        let key = trimmed[..at].trim().to_lowercase().replace('-', "_");
        let value = CfgValue {
            line: number,
            lines: vec![(number, without_comment(&trimmed[at + 1..]).to_owned())],
            multiline: false,
        };
        current = Some((key, value));
    }
    cfg.finish(&section, current.take());
    cfg
}
