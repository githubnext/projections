---
section: behaviour-changes
---

- **The Engine's extraction limits rise** (#564). Extractions may hold up to 250,000 entities and 500,000 relationships in up to 128 MiB, the published `extraction/v0.json` schema allows as many, and saved artifacts may be up to 320 MiB, so a check or consumer that relied on the old 10,000-entity, 8 MiB bounds to reject documents no longer does. The CLI holds each extraction to its definition's limits (50,000 entities and 64 MiB by default). Large extractions cost memory: the CLI uses roughly 20 to 60 times an extraction's size while it extracts and compares. The GitHub Action accepts documents up to 320 MiB, and the default comparator module may grow its memory to 4 GiB, bounded by its host.
