---
section: behaviour-changes
---

- **`api-compatibility` can classify a TypeScript class, interface or alias change as `breaking` or `unknown` that it called `compatible`** (#1518). `typescript-public-api` now records their `typeParameters`, so changing or removing a type parameter's default, adding one without a default or removing one is `breaking`, and a rename or changed constraint is `unknown`; a policy that passed these as `compatible` may now fail them.
