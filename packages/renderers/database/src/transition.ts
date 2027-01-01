import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {
  createStagedTimeline,
  scheduleSteps,
  statusParts,
  unitProgress,
  type ComparisonModel,
  type ScheduledStep,
  type StagedTimeline,
} from '@githubnext/projections-renderer-kit'
import {layoutStates, stagesPlan} from './layout.js'
import type {LayoutPlan} from './layout-plan.js'
import type {CardExtra, MeasureText, TextArea, TextChrome, TextRole} from './text.js'
import type {SchemaLayout, SchemaModel} from './schema.js'
import {fader} from './fading.js'
import type {SchemaFrame} from './frame.js'
import {stageLinkShapes} from './links.js'
import {bracketReach, isBracket, loopRoom} from './brackets.js'
import {drawnParts, fades, stagedModels, tagOrder} from './stages.js'
import {frameTables, frameTags, type Placed, type Staged} from './interpolate.js'
import {frameGroups} from './group-frames.js'
import {frameLinks} from './interpolate-links.js'

export interface DatabaseTransition {
  (progress: number): SchemaFrame
  timeline: StagedTimeline
  models: SchemaModel[]
  layouts: SchemaLayout[]
  /** Tag rows (keys, indexes, other entities) in presentation order for each stage. */
  tagStages: {id: string; label: string}[][]
  /** Every tag row any stage shows, in presentation order. */
  tags: EntityChange<Entity>[]
  /** Lines a card draws text in (see text.ts): the lines its header and row heights were counted for. */
  lines: (role: TextRole, text: string, fits: boolean, area?: TextArea) => string[]
}

export interface DatabaseTransitionOptions {
  /** Width available to the canvas, in CSS pixels. */
  available: number
  /** Draw foreign-key links (default true). When false, no gutter is reserved for them. */
  links?: boolean
  /** Measures text in the fonts it's drawn with (the view passes canvas measurements); estimated when absent. */
  measure?: MeasureText
  /** Widths that aren't text, read from the styles; the defaults match styles.css. */
  chrome?: TextChrome
  /** The namespaces' order every scope of the comparison shares (`transitionNamespaces`); this model's own when absent. */
  namespaces?: readonly string[] | undefined
  /** The layout plan every scope of the comparison shares (`transitionPlan` of `scope.all`); this model's own when absent. */
  plan?: LayoutPlan | undefined
}

/** Each card's status, from its row of the comparison: the room its header keeps for it. */
function statusExtra(rows: ReturnType<typeof stagedModels>['rows']): (card: string) => CardExtra {
  return card => ({status: rows.has(card) ? statusParts(rows.get(card)!).map(part => part.label) : []})
}

/**
 * The plan the animated view of `all` lays its stages out with (`stagesPlan`), which a narrower scope of it takes too,
 * so a card is as wide in every scope.
 */
export function transitionPlan(all: ComparisonModel, options: Omit<DatabaseTransitionOptions, 'plan'>): LayoutPlan {
  const {rows, models} = stagedModels(all, createStagedTimeline(all, scheduleSteps(all)))
  return stagesPlan(
    models,
    options.available,
    options.links ?? true,
    options.measure,
    options.chrome,
    statusExtra(rows),
    options.namespaces,
  )
}

/**
 * The database view as a pure function of progress, driven by the
 * comparison's steps. Each stage (the state before the first step and after
 * each step) is laid out with one shared card width and layout mode; a frame
 * interpolates between two adjacent stages during one step's move window, so
 * leaving tables, columns, links and tags fade before the layout closes their
 * gap, and arrivals fade in only after it has made room.
 */
export function createDatabaseTransition(
  model: ComparisonModel,
  schedule: readonly ScheduledStep[],
  options: DatabaseTransitionOptions,
): DatabaseTransition {
  const showLinks = options.links ?? true
  // Stages don't depend on the steps' windows: lay them out first, then time each step by the rows it adds and removes.
  const {rows, states, models, owner} = stagedModels(model, createStagedTimeline(model, schedule))
  const timeline = createStagedTimeline(model, schedule, {parts: drawnParts(models)})
  const layouts = layoutStates(
    models,
    options.available,
    showLinks,
    options.measure,
    options.chrome,
    statusExtra(rows),
    options.namespaces,
    options.plan,
  )
  const last = layouts.length - 1
  const windows = timeline.windows
  const mode = layouts[last]!.mode
  const faded = fades(models, layouts, windows, showLinks)
  const shapes = stageLinkShapes(models, layouts, showLinks)
  const {tagStages, tagIds} = tagOrder(states, models)
  const tagFade = new Map(
    tagIds.map(id => [
      id,
      fader(
        models.map(stage => stage.others.includes(id)),
        windows,
      ),
    ]),
  )
  const staged: Staged = {...faded, timeline, rows, states, models, layouts, owner, last, mode, shapes, morphs: new Map(), tagIds, tagFade}

  const selfLinks = faded.linkKeys.some(key => {
    const link = models.map(stage => stage.links.find(item => item.key === key)).find(Boolean)!
    return link.dependent === link.principal
  })
  // Every bracket's upright, in each stage, on its track (`bracketReach`).
  const brackets = [...shapes].flatMap(([key, stages]) => {
    const link = models.map(stage => stage.links.find(item => item.key === key)).find(Boolean)
    return link ? stages.flatMap(shape => (shape && isBracket(link, shape.sides, shape.mode) ? [shape] : [])) : []
  })
  const width = Math.max(
    Math.max(...layouts.map(layout => layout.width)) + (mode === 'columns' ? loopRoom(selfLinks) : 0),
    bracketReach(brackets),
  )
  const height = Math.max(...layouts.map(layout => layout.height))

  const transition = ((progress: number): SchemaFrame => {
    const t = unitProgress(progress)
    const stage = timeline.at(t)
    const placed: Placed = {boxes: new Map(), tops: new Map(), headers: new Map(), columnOpacity: new Map()}
    const tables = frameTables(staged, t, stage, placed)
    const links = frameLinks(staged, t, stage, tables, placed)
    const tags = frameTags(staged, t, stage)
    return {mode, width, height, tables, links, tags, stage, groups: frameGroups(layouts, models, stage, tables)}
  }) as DatabaseTransition
  transition.timeline = timeline
  transition.models = models
  transition.layouts = layouts
  transition.tagStages = tagStages
  transition.tags = tagIds.map(id => rows.get(id)!)
  const cardWidth = layouts[last]!.cardWidth
  transition.lines = (role, text, fits, area) => layouts[last]!.sizer.lines(role, text, cardWidth, fits, area)
  return transition
}
