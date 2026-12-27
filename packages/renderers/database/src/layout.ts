import {openingFloorPx} from '@githubnext/projections-renderer-sdk/presentation'
import {
  createTextSizer,
  defaultChrome,
  type CardExtra,
  type CardText,
  type MeasureText,
  type RowText,
  type TextChrome,
  type TextSizer,
} from './text.js'
import {columnsLayout} from './columns-layout.js'
import {schemaMetrics, type SchemaLayout, type SchemaModel} from './schema.js'
import {layerDepths} from './schema-model.js'
import {laneAssignments, stackLayout, type LaneSharing} from './stack-layout.js'
import {columnCardWidth, layoutPlan, stackGutter, type LayoutPlan} from './layout-plan.js'
import {gapGrowth, widenGaps} from './links.js'
import {wrapRanks} from './wrapped-ranks.js'
import {bandsOf, crossesNamespaces, sharedOrder, withGroups} from './groups.js'
import {headerNames} from './names.js'
import {groupMetrics} from './constants.js'

/** The width a grouped schema's frame adds to its columns of cards: its boxes' padding each side. */
const groupRoom = 2 * groupMetrics.pad

/**
 * Relationship-aware layout for `database/v0`: tables become ERD cards, ranked
 * from referenced (principal) tables on the left to dependent tables on the
 * right, with one link per foreign key drawn between the participating rows.
 * Which arrangement a schema takes at the frame's width is `layoutPlan`'s.
 */

function rankCount(model: SchemaModel): number {
  return model.tables.length ? Math.max(...model.rank.values()) + 1 : 0
}

/**
 * One ranking over every stage: a card's depth among the links of every stage (`layerDepths`), so cards keep their
 * relative columns across the comparison. With namespaces (`order`), a key between two of them ranks neither table, so
 * each namespace is ranked by its own keys.
 */
function sharedDepths(models: readonly SchemaModel[], order?: readonly string[]): Map<string, number> {
  const tables = [...new Set(models.flatMap(model => model.tables))]
  const edges = new Map<string, {from: string; to: string}>()
  for (const model of models) {
    for (const link of model.links) {
      if (order && crossesNamespaces(model, link)) continue
      edges.set(`${link.principal}\u0000${link.dependent}`, {from: link.principal, to: link.dependent})
    }
  }
  return layerDepths(tables, [...edges.values()])
}

/**
 * Every stage's columns from one ranking over all of them (`sharedDepths`), with columns no card of a stage uses closed
 * up. So a card a later stage adds or a dependency it introduces inserts a column
 * rather than reshuffling the others.
 */
/**
 * Every stage's columns from wrapped ranks (`wrapRanks`), with no column closed up: a column a stage leaves empty stays
 * as a gap. Closing it would slide every card right of it sideways by a column, its links sweeping behind the cards
 * they pass, while a stage of a large grid can spare a column's room.
 */
function fixedColumns(models: readonly SchemaModel[], column: ReadonlyMap<string, number>): SchemaModel[] {
  return models.map(model => ({...model, rank: new Map(model.tables.map(table => [table, column.get(table) ?? 0]))}))
}

function stageRanks(models: readonly SchemaModel[], column: ReadonlyMap<string, number>): SchemaModel[] {
  return models.map(model => {
    const used = [...new Set(model.tables.map(table => column.get(table)!))].toSorted((a, b) => a - b)
    const dense = new Map(used.map((value, index) => [value, index]))
    return {...model, rank: new Map(model.tables.map(table => [table, dense.get(column.get(table)!)!]))}
  })
}

/** What laying out a comparison's stages starts from: the namespaces' order, the sizer and every stage's ranks. */
interface Prepared {
  order: readonly string[] | undefined
  sizer: TextSizer
  depth: Map<string, number>
  models: SchemaModel[]
}

function prepared(
  source: readonly SchemaModel[],
  measure?: MeasureText,
  chrome?: TextChrome,
  extra?: (card: string) => CardExtra,
  namespaces?: readonly string[],
): Prepared {
  // The order every scope shares, when the view knows it (`namespace-order.ts`), else this layout's own.
  const order = namespaces ?? sharedOrder(source)
  const depth = sharedDepths(source, order)
  return {order, sizer: stageSizer(source, order, measure, chrome, extra), depth, models: stageRanks(source, depth)}
}

/** The plan the stages take (`layoutPlan`), with the room namespaces' boxes and a stack's placed lanes take. */
function planOf({order, sizer, models}: Prepared, available: number, links: boolean, chrome?: TextChrome): LayoutPlan {
  const {maxStackedCard} = schemaMetrics
  // What the widest card needs to show its text on one line; `layoutPlan` gives cards that where the frame has room, and
  // with less, text wraps and rows grow.
  const need = Math.max(
    0,
    ...[...new Set(models.flatMap(model => model.tables))].map(card =>
      sizer.cardNeed(card, [...new Set(models.flatMap(model => model.columns.get(card) ?? []))]),
    ),
  )
  const ranks = Math.max(1, ...models.map(rankCount))
  const plan = layoutPlan(available, {
    ranks,
    need,
    floor: openingFloorPx / (chrome ?? defaultChrome).smallestText,
    selfLoops: links && models.some(model => model.links.some(link => link.dependent === link.principal)),
    lanes: sharing =>
      !links
        ? 0
        : Math.max(
            0,
            ...models.flatMap(model =>
              [...laneAssignments(model, maxStackedCard, sizer, undefined, sharing, bandsOf(model, order)).values()].map(
                index => index + 1,
              ),
            ),
          ),
  })
  // Namespaces' boxes add their padding round the cards (`withGroups`): where the frame has room, the cards leave it,
  // so the schema is drawn at its size rather than scaled to fit. A box's edge never stacks a schema whose ranks fit.
  if (plan.mode === 'columns') return order ? {...plan, cardWidth: columnCardWidth(available - groupRoom, ranks, need)} : plan
  else if (plan.mode === 'stack') return stackPlan(plan, {order, sizer, models}, links)
  else return plan
}

/** A stack's plan with a gutter wide enough for every stage's lanes as they are placed (`placedLanes`); none without links. */
function stackPlan(
  plan: Extract<LayoutPlan, {mode: 'stack'}>,
  {order, sizer, models}: Pick<Prepared, 'order' | 'sizer' | 'models'>,
  links: boolean,
): LayoutPlan {
  if (!links) return plan
  else return {...plan, gutter: Math.max(plan.gutter, stackGutter(placedLanes(models, plan.cardWidth, sizer, plan.sharing, order)))}
}

/**
 * The plan a comparison's stages are laid out with (`layoutStates`): a view with scopes lays out each with the plan of
 * its widest (All, `scope.all`), so a card is as wide in every scope and a switch between them only moves cards.
 */
export function stagesPlan(
  source: readonly SchemaModel[],
  available: number,
  links: boolean,
  measure?: MeasureText,
  chrome?: TextChrome,
  extra?: (card: string) => CardExtra,
  namespaces?: readonly string[],
): LayoutPlan {
  return planOf(prepared(source, measure, chrome, extra, namespaces), available, links, chrome)
}

/**
 * Lays out every state with the same mode and card width, so they share a
 * frame of reference: `plan` when given (`stagesPlan` of the view's widest
 * scope), else their own. Stages are laid out from the last back to the first,
 * and each keeps the cards the next one shows in that one's order (see
 * `keepOrder`), so the same cards never swap places between Before and After.
 */
export function layoutStates(
  source: readonly SchemaModel[],
  available: number,
  links: boolean,
  measure?: MeasureText,
  chrome?: TextChrome,
  extra?: (card: string) => CardExtra,
  namespaces?: readonly string[],
  shared?: LayoutPlan,
): SchemaLayout[] {
  const prep = prepared(source, measure, chrome, extra, namespaces)
  const {order, sizer, depth, models} = prep
  // A stack given its plan still takes a gutter its own stages' lanes fit in.
  const plan = shared?.mode === 'stack' ? stackPlan(shared, prep, links) : (shared ?? planOf(prep, available, links, chrome))
  const backwards = (
    stages: readonly SchemaModel[],
    layout: (model: SchemaModel, later: ReadonlyMap<string, number> | undefined) => SchemaLayout,
  ) => {
    const result: SchemaLayout[] = []
    let later: Map<string, number> | undefined
    for (let index = stages.length - 1; index >= 0; index--) {
      const placed = layout(stages[index]!, later)
      result[index] = placed
      later = new Map([...placed.tables].map(([id, box]) => [id, box.y]))
    }
    return result
  }
  const grouped = (layouts: SchemaLayout[]) =>
    layouts.map((layout, index) => {
      const model = source[index]
      return model ? withGroups(layout, bandsOf(model, order)) : layout
    })
  if (plan.mode === 'columns') {
    const placed = backwards(models, (model, later) => columnsLayout(model, plan.cardWidth, sizer, later, 'nearest', bandsOf(model, order)))
    if (!links) return grouped(placed)
    const growth = sharedGrowth(models, placed)
    return grouped(placed.map(layout => widenGaps(layout, growth)))
  }
  if (plan.mode === 'stack') {
    const {cardWidth, gutter, sharing} = plan
    return grouped(backwards(models, (model, later) => stackLayout(model, cardWidth, gutter, sizer, later, sharing, bandsOf(model, order))))
  }
  const wrapped = fixedColumns(source, wrapRanks(models, depth, plan.cardWidth, plan.room, sizer))
  return grouped(backwards(wrapped, (model, later) => columnsLayout(model, plan.cardWidth, sizer, later, 'above', bandsOf(model, order))))
}

/**
 * How much wider each gap between ranks grows so that, in every stage, every S crossing it keeps a track of its own
 * (`gapGrowth`): the most any stage needs, so the stages still share a frame of reference and no card slides sideways
 * between them for a gap only one of them crowds.
 */
function sharedGrowth(models: readonly SchemaModel[], layouts: readonly SchemaLayout[]): Map<number, number> {
  const growth = new Map<number, number>()
  layouts.forEach((layout, index) => {
    for (const [edge, extra] of gapGrowth(models[index]?.links ?? [], layout)) growth.set(edge, Math.max(growth.get(edge) ?? 0, extra))
  })
  return growth
}

/**
 * The most lanes any stage of a stack takes as it is placed: from the last stage back, each keeping the next one's
 * order (`keepOrder`), at the card width it is placed with. The plan's lanes (`layoutPlan`) take each stage in its own
 * order at the widest stacked card, which a stage kept in the next one's order can outgrow; a gutter this wide holds
 * every stage's lanes, so no trunk runs outside the frame.
 */
function placedLanes(
  models: readonly SchemaModel[],
  cardWidth: number,
  sizer: TextSizer,
  sharing: LaneSharing,
  order?: readonly string[],
): number {
  let most = 0
  let later: Map<string, number> | undefined
  for (const model of models.toReversed()) {
    most = Math.max(
      most,
      0,
      ...[...laneAssignments(model, cardWidth, sizer, later, sharing, bandsOf(model, order)).values()].map(lane => lane + 1),
    )
    later = new Map(
      [...stackLayout(model, cardWidth, 0, sizer, later, sharing, bandsOf(model, order)).tables].map(([id, box]) => [id, box.y]),
    )
  }
  return most
}

/**
 * Sizes cards and rows from what every stage shows, so a card or row fits each version it has. In a schema grouped by
 * namespace (`order`), a card's names are sized as its box shows them, without the namespace's prefix (`nameInBox`).
 */
function stageSizer(
  models: readonly SchemaModel[],
  order: readonly string[] | undefined,
  measure?: MeasureText,
  chrome?: TextChrome,
  extra?: (card: string) => CardExtra,
): TextSizer {
  const cards = new Map<string, CardText[]>()
  const rows = new Map<string, RowText[]>()
  const add = <T>(map: Map<string, T[]>, id: string, value: T) => map.set(id, [...(map.get(id) ?? []), value])
  const shown = (model: SchemaModel, id: string, text: CardText): CardText => {
    const {before, ...more} = extra?.(id) ?? {}
    const namespace = model.namespaces.get(id) ?? ''
    const {name, was} = headerNames({label: text.label, namespace}, before, order ? namespace : undefined)
    return {...text, ...more, label: name, ...(was === undefined ? {} : {rename: was})}
  }
  for (const model of models) for (const [id, text] of model.texts.cards) add(cards, id, shown(model, id, text))
  for (const model of models) for (const [id, text] of model.texts.rows) add(rows, id, text)
  return createTextSizer(
    id => cards.get(id) ?? [],
    id => rows.get(id) ?? [],
    measure,
    chrome,
  )
}
