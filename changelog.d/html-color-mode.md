---
section: viewer
---

- **Pages open in a color mode you choose** (#NNNN). `projections show|compare --html FILE --color-mode dark` (or `light`) writes the color mode the page opens in, and `?color-mode=light|dark` in a viewer's or an `--html` page's link pins it over a written one, the Copilot app's and the system's. The reader's own choice of light or dark, VS Code's color theme and a framing page's still come first ([decision 0079](.decisions/0079-color-mode-and-theme.md)). Both color modes, or none, leaves the page to the reader's system, as before. See [HTML pages](docs/runner/html-pages.md#color-mode).
