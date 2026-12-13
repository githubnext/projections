---
section: viewer
---

- **Side by side and swipe show again at once** (#PR). Once side by side or swipe has opened the before pane, the stage keeps that pane's frame while Diff or Animated shows, hidden: it isn't painted, takes no space and isn't focusable or in the accessibility tree. While it's hidden, it keeps getting the documents, filters, selection and theme, so switching back shows it as it is now, at the size it had, without loading its renderer again. On the package-dependencies example, returning to side by side took about 340 ms in Chromium and 480 ms in WebKit (a new frame, the renderer's bundle, init and layout each time) and now takes about 30 ms and 50 ms.
