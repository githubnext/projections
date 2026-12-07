---
section: renderers
---

- **Runtime policy sets CRD violations' values as code** (#555). A violation such as `"Policy_Mode" doesn't match ^[a-z][a-z-]*$` now shows the value it found, the pattern and the values it allows in monospace, as its path already was.
