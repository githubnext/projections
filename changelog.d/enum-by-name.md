---
section: fixes
---

- **`typescript-public-api` writes an enum by its name when it's optional or in a union** (#PR). TypeScript spreads an enum into its members inside a union, so `order?: AssetOrder` was written `order?: "asc" | "desc"` and `ReleaseType | null` as every value of the enum, and adding a value to the enum modified every declaration with such a member. A union holding all of an enum's members now writes the enum's name, one member is written `AssetOrder.Asc`, and the enum's own declaration still lists its values.
