// The graph canvas's callbacks held by what they return: a renderer may pass a new function on every render.
import {useState} from 'react'
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel} from '../../model.js'
import type {TransitionNode} from '../../graph-transition.js'
import type {GraphCanvasProps} from './props.js'

/** A row as the node a renderer's `describeStatus` reads: its change, wherever it is drawn. */
export function statusNode(row: EntityChange<Entity>): TransitionNode {
  return {...row, x: 0, y: 0, width: 0, height: 0, group: false, opacity: 1, local: 1}
}

/** A row's items as drawn: each revision's that has it. */
const sides = <T>(row: EntityChange<T>): T[] => [row.before, row.after].filter(side => side !== undefined)

/** What a callback returns for every item the model draws, read the way the canvas reads it. */
type Probe<V> = (value: V, model: ComparisonModel) => unknown

/** Each entity revision's answer. */
const ofEntities: Probe<((entity: Entity) => unknown) | undefined> = (value, model) =>
  value && model.entities.map(row => sides(row).map(value))

/** Each item ID's answer, entities and relationships. */
const ofIds: Probe<((id: string) => unknown) | undefined> = (value, model) =>
  value && [...model.entities, ...model.relationships].map(row => value(row.id))

/** Each relationship revision's answer. */
const ofRelationships: Probe<((relationship: Relationship) => unknown) | undefined> = (value, model) =>
  value && model.relationships.map(row => sides(row).map(value))

/** Each entity row's status, as the canvas asks it. */
const ofStatus: Probe<GraphCanvasProps['describeStatus']> = (value, model) => value && model.entities.map(row => value(statusNode(row)))

/** Each entity row's answer. */
const ofRows: Probe<((row: EntityChange<Entity>) => unknown) | undefined> = (value, model) => value && model.entities.map(row => value(row))

/** Each modified entity row's field changes: the canvas asks them of no other row. */
const ofModified: Probe<GraphCanvasProps['changedFields']> = (value, model) =>
  value && model.entities.map(row => (row.status === 'modified' ? value(row) : undefined))

/** Each modified relationship row's field changes, or `false` for none drawn: the canvas asks them of no other row. */
const ofModifiedRelationships: Probe<GraphCanvasProps['changedRelationshipFields']> = (value, model) => {
  if (value === undefined || value === false) return value
  return model.relationships.map(row => (row.status === 'modified' ? value(row) : undefined))
}

/** A callback as last kept: the function, the model it answered for, and its key, its answers for every item. */
interface Held<V> {
  value: V
  model: ComparisonModel
  key: string
}

/**
 * `value` as it was last kept while it answers the same for every item of `model` (`probe`): a new function with the
 * same answers is the same callback. A model of its own answers anew, as a kept function may answer differently for
 * its items.
 */
function useSettled<V>(value: V, model: ComparisonModel, probe: Probe<V>): V {
  const [held, setHeld] = useState<Held<V>>()
  const current = held?.model === model ? held : undefined
  if (current?.value === value) return value
  const key = JSON.stringify([probe(value, model)])
  if (current?.key === key) return current.value
  setHeld({value, model, key})
  return value
}

/**
 * The canvas's props with each presentation callback, a pure function of an item that says how it is drawn, kept as it
 * was while what it returns for every item the model draws stays the same. A renderer may pass new functions on every
 * render, inline: the canvas sizes its cards and lays out again only when one returns something else, or the model
 * changes. Event handlers (`onSelect`, `onOpen`) pass through as they are.
 */
export function useSettledCallbacks(props: GraphCanvasProps): GraphCanvasProps {
  const {model} = props
  return {
    ...props,
    detail: useSettled(props.detail, model, ofEntities),
    prose: useSettled(props.prose, model, ofEntities),
    kindLine: useSettled(props.kindLine, model, ofEntities),
    describeStatus: useSettled(props.describeStatus, model, ofStatus),
    badges: useSettled(props.badges, model, ofEntities),
    subtitle: useSettled(props.subtitle, model, ofEntities),
    icon: useSettled(props.icon, model, ofEntities),
    accent: useSettled(props.accent, model, ofEntities),
    relationshipColor: useSettled(props.relationshipColor, model, ofRelationships),
    holdsChanges: useSettled(props.holdsChanges, model, ofIds),
    aliases: useSettled(props.aliases, model, ofIds),
    synthetic: useSettled(props.synthetic, model, ofIds),
    syntheticAction: useSettled(props.syntheticAction, model, ofEntities),
    compact: useSettled(props.compact, model, ofRows),
    changedFields: useSettled(props.changedFields, model, ofModified),
    changedRelationshipFields: useSettled(props.changedRelationshipFields, model, ofModifiedRelationships),
  }
}
