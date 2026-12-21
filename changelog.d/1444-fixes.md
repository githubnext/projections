---
section: fixes
---

- **A prepare step's relative program is found from the step's directory on Windows** (#1444). A step whose program is a relative path with a directory in it, such as `[".venv\\Scripts\\python.exe", "-m", "pip", "install", ...]`, was looked up from the directory `projections` ran in, not the step's `directory` or the revision's workspace. It now runs the program in the step's directory, as on macOS and Linux.
