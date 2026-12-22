---
section: fixes
---

- **python-dependencies reads a setuptools project's `install_requires`, and says when nothing declares the dependencies** (#PR, #1632). A project that declares its dependencies in `setup.cfg` (`[options] install_requires` and `[options.extras_require]`) or passes them to `setup()` in `setup.py` showed only `(project root)`, so `compare` reported no dependency changes when one was added. They're now the project's `dependencies` and `optionalDependencies`, as are the files a `file:` directive or `[tool.setuptools.dynamic]` names. `setup.py` is read as text and never run, so it needs no `--trust`: only literal lists of strings are read. A value it computes, `**` arguments to `setup()`, or a project nothing declares dependencies for is now a warning and a limitation of the extraction, so a graph of the project alone never passes for one without dependencies. Thanks to @wizziez for the report and repro.
