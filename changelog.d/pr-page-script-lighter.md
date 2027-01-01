---
section: viewer
---

- **Pull request artifact and HTML export pages are lighter: their script leaves out what they never run** (#TBD). A page presents only the document the CLI wrote into it, so its script no longer carries the Inspector's runner views (fixtures and their renderer checks, Explore, snapshots), the runner's client or the JSON schemas' validators, which checked again what the CLI's Engine already checked. The script is 0.8 MB smaller (1.9 MB to 1.1 MB), so a pull request artifact page is 0.23 MB smaller and an `--html` page 0.8 MB smaller. Pages look and work as before.
