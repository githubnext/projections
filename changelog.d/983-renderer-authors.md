---
section: renderer-authors
---

- **`NoChanges` takes the projection, not a noun** (#895). The kit's `NoChanges` is now `<NoChanges projection={init.projection} />` and says the SDK's `noChangesWords` (from `@githubnext/projections-renderer-sdk/presentation`): the definition's noun, which `init.projection.noun` carries, else its title. `MountOptions.subjectNoun` now names only an absent subject (`AbsentDomain`); declare the noun in the definition (`presentation.noun`) instead.
