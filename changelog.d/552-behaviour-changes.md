---
section: behaviour-changes
---

- **Extractors get Projections' own Go build cache in `GOCACHE`** (#552). The runner now sets `GOCACHE` for every extractor it runs on this machine, replacing a value the definition grants, so a granted `GOCACHE` (such as a CI's warmed build cache) is no longer used; set `PROJECTIONS_CACHE_DIR` to keep Projections' caches somewhere CI persists instead. `projections doctor` no longer fails a Go extractor that isn't granted `HOME` or `GOCACHE`, since it no longer needs either for its build cache. Containerized runs are unchanged.
