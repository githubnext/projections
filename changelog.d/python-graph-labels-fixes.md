---
section: fixes
---

- **The Python extractor SDK's `Graph` keeps `labelFormat` and `labelParts`** (#0). Building a graph from entities or relationships that carry label formatting dropped both fields, so a text label could render as code. They are now preserved.
