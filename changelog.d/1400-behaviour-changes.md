---
section: behaviour-changes
---

- **An exception a Python extractor's worker thread doesn't catch now fails the extraction** (#1400). It ends the extractor with a failure report and status 1, where before the thread died with its traceback on stderr and the extractor could finish without that thread's work. Catch exceptions inside a `threading.Thread` you start if the extractor should go on without it.
