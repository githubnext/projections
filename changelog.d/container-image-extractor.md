---
section: built-ins
---

- **`container-image` reads Containerfiles and Dockerfiles** (#1611). Each build stage, the base image it starts from and how it is pinned (digest, tag or none), the files it downloads with `curl`, `wget` or `ADD` and whether a checksum checks them, and the packages `apt-get install` and `apk add` install, pinned or not, as `architecture/v0`. It reads files only, with no `--trust` and no network; its library, `containerfile`, lets a team add a recognizer for its own install idiom or a rule such as an approved registry.
