---
section: behaviour-changes
---

- **The summary bar writes a kind nothing names as written** (#1001). A count figure's `noun` is optional in the renderer protocol: a renderer that names no noun for a kind sends its count without one, and every host (the viewer, the Inspector, VS Code and the CLI's page text) writes it as the kind is extracted, with the count after it: `service (3)`, `depends-on (4) +1`, where they used to derive an English plural (`3 services`, `4 dependencies`). Kinds a renderer or the projection's `presentation.kinds` names read as before. A summary sentence a check matches for an undeclared kind needs the new form; declare the kind's noun to keep words.
