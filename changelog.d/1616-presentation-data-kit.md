---
section: kit
---

- **`presentationFields` says which `data` fields are never a change** (#1616, decision 0052). `presentationFields({before, after})`, from `@githubnext/projections-schemas` and the renderer SDK, gives a matched pair's presentation fields by the Engine's rule. The kit's `diffModel` leaves them out of each entity's `fields`, and `fieldChanges`, `fieldLines` and `relationshipLines` take a `presentation` option that does the same.
