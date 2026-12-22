---
section: viewer
---

- **`RendererFrame` takes the channel a host gives it** (#1582). A host that shows one renderer frame at a time and loads many in turn can pass each the same secret `channel`, 16 to 128 letters, digits, `_` or `-`: their documents share one address, so the browser keeps the renderer's compiled code once. By default each frame still gets a fresh nonce, and messages are admitted only from the frame's own window either way.
