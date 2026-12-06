---
section: fixes
---

- **A browser that exits while starting reports its exit status and output, not a timeout** (#527). `compare --png` and other renders said the browser "did not answer on its DevTools connection within 61 s" when it had exited in under a second, for example as root with its sandbox on. They now name the exit status, the browser's output and, as root, how to turn the sandbox off.
