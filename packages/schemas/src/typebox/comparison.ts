import Type from 'typebox'
import {Data, JsonValue} from './extraction.js'
import {annotated, Closed, define} from './support.js'
import {maxChangeIds, maxComparisonChanges, maxComparisonGroups, maxContextIds, maxUnrecordedValues, maxVariedValues} from '../constants.js'

const document = 'comparison'

const Text = define(document, 'text', Type.String({minLength: 1}))
const Ids = define(document, 'ids', Type.Array(Text, {maxItems: maxChangeIds, uniqueItems: true}))

/** A change's `status`, the `ChangeStatus` type. */
export const ChangeStatusName = Type.Enum(['added', 'removed', 'modified', 'unchanged'])
/** A change's `correspondence`, the `Correspondence` type. */
export const CorrespondenceName = Type.Enum(['exact', 'declared', 'split', 'merge', 'none'])
/** A change's `collection`, the `Collection` type. */
export const CollectionName = Type.Enum(['entities', 'relationships'])

const one = {minItems: 1, maxItems: 1}
const when = (condition: object, then: object) => ({if: {properties: condition}, then: {properties: then}})

/** The JSON Schema of `Varied`, the comparison schema's `$defs/varied`. */
export const VariedSchema = define(
  document,
  'varied',
  Closed(
    {
      path: annotated(Text, {description: 'The concrete pointer into the item, under `/data/`.'}),
      within: Type.Boolean({description: 'Whether the difference is within the declared tolerance.'}),
      reason: Type.Optional(
        annotated(Text, {
          description:
            "Why a tolerance couldn't be applied: only when a spread was unavailable and no other bound held, or a generated value is on one side only.",
        }),
      ),
      generated: Type.Optional(
        Type.Literal(true, {description: 'A generated value, judged by its basis: within exactly when the bases are equal.'}),
      ),
      because: Type.Optional(
        Type.Array(Text, {
          minItems: 1,
          uniqueItems: true,
          description: "A generated value's basis parts that differ, in UTF-16 order; absent when the bases are equal.",
        }),
      ),
    },
    {description: 'One volatile value that differs between a matched pair.'},
  ),
)

/**
 * The JSON Schema of `Unrecorded`, the comparison schema's `$defs/unrecorded`: a fact known to one side of a matched
 * pair only, with a value there other than its default.
 */
export const UnrecordedSchema = define(
  document,
  'unrecorded',
  Closed(
    {
      path: Type.Array(Type.Union([Text, Type.Integer({minimum: 0, description: 'A position in a list of values.'})]), {
        minItems: 1,
        description: "The fact's concrete path under `data`.",
      }),
      side: Type.Enum(['before', 'after'], {description: 'The side that records it.'}),
      value: annotated(JsonValue, {description: 'Its value there.'}),
    },
    {
      description:
        "A fact only one side's extractor recorded, holding a value other than its default there; or a key of an open object, such as `contract.native`, that only one side has. The other side's extractor didn't record it, so whether the item changed in it is unknown.",
    },
  ),
)

const ContextIds = define(
  document,
  'contextIds',
  Type.Array(Text, {
    maxItems: maxContextIds,
    uniqueItems: true,
    description: "Item IDs of one revision, entities or relationships, in UTF-16 order; never the change's own.",
  }),
)

/** The JSON Schema of a change's `context`, the comparison schema's `$defs/context`. */
export const ContextSchema = define(
  document,
  'context',
  Closed(
    {
      before: ContextIds,
      after: ContextIds,
      rules: Type.Optional(
        Type.Array(Text, {
          minItems: 1,
          uniqueItems: true,
          description: "The comparator's `context` rules that added IDs, in its file's order; absent when the core's context is all of it.",
        }),
      ),
    },
    {
      description:
        "The other items a person needs to read the change, in each revision (a removal's in `before`): the core's context, a changed relationship's endpoints and the items containing what changed, and what comparator rules add. Present only on a change whose status or identity changed, and only when it names an item. Renderers receive it only when they declare the `context` capability.",
    },
  ),
)

/**
 * The JSON Schema of a `Change`, the comparison schema's `$defs/change`, with the ID counts and statuses each
 * correspondence allows; `validate-comparison` checks the IDs against the extractions.
 */
export const ChangeSchema = define(
  document,
  'change',
  Closed(
    {
      id: annotated(Text, {
        description: 'Unique within the comparison: by convention the first after ID, or the before ID for removals.',
      }),
      collection: CollectionName,
      before: Ids,
      after: Ids,
      status: ChangeStatusName,
      correspondence: CorrespondenceName,
      varied: Type.Optional(
        Type.Array(VariedSchema, {
          minItems: 1,
          maxItems: maxVariedValues,
          description:
            'The volatile values that differ, sorted by path; present exactly when one does. Only on `exact` and `declared` changes. An `exact` change whose every difference is within is `unchanged` and belongs to no step.',
        }),
      ),
      unrecorded: Type.Optional(
        Type.Array(UnrecordedSchema, {
          minItems: 1,
          maxItems: maxUnrecordedValues,
          description:
            "Facts only one side recorded, each with a value other than its default there, in path order; present exactly when there is one. Only on `exact` and `declared` changes, which they make `modified`. The Engine computes them from each side's `fluency` and `unrecorded`, and a comparison that lists others is invalid.",
        }),
      ),
      unrecordedOnly: Type.Optional(
        Type.Literal(true, {
          description:
            'The facts in `unrecorded` are the only difference: nothing else differs and the pair is `exact`. The item may not have changed at all.',
        }),
      ),
      summary: Type.Optional(Text),
      context: Type.Optional(ContextSchema),
    },
    {
      allOf: [
        when({status: {const: 'added'}}, {before: {maxItems: 0}, after: one, correspondence: {const: 'none'}}),
        when({status: {const: 'removed'}}, {before: one, after: {maxItems: 0}, correspondence: {const: 'none'}}),
        when({correspondence: {enum: ['exact', 'declared']}}, {before: one, after: one, status: {enum: ['modified', 'unchanged']}}),
        when(
          {correspondence: {const: 'split'}},
          {before: one, after: {minItems: 2}, status: {enum: ['modified', 'unchanged']}, varied: false, unrecorded: false},
        ),
        when(
          {correspondence: {const: 'merge'}},
          {before: {minItems: 2}, after: one, status: {enum: ['modified', 'unchanged']}, varied: false, unrecorded: false},
        ),
        when({correspondence: {const: 'none'}}, {status: {enum: ['added', 'removed']}, varied: false, unrecorded: false}),
        {if: {required: ['unrecorded']}, then: {properties: {status: {const: 'modified'}}}},
        {if: {required: ['unrecordedOnly']}, then: {required: ['unrecorded'], properties: {correspondence: {const: 'exact'}}}},
      ],
    },
  ),
)

/** The JSON Schema of a `Step`, the comparison schema's `$defs/step`: one or more distinct change IDs. */
export const StepSchema = define(
  document,
  'step',
  Closed({
    changes: Type.Array(Text, {minItems: 1, maxItems: maxComparisonChanges, uniqueItems: true}),
    kind: Type.Optional(Type.Enum(['remove', 'restructure', 'add'])),
    summary: Type.Optional(Text),
  }),
)
const Steps = define(document, 'steps', Type.Array(StepSchema, {maxItems: maxComparisonChanges}))

/**
 * The JSON Schema of a `ComparisonGroup`, the comparison schema's `$defs/group`: two or more distinct change IDs, in
 * UTF-16 order.
 */
export const GroupSchema = define(
  document,
  'group',
  Closed(
    {
      id: annotated(Text, {description: "Unique among the comparison's groups: by convention its first member's ID."}),
      changes: Type.Array(Text, {
        minItems: 2,
        maxItems: maxComparisonChanges,
        uniqueItems: true,
        description:
          'Its members, by change ID in UTF-16 order: changes of one collection and one status, never `unchanged`, each in no other group.',
      }),
      summary: Type.Optional(annotated(Text, {description: 'What the members share, in words, when the comparator says.'})),
    },
    {
      description:
        'Changes a person reads as one: the same change to items of the same kind, such as one middleware call added to 40 routes. A count, never an omission: each member is still a change of its own, in its step.',
    },
  ),
)

/**
 * The JSON Schema of a `Comparison`, the root of the published `comparison/v0.json`: `reverseSteps` exactly when
 * `order.reverse` is `explicit`. Structure only; the engine's `validate-comparison` checks a comparison against both
 * extractions.
 */
export const ComparisonSchema = define(
  document,
  undefined,
  Closed(
    {
      protocolVersion: Type.Literal(0),
      changes: Type.Array(ChangeSchema, {maxItems: maxComparisonChanges}),
      steps: Steps,
      order: Type.Optional(Closed({reverse: Type.Enum(['mirror', 'explicit'])})),
      reverseSteps: Type.Optional(Steps),
      variation: Type.Optional(
        Closed(
          {
            within: Type.Integer({minimum: 0, description: 'Unchanged changes with `varied`: variation within tolerance only.'}),
            beyond: Type.Integer({
              minimum: 0,
              description: 'Modified changes with at least one `varied` value beyond tolerance.',
            }),
          },
          {description: 'Present exactly when a change has `varied`.'},
        ),
      ),
      groups: Type.Optional(
        Type.Array(GroupSchema, {
          maxItems: maxComparisonGroups,
          description:
            'Groups of identical changes, which renderers may draw as one. Comparators write it, an empty list when no changes group; a comparison without it predates groups, and a renderer may group by its own rule. Renderers receive it only when they declare the `groups` capability.',
        }),
      ),
      metadata: Type.Optional(Data),
    },
    {
      description:
        'How one extraction became another: correspondence, status, optional summaries and presentation order. Never positions, colors or timing.',
      if: {required: ['order'], properties: {order: {properties: {reverse: {const: 'explicit'}}}}},
      then: {required: ['reverseSteps']},
      else: {not: {required: ['reverseSteps']}},
    },
  ),
)
