---
section: renderer-authors
---

- **Renderers can tell a static image from a live view** (`RendererEnvironment.medium`). A frame drawn as a static image or recording (the CLI's `--png`, `--apng` and `--frames`, and so a pull request's images) receives `medium: 'static'` in its `init` and `environment`; nothing can be clicked, zoomed or scrolled there. The SDK marks its document root `data-medium="static"`, so a stylesheet can drop controls that only act, and kit renderers read it with `useMedium()`. Hosts set it with `ProjectionOptions.medium`, and `ProjectionController.medium` reports it to the host's own chrome. Absent means `interactive`, so existing renderers and hosts are unchanged. See [Renderer frames](docs/contracts/renderer-frames.md).
