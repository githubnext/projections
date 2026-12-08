---
section: behaviour-changes
---

- **A sweep cell's `counts` holds `entities` and `relationships`** (#661). `explore --sweep --json` and `--json-lines`, the `sweep` tool and the service's `/api/sweep` reported a cell's `counts` as its changes by status (`{"added": 25}`); they are now by collection, then status (`{"entities": {"added": 13}, "relationships": {}}`), and the cell's `changes` is their total, which no longer counts containment on its own. Read `counts.entities` where you read `counts`.
