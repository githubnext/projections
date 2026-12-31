# Renderer kit: the kit's words

The kit's components show a few fixed words of their own: the status words
(Added, Removed, Modified, Renamed), a table's Change heading, an absent
revision's titles, the graph canvas's empty states and the like, and one sign:
the arrow an inline diff draws between a removed value and the added value that
replaces it (`inline-diff.replaced-by`, `→`), which a right-to-left renderer may
turn around. Each is one whole message in one catalog, `kitMessages`, with a
stable ID (`status.added`, `table.change-heading`, `absent.not-in-revision`) and
its English default; `KitMessageId` names every ID. A kit renderer words any of
them its own way with `MountOptions.messages`, and every ID it leaves out stays
English:

```tsx
import type {ViewOptions} from '@githubnext/projections-sdk/kit/react'

export const options: ViewOptions = {
  messages: {'status.added': 'Añadido', 'status.removed': 'Eliminado', 'table.change-heading': 'Cambio'},
}
```

A renderer with its own entry passes the same `messages` to `mountRenderer`. A
blank word keeps its English, except `legend.entity-kinds`, which a blank word
leaves out of the legend.

The kit's components read them themselves; a renderer gives the kit's
framework-free helpers that word a change (`statusParts`, `describeChange`,
`foldLabel`) its words with `useKitMessages()`. `statusLabels` is still the
English. A renderer's own words are its own catalog (`defineMessages`, below).

The kit's words with arguments (a count, a noun, a name) are Unicode
MessageFormat 2 messages in the same catalog, each a whole sentence:
`fold.unchanged`, `absent.missing`, `graph.label` and the rest
(`KitMessageArguments` lists each one's arguments). A renderer replaces one with
MessageFormat 2 that takes the same arguments, and the kit formats it, its
plurals and numbers in English, the language of the kit's catalog and of a
renderer's replacements:

```tsx
export const options: ViewOptions = {
  messages: {
    'fold.unchanged': `.input {$count :integer}
.local $things = {$noun :kit:noun count=$count}
{{{$count} {$things} sin cambios}}`,
  },
}
```

`:kit:noun` says a noun's form for a count (`1 workflow`, `2 workflows`),
`:kit:list` joins a list as the language does, `:kit:case` sets the case a word
starts with and `:kit:bytes` says a whole number of bytes for people; the
[functions](../design/proposals/internationalization.md#functions) lists them
all. `:kit:bytes` says whole mebibytes (`64 MiB`), else mebibytes to one decimal
with a half rounded up (`1.5 MiB`), from one mebibyte; whole kibibytes, rounded
down (`812 KiB`), from one kibibyte; and bytes below that, in the language's
word for them (`2 octets`), except that English says `bytes` for every count
(`1 bytes`), as the extractor SDKs' messages say the count beside it
(`{$limit :integer useGrouping=never} bytes ({$limit :kit:bytes})`). Its number
is in the message's language, its digits grouped only from five (`1023 KiB`,
`10,240 MiB`), and it takes no options. A number a person types back, such as an
exit code or a setting's byte count, is `:integer useGrouping=never`, whose
digits a separator would make another number. `:kit:list` takes `serial=false`
to drop English's serial comma (`a, b and c`), `item=code` to say each item as
code and `separator=|…|` to join the items with that literal instead of the
language's words, as a path does
(`{$path :kit:list item=code separator=| → |}`). An identifier inside a message
is `{#code}…{/code}` markup. The renderer SDK's `formatMessageParts` gives it,
and each item of an `item=code` list, as a `code` piece, which the kit draws as
`Code`; `formatMessage` says it as its text, or with `{code: 'prose'}` as a
prose code span (`codeSpan`), as comparators' messages are written. A
replacement that isn't MessageFormat 2, or takes other arguments than the
English, keeps the English and logs an error; `kitMessageProblems` lists them
for a renderer's own tests. `formatKitMessage(id, args, messages)` formats one
outside the kit's components, its arguments typed by the ID. An argument that is
data (a label, a path) is wrapped in Unicode's first-strong isolates (U+2068 and
U+2069), so a right-to-left label can't reorder the sentence around it; nouns,
lists and numbers aren't, so a fold's label keeps its length.

Words only assistive technology hears (a graph card's or relationship's
accessible name, the `was`/`now` around a changed value, `HttpRoute`'s method
change) are messages too (`graph.card`, `graph.clauses`, `value.was-now`,
`route.method-changed` and the rest), formatted without isolates, since spoken
words have no bidirectional reordering to guard against: `formatKitMessage`
takes `{isolate: false}` for them. Where the values are drawn on their own, the
kit puts the message's words around them in visually hidden text, in the
message's order (`spokenGaps`), so a replacement keeps `$before` before
`$after`.

## A renderer's own words

A renderer declares its own words as the kit declares its: one typed catalog of
English defaults, each a whole MessageFormat 2 message with a stable ID.
`defineMessages` gives back the words and `useMessage(id, args?)`, typed by
them, so an ID the renderer doesn't have fails to type-check:

```tsx
import {defineMessages, mountRenderer} from '@githubnext/projections-sdk/kit/react'

export const {words, useMessage} = defineMessages({
  /** The heading of the list of tools. */
  'tools.heading': 'Tools',
  /** How many tools the list holds. */
  'tools.count': '{$count :integer} tools',
})

function Tools({count}: {count: number}) {
  return <h2>{useMessage('tools.heading')} ({useMessage('tools.count', {count})})</h2>
}

mountRenderer(View, {name: 'tools', capabilities, words})
```

`messages` rewords a renderer's own words as it does the kit's.

## In the viewer's language

Languages are data, passed as `MountOptions.catalogs` (or a view's
`options.catalogs`): a map from a BCP 47 locale to a catalog of the kit's words
and the renderer's own in that language, typed by their English, so an ID
neither has fails to type-check, and fails to mount for a plain JavaScript
caller. A renderer keeps each language as a TypeScript module beside its English
(`messages.fr.ts`), with notes for translators as doc comments, and its build
imports them: nothing loads a catalog at run time, and an exported page carries
only the catalogs it was given.

```tsx
// messages.pt-BR.ts
import type {RendererCatalog} from '@githubnext/projections-sdk/kit/react'
import type {words} from './messages.js'

export const ptBR: RendererCatalog<typeof words> = {
  'status.added': 'Adicionado',
  /** "Ferramentas" is the usual word in Brazilian docs. */
  'tools.heading': 'Ferramentas',
}

// view.tsx
export const options: ViewOptions<typeof words> = {words, catalogs: {'pt-BR': ptBR}}
```

The frame's locale (the viewer's) chooses among them one message at a time: an
override in `messages` first, then its locale (`pt-BR`), each shorter tag
(`pt`), then English. A message keeps the locale it was found in and is
formatted there, its plurals and numbers included, so an English fallback reads
as English. Every message in a catalog is MessageFormat 2, one without arguments
included (`{{…}}` quotes text that would otherwise need escaping), while an
override of a word without arguments in `messages` is said as written. A
translation that isn't MessageFormat 2, or takes other arguments than its
English, is left out with an error, and the next locale's is said.

A host may also send the definition's catalogs for the frame's chain (`messages`
in `init` and `environment`, see the
[frames contract](../contracts/renderer-frames.md)). At each locale of the
chain, the definition's rewording of a kit or renderer message comes before the
renderer's catalog, so a definition can say its own terms in its projection's
views; an override in `messages` still comes first. The kit says the
definition's own text in the viewer's language too: its title, its nouns, with
their forms for each plural category, their cases and their gender, and its
fields' phrases (`localizedProjection`, from the renderer SDK). A noun keeps the
locale it was found in, so `:kit:noun` says its form by that language's plural
rules: a Polish noun says `przepływ`, `przepływy` and `przepływów` for 1, 2
and 5.

A few kit words with arguments still say their English, put together in
English's order rather than worded by a message:

- What a summary line of a card says changed inside a value
  (`details changed: {paths} and {count} more`).
- A field's declared phrase after its name (`@acme/web requires`): a catalog may
  word the phrase, but a card always puts it after the name, in English's order.
- A diff card's `and {count} more changes`, and `and {count} more` after a
  field's members.

The host says its own words, the summary bar's and the PNG footer's included, as
messages of `hostMessages`: a count and its noun (`summary.count`), a change
count's accessible name (`summary.delta`: `3 tables added`) and what the Changes
scope hides (`scope.hiding`, `scope.hidden-short`) agree with the viewer's noun.
The host's settings menu, its scope switch's choices and their tooltips
(`Show every item (412)`), the play button's name and what the summary bar says
where a projection isn't present throughout (`Added in this change`) still say
English. Each of these is tracked in
[#1903](https://github.com/githubnext/projections/issues/1903).

Words a renderer declares to the host and words the kit measures for layout
can't be replaced yet either: the zoom and sort controls' labels (`Zoom in`,
`Sort by`, `Changes first`), legend labels (`No extension`, `{count} more`), a
card's `Inferred` note and an outside system's group (`Data`, `Cache`). The kit
sizes its status cells and graph cards for the renderer's words, up to a third
of the frame's width for a status cell, but it counts their characters rather
than measuring their font, and a width a renderer measures itself from
`statusParts(change)` is measured in English. So a much wider word may end in an
ellipsis there, whole in its tooltip.
