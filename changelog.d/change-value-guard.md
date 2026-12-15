---
section: kit
---

- **The kit never writes a changed value as JSON** (#PR). `formatValue` writes a short list or flat object as a literal, as code writes it (`["web", "api"]`, `{ cpu: 2, memory: "4Gi" }`), and a deeper or longer one by its shape (`list of 40 items`); the new `valueLiteral` and `valueShape` give each alone. A field line between two values too deep or long to write is a summary naming the paths that changed in them (`changedDetails`, `FieldLine.details`: `payload details changed: [0].run, [1].run and 3 more`), drawn on a diff card wrapped to its width. `formatChange` tells apart values that read alike by quoting the string side, and `ValueChange` writes lists that read alike as literals.
