---
section: fixes
---

- **`python-public-api` no longer reads an `__all__` that the module changes in ways it doesn't model** (#1530). A module that declared `__all__` and then removed from it (`__all__.remove("b")`, `.pop()`, `.clear()`, `del __all__[0]`, `del __all__[1:]`) or changed it otherwise (`.insert(...)`, `__all__ *= 2`, `__all__[0] = "b"`) had its declared `__all__` reported as its API, with no warning. Such a module's `__all__` now counts as computed: the extraction warns, naming the line, and its public names follow the naming rule instead.
