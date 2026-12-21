---
section: fixes
---

- **`typescript-public-api` preserves merged value surfaces for `interface` + `const` and `function` + `namespace` exports** (fixes #1452). An interface merged with a runtime value (`export interface Companion` + `export const Companion = { create(...) }`) previously emitted only the interface's instance members, and a function merged with a namespace (`export function run(...)` + `export namespace run { export const version = 1 }`) previously emitted only the function's call signatures. Both forms now emit their merged value members as static child members while preserving the interface or callable surface, so removing members such as `Companion.create` or `run.version` is reported as a removed member. A type-only re-export of such an interface (`export type { Companion }`) is a `type` entity without the companion's static or constructor members, as for type-only classes.
