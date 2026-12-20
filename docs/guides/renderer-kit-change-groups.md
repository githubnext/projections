# Renderer kit: identical changes

A pull request often makes the same change to many items: one middleware call
added to 40 routes, or the same timeout added to five CI jobs. Laid out one card
each, the picture becomes a long row of near-identical cards, and the few
changes that differ get lost in it. In the Changes scope, the canvas draws each
group of identical changes (`identicalGroupMinimum`, four, or more) as one card
that counts them and opens in place, as it does mass changes. The comparison
says which changes are one, in its [`groups`](../contracts/comparisons.md), so
every renderer and host shows the same groups: `comparisonModel` carries them
into `ComparisonModel.groups`, by their rows, and the canvas draws them as they
say (a kit renderer declares the `groups` capability, so the host sends them).
For a comparison written before groups, the kit's own rule finds them
(`identicalChangeGroups`), the same rule as the default comparator's. That rule
is structural, never by text: changes group when they have the same status and
the same delta (each field that changed, with the same value before and after).
Entities must also share their kind and container. Relationships must share one
end, the same item, while their other ends are items of one kind. So 40 routes
gaining the same `requireAuth` call is one group, while a call to another
middleware, or a timeout moved to the same value from a different one, stays a
change of its own. A group of entities becomes a card in their change's style
("5 jobs modified") that holds the fields they changed, so the renderer's field
lines draw the shared change once. A group of relationships folds the unchanged
items at their other ends into one neutral card ("40 routes", its status "Added
· 40") with one link, in the members' change, for them all. When the comparison
says what a group's members share (its `summary`, which a comparator file's
`groups` section writes), the canvas draws it as the card's subtitle. Labels
count in the kind's declared words, as a fold's do; a kind with none is written
as extracted with its count ("job (5) modified", "route (40)"). A group is drawn
so only when nothing else would be hidden: members that hold other cards, or
other ends that are changed or drawn for anything else, stay on their own cards.
The card's `data-entity-id` starts `pk-same:` (`isIdenticalGroup`), and it lists
every member, and the items at their ends, in `data-entity-aliases`, so nothing
is uncounted: the summary bar and the host's counts still count each change.
`foldIdenticalChanges` draws the groups for a renderer that lays out its own
model, and `groupIdenticalChanges={false}` turns them off. Grouping is for
genuine repetition, not a substitute for modeling: when one shared helper gains
a caller, an extractor should model that one changed relationship, not a derived
change on every path through the helper.

```ts
import {foldIdenticalChanges, identicalChangeGroups} from '@githubnext/projections-sdk/kit'
import {useKindNoun} from '@githubnext/projections-sdk/kit/react'

// A renderer that lays out its own model draws the same groups the canvas does,
// with the groups the person opened in `open`.
const noun = useKindNoun()
const folded = foldIdenticalChanges(model, identicalChangeGroups(model), {open, noun, locale})
```
