---
section: fixes
---

- **A timed-out or cancelled extraction no longer leaves temporary files behind** (#PR). Each extractor run gets a private temporary directory (`TMPDIR`, `TMP`, and `TEMP`) that the runner removes when the extractor finishes or is killed. If the runner itself is killed, the next run cleans up its leftover directories. `go-public-api` used to leave a `/tmp/go-build*` directory after every timeout, enough to fill a disk over a sweep; Go now builds in a private `GOTMPDIR` inside that directory.
- **Full-disk errors now report free space** (#PR). An extractor that fails with "no space left on device" now says the disk is full and reports how much space is free where its temporary files go. When there isn't enough space for a second copy of the repository, the automatic workspace strategy now reports the free space and how much a copy needs, rather than only saying there is too little free disk space.
