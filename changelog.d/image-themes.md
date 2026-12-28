---
section: viewer
---

- **Images take a theme** (#N). `projections show|compare --png`, `--apng` and `--frames` draw in the theme `--theme` names, a built-in theme (`projector`, `github`, `claude`, `chatgpt`, `t3code`) or a theme seed, as the `--html` page and `view --theme` take one: `--theme github --color-mode light,dark` draws GitHub's light and dark images from one layout ([decision 0079](.decisions/0079-color-mode-and-theme.md)). `projections view screenshot --theme THEME` and the `screenshot` agent tool's `theme` do the same. Without a theme, images draw in Projections' own, as before. See [images](docs/runner/images.md).
