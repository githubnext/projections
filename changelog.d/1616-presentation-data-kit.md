---
section: kit
---

- **`presentationFields` says which `data` fields are never a change** (#1616, decision 0052). `presentationFields({before, after})`, from `@githubnext/projections-schemas` and the renderer SDK, gives a matched pair's presentation fields by the Engine's rule. The kit's `diffModel` leaves them out of each entity's `fields`, `fieldChanges`, `fieldLines` and `relationshipLines` take a `presentation` option that does the same. The graph canvas's relationship lines, the graph renderer's card change lines and its architecture status reasons leave them out too; badges and header numbers that show one still mark it ([#1625](https://github.com/githubnext/projections/issues/1625)).
