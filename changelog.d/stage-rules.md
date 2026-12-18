---
section: behaviour-changes
---

- **A TypeScript stage's name is its extractor's namespace and its own name**. `Stage.name` and the pipeline operations take a `StageName` (`` `${string}/${string}` ``, such as `shop/audit`), so the compiler rejects a stage named without a namespace: rename yours, for example `audit` to `shop/audit`. The TypeScript built-in libraries' names are namespaced too and exported as one constant each: `EFFECT_DI.SERVICES` is `effect-di/services` (formerly `STAGE_SERVICES`, `services`), with `NESTJS_DI` and `TYPESCRIPT_PUBLIC_API` alike.
