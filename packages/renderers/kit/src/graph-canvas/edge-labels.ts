// Edge labels (#739): which relationships carry a label, and what it says. Most carry none: a label names the kinds of
// the relationships between two cards only where their arrows alone would leave which is which ambiguous.
import {relationshipKindLabel} from '@githubnext/projections-schemas'
import {ambiguousKinds} from '../constants/react.js'

/**
 * The edge label rule: two cards' relationships are labelled only when relationships of more than one kind join them
 * one way (an Aspire front end that both references and waits for its API), as drawn: in the diff, in either
 * revision; animated, while both are drawn. Their arrows alone would say nothing of which is which; every other
 * relationship's kind is implied by the drawing (its cards, its color, the one kind the drawing has), so it carries no
 * label.
 */
export function kindsAmbiguous(kindsBetween: number): boolean {
  return kindsBetween >= ambiguousKinds
}

/**
 * A relationship kind's label as the vocabularies a comparison's extractions declare name it (the `relationshipKinds`
 * of each declared vocabulary), in plain words (`waits for`); `undefined` when none does. Never words made from the
 * kind's identifier.
 */
export function declaredKindLabels(model: {
  before?: {vocabularies?: readonly string[] | undefined} | undefined
  after?: {vocabularies?: readonly string[] | undefined} | undefined
}): (kind: string) => string | undefined {
  const declared = [...new Set([...(model.after?.vocabularies ?? []), ...(model.before?.vocabularies ?? [])])]
  return kind => relationshipKindLabel(declared, kind)
}

/** A stretch of a label's text in one tone: muted, or, in a comparison, its relationship's change hue. */
export type EdgeLabelTone = 'muted' | 'added' | 'removed' | 'modified' | 'renamed'

/** A run of a label's text: one kind's label, or the separator between two. */
export interface EdgeLabelPart {
  /** Its words: a kind's label, or the separator. */
  text: string
  /** Muted, or the change hue of the relationships it names (in the diff). */
  tone: EdgeLabelTone
  /**
   * How strongly its change hue is drawn, 0 to 1: its relationships' emphasis (`edgePaint`), so a kind is highlighted
   * in its own comparison step, never more than its line, and is muted where the host turns change highlighting off.
   */
  emphasis: number
}

/** What `edgeLabels` reads from a drawn relationship. */
export interface LabeledEdge {
  /** Its drawn key (a rewired relationship draws two). */
  key: string
  /** The card it starts at, as an entity row. */
  fromId: string
  /** The card it ends at, as an entity row. */
  toId: string
  /** Its kind as drawn (its After revision's, else its Before's). */
  kind: string
  /** Its change as drawn. */
  change: string
  /** Its emphasis as drawn (`DrawnLink.emphasis`): played step by step, its own step's. */
  emphasis: number
}

/**
 * `LabeledEdge` under its earlier, UK spelling.
 *
 * @deprecated Use `LabeledEdge` (deprecations: renderer-uk-names).
 */
export type LabelledEdge = LabeledEdge

/** What `edgeLabels` knows of the drawing. */
export interface EdgeLabelContext {
  /** Whether a comparison is drawn: only then does a kind's label take its relationship's change hue. */
  comparing: boolean
  /** How many kinds join two cards one way, as drawn. */
  kindsBetween: (fromId: string, toId: string) => number
  /** A kind's declared label (`declaredKindLabels`). */
  kindLabel: (kind: string) => string | undefined
}

/** A label: the relationships it names, drawn as one, and its text. */
export interface EdgeLabel {
  /** The drawn relationship that carries it, and draws the others' route. */
  key: string
  /** Every relationship it names, the carrier first. */
  members: string[]
  /** Its text, in runs of one tone each. */
  parts: EdgeLabelPart[]
}

const separator: EdgeLabelPart = {text: ' · ', tone: 'muted', emphasis: 0}
const changeTones: ReadonlyMap<string, EdgeLabelTone> = new Map([
  ['added', 'added'],
  ['removed', 'removed'],
  ['modified', 'modified'],
  ['renamed', 'renamed'],
])

/** A label's text as one string, as its tooltip and its width read it. */
export function labelText(label: Pick<EdgeLabel, 'parts'>): string {
  return label.parts.map(part => part.text).join('')
}

/**
 * The labels a drawing's relationships carry (`kindsAmbiguous`), and the relationships drawn by another's route: the
 * relationships one card has to another, of more than one kind, that changed alike (all added, say, or all unchanged)
 * are drawn as one route, the first's, whose one label names each kind once (`references · waits for`), in their
 * change's tone, each kind as highlighted as its own relationships (`EdgeLabelPart.emphasis`), so a kind whose step comes
 * later lights up then. Those that changed differently keep a route each, each labelled with its own kinds, so an
 * unchanged reference never looks removed beside a removed wait. A pair a kind of which no declared vocabulary names
 * (`declaredKindLabels`) carries no label and keeps a route each, as a pair with nothing to say.
 */
export function edgeLabels(edges: readonly LabeledEdge[], context: EdgeLabelContext): {labels: EdgeLabel[]; merged: ReadonlySet<string>} {
  const pairs = new Map<string, LabeledEdge[]>()
  for (const edge of edges) {
    if (!kindsAmbiguous(context.kindsBetween(edge.fromId, edge.toId))) continue
    const pair = JSON.stringify([edge.fromId, edge.toId])
    pairs.set(pair, [...(pairs.get(pair) ?? []), edge])
  }
  const tone = (edge: LabeledEdge): EdgeLabelTone => (context.comparing ? (changeTones.get(edge.change) ?? 'muted') : 'muted')
  const labels: EdgeLabel[] = []
  const merged = new Set<string>()
  for (const members of pairs.values()) {
    if (members.some(member => context.kindLabel(member.kind) === undefined)) continue
    const alike = new Map<string, LabeledEdge[]>()
    for (const member of members) alike.set(member.change, [...(alike.get(member.change) ?? []), member])
    for (const [carrier, ...others] of alike.values()) {
      if (!carrier) continue
      for (const other of others) merged.add(other.key)
      // Each kind once (a relationship drawn twice, or two of one kind, names it once), as highlighted as its most.
      const emphasisOf = new Map<string, number>()
      for (const member of [carrier, ...others]) {
        const text = context.kindLabel(member.kind) ?? ''
        emphasisOf.set(text, Math.max(emphasisOf.get(text) ?? 0, member.emphasis))
      }
      const kinds = [...emphasisOf.keys()]
      labels.push({
        key: carrier.key,
        members: [carrier, ...others].map(member => member.key),
        parts: kinds.flatMap((text, index) => {
          const part: EdgeLabelPart = {text, tone: tone(carrier), emphasis: emphasisOf.get(text) ?? 0}
          return index ? [separator, part] : [part]
        }),
      })
    }
  }
  return {labels, merged}
}

/** What `mergeGroups` reads of a layout's edge: its key, its cards, its kind and how it is drawn. */
export interface MergeableEdge {
  /** Its ID, as the groups `mergeGroups` returns are keyed. */
  id: string
  /** The card it leaves. */
  from: string
  /** The card it enters. */
  to: string
  /** Its relationship's kind, as `kindLabel` names it. */
  kind: string
  /** How its route is drawn (`LayoutEdge.bundle`). */
  bundle?: string | undefined
}

/**
 * Which of a layout's edges `edgeLabels` will draw as one labelled arrow, by edge ID: those joining one card to another,
 * of more than one kind (`kindsAmbiguous`) every one of which a declared vocabulary names, and drawn alike (one
 * `bundle`). Each such group's members share one key, so the router gives them one port and lays them out as the one
 * arrow they are drawn as, entering their target where a lone route would. Edges drawn as an arrow of their own have
 * none.
 */
export function mergeGroups(edges: readonly MergeableEdge[], kindLabel: (kind: string) => string | undefined): Map<string, string> {
  const pairs = new Map<string, MergeableEdge[]>()
  for (const edge of edges) {
    const pair = JSON.stringify([edge.from, edge.to])
    pairs.set(pair, [...(pairs.get(pair) ?? []), edge])
  }
  const groups = new Map<string, string>()
  for (const [pair, members] of pairs) {
    if (!kindsAmbiguous(new Set(members.map(member => member.kind)).size)) continue
    if (members.some(member => kindLabel(member.kind) === undefined)) continue
    const alike = new Map<string, MergeableEdge[]>()
    for (const member of members) alike.set(member.bundle ?? '', [...(alike.get(member.bundle ?? '') ?? []), member])
    for (const [bundle, group] of alike) {
      if (group.length < ambiguousKinds) continue
      for (const member of group) groups.set(member.id, `${pair}${bundle}`)
    }
  }
  return groups
}
