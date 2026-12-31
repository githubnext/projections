---
section: fixes
---

- **Doctor asks a `prepare` step's Python launcher with the step's own environment** (#PR). When a step ran a bare `python3` or `python` that was found only under another name, doctor asked that launcher's version with nothing but `PATH` and `SystemRoot`, so a version manager's shim that needs a variable the step declares (`PYENV_VERSION`, say) was reported missing though the step ran. It's now asked with the variables the step receives, with their values from your environment, still only outside the checkout, from a fresh temporary directory and with a `PATH` that leaves out the checkout; one inside the checkout still counts as found and never runs.
