---
section: fixes
---

- **`go-public-api` compares `any` and `interface{}` as the same type** (#PR). The contract recorded each type as its source spelled it, so modernizing `interface{}` to `any`, which Go treats as the same type, was classified by the `api-compatibility` comparator as breaking changes to every parameter, field and constraint it touched. The contract now spells the empty interface `any` either way, so such a respelling is no compatibility change, while a real type change is still breaking. The signatures shown keep the source's spelling.
