import '@githubnext/projections-renderer-kit/react.css'
import './stage.css'
import './styles.css'
import './lines.css'
import './groups.css'
import './diff.css'
import {zoomControls} from '@githubnext/projections-renderer-kit'
import {mountRenderer} from '@githubnext/projections-renderer-kit/react'
import {defineControls} from '@githubnext/projections-renderer-sdk/protocol'
import {DatabaseRenderer} from './view.js'
import {databaseFacts} from './facts.js'
import {accepts} from './accepts.js'
import {databaseContext} from './scope.js'
import {declaredNouns} from './declared-nouns.js'

mountRenderer(DatabaseRenderer, {
  name: 'database',
  // The Changes scope lays out only the changed tables and their context (`databaseContext`: what each changed row
  // points at); a shown table's other columns fold into one row.
  scope: {layout: 'subset', parts: 'fold', context: databaseContext},
  accepts,
  // What a schema projection describes: "No schema changes" in the Changes scope of a comparison without any.
  subjectNoun: 'schema',
  subjectLabel: 'Schema',
  capabilities: {changeHighlighting: 'supported', comparisonModes: ['side-by-side', 'animated', 'swipe', 'diff']},
  // The schema's own words, cards first; the relationships that only attach columns, keys and enums to a table, or a
  // key to the table it references, are structure. Foreign keys are `foreign-key` or `relation` relationships.
  nouns: declaredNouns,
  // What the kind counts can't say: type and nullability changes, renames and the enums' values.
  facts: ({model}) => databaseFacts(model),
  // A table card's header is its name bar, tinted in its change's hue in the diff; the kit has no primitive for a table's
  // header, and its status is the kit's `ChangeStatus`, which the checks see.
  uncheckedSurfaces: {'.database-table > header': "A table's name bar; its status is the kit's ChangeStatus"},
  controls: defineControls([
    ...zoomControls,
    {
      id: 'showRelationships',
      label: 'Relationships',
      description: 'Draw foreign-key and many-to-many relationships between tables',
      type: 'toggle',
      default: true,
    },
  ]),
})
