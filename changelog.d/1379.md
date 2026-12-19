---
section: security
---

- **The renderer sandbox's gaps are tested and documented** (#1379). A browser suite tries, from a drawn renderer's frame in the viewer, the `--html` page and the pull request artifact page, in Chromium and WebKit, what the frame's sandbox and policy don't name. Navigating itself to another site, navigating the page and opening windows are refused everywhere. WebRTC reaches the network in both browsers, and a `preconnect` link opens a connection in WebKit: the suite records both, so a change in browsers is noticed. Renderer responses (the CLI's and `rendererResponseHeaders`) now send `X-DNS-Prefetch-Control: off`. The security guide's Layers 4 and 6 say what the sandbox does and doesn't stop, and that a hosted view may draw a repository's merged renderer from the base branch's push run when it granted trust, never anything from a pull request.
