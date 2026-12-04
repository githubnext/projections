---
section: fixes
---

- **A timed-out or cancelled extraction no longer leaves temporary files behind** (#PR). Each run of an extractor gets a private temporary directory (`TMPDIR`, `TMP` and `TEMP`) that the runner removes however the extractor ends, and a runner that was killed has its directories removed by the next run. `go-public-api` used to leave a `/tmp/go-build*` directory each time it timed out, enough to fill a disk over a sweep; Go now builds in a private `GOTMPDIR` inside that directory.
- **A full disk reads as one** (#PR). An extractor that fails with "no space left on device" now says the disk is full and how much space is free where its temporary files go. When there's too little space for a second copy of the repository, the automatic workspace strategy now says how much is free and how much a copy needs, rather than only that there's too little.
