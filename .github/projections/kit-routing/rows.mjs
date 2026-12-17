// The kit-routing extraction (api/v0) from what each scenario draws (drawings.mjs). Rows, in ID order:
//
//   <renderer dir>/<scenario>          one per scenario: its renderer, and how many labels each view leaves out
//   <renderer dir>/<scenario>/<key>    one per routed relationship, by its drawn key: in each view that draws it
//                                      (`drawn` for one extraction; `before`, `after` and `diff` for a comparison),
//                                      its turns, course length, crossings and the arrows its two cards are joined by;
//                                      its edge label, if it carries one, and the views that place it or leave it out;
//                                      and, drawn at both ends of an animated comparison, its least opacity in between,
//                                      with the reason the known fades list it (`knownFade`), when they do.
//
// A scenario lists the known fades that name no relationship it draws (`unknownFades`): a stale or renamed key.
//
// Each scenario `contains` its relationships, so the api renderer lists them under it.
import {crossings, courseLength, turns} from './geometry.mjs'
import {animationSteps, opacityDecimals} from './constants.mjs'

const round = (value, decimals) => Math.round(value * 10 ** decimals) / 10 ** decimals

/** A relationship's row while its views are read, made the first time any view draws or labels it. */
function rowOf(rows, key) {
  let row = rows.get(key)
  if (!row) {
    row = {key, views: {}, label: undefined}
    rows.set(key, row)
  }
  return row
}

/** The arrows drawn between each pair of cards, by `from` and `to`: one for each route not drawn on another's arrow. */
function arrowsBetween(routes) {
  const arrows = new Map()
  for (const route of routes) {
    if (route.from === undefined || route.to === undefined || route.mergedInto !== undefined) continue
    const pair = JSON.stringify([route.from, route.to])
    arrows.set(pair, (arrows.get(pair) ?? 0) + 1)
  }
  return arrows
}

/**
 * A route with its cards: as its element names them, else (a renderer whose routes don't name their ends) its
 * relationship's in the scenario's fixtures.
 */
function withEnds(route, relationships) {
  if (route.from !== undefined && route.to !== undefined) return route
  const relationship = relationships.get(route.relationship ?? route.key)
  return relationship ? {...route, from: route.from ?? relationship.from, to: route.to ?? relationship.to} : route
}

/** Records one view's drawing: each shown route's facts, and the labels it places and leaves out. */
function readView(rows, view, drawing, relationships, {geometry = true} = {}) {
  const shown = drawing.routes.filter(route => route.opacity > 0).map(route => withEnds(route, relationships))
  if (geometry) {
    const crossed = crossings(shown)
    const arrows = arrowsBetween(shown)
    const byKey = new Map(shown.map(route => [route.key, route]))
    for (const route of shown) {
      // A relationship drawn on another's arrow takes that arrow's course.
      const arrow = (route.mergedInto !== undefined && byKey.get(route.mergedInto)) || route
      const row = rowOf(rows, route.key)
      row.from ??= route.from
      row.to ??= route.to
      row.relationship ??= route.relationship
      row.views[view] = {
        turns: turns(arrow.points),
        length: courseLength(arrow.points),
        crossings: crossed.get(arrow.key) ?? 0,
        ...(route.from !== undefined && route.to !== undefined ? {arrows: arrows.get(JSON.stringify([route.from, route.to])) ?? 0} : {}),
      }
    }
  }
  for (const {key, text} of drawing.placed) {
    const row = rowOf(rows, key)
    row.label ??= {placed: [], hidden: []}
    row.label.text ??= text
    row.label.placed.push(view)
  }
  for (const key of drawing.hidden) {
    const row = rowOf(rows, key)
    row.label ??= {placed: [], hidden: []}
    row.label.hidden.push(view)
  }
}

/**
 * Each relationship drawn at both ends of the animation (progress 0 and 1), by key: the least opacity it is drawn with
 * at any step between.
 */
function leastOpacities(steps) {
  const least = new Map()
  const [first, last] = [steps[0] ?? {}, steps[animationSteps] ?? {}]
  for (const key of Object.keys(first)) {
    if (!(first[key] > 0 && last[key] > 0)) continue
    least.set(key, Math.min(...steps.map(step => step[key] ?? 0)))
  }
  return least
}

/** The text of a label no view placed: the kinds of the relationships between its two cards, as the label names them. */
function hiddenText(row, rows, relationships) {
  const between = [...rows.values()].filter(other => other.from === row.from && other.to === row.to)
  const names = between.flatMap(other => relationships.get(other.relationship ?? other.key)?.kind ?? [])
  return [...new Set(names)].toSorted().join(' · ')
}

/** One scenario's rows: the scenario's, then each relationship's. `fades` are its known fades' reasons, by edge key. */
function scenarioRows(scenario, source, fades) {
  const rows = new Map()
  for (const [view, drawing] of Object.entries(scenario.views)) readView(rows, view, drawing, source.relationships)
  if (scenario.midway) readView(rows, 'animated', scenario.midway, source.relationships, {geometry: false})
  const least = scenario.steps ? leastOpacities(scenario.steps) : new Map()
  const hiddenLabels = Object.fromEntries(
    [...Object.entries(scenario.views), ...(scenario.midway ? [['animated', scenario.midway]] : [])].map(([view, drawing]) => [
      view,
      drawing.hidden.length,
    ]),
  )
  const drawnKeys = new Set([...rows.keys(), ...(scenario.steps ?? []).flatMap(step => Object.keys(step))])
  const unknown = [...fades.keys()].filter(key => !drawnKeys.has(key)).toSorted()
  const entities = [
    {
      id: scenario.key,
      kind: 'class',
      label: scenario.key,
      data: {
        signature: `${source.renderer} · ${scenario.subject}`,
        renderer: source.renderer,
        hiddenLabels,
        ...(unknown.length ? {unknownFades: unknown} : {}),
      },
    },
  ]
  const relationships = []
  for (const row of [...rows.values()].toSorted((a, b) => (a.key < b.key ? -1 : 1))) {
    const id = `${scenario.key}/${row.key}`
    const kind = source.relationships.get(row.relationship ?? row.key)?.kind
    const label = row.label && {
      text: row.label.text ?? hiddenText(row, rows, source.relationships),
      placed: row.label.placed,
      hidden: row.label.hidden,
    }
    entities.push({
      id,
      kind: 'property',
      label: row.key,
      data: {
        signature: `${row.from ?? '?'} → ${row.to ?? '?'}${kind ? ` (${kind})` : ''}`,
        scenario: scenario.key,
        ...row.views,
        ...(label ? {label} : {}),
        ...(least.has(row.key) ? {leastOpacity: round(least.get(row.key), opacityDecimals)} : {}),
        ...(fades.has(row.key) ? {knownFade: fades.get(row.key)} : {}),
      },
    })
    relationships.push({id: `${id}:contains`, kind: 'contains', from: scenario.key, to: id})
  }
  return {entities, relationships}
}

/**
 * The extraction of every scenario's drawing, with each scenario's renderer and relationships (`sources`) and its
 * known fades (`fades`, `knownFades`).
 */
export function extraction(scenarios, sources, fades = new Map()) {
  const entities = [],
    relationships = []
  for (const scenario of scenarios) {
    const source = sources.get(scenario.key) ?? {renderer: scenario.key.split('/')[0], relationships: new Map()}
    const rows = scenarioRows(scenario, source, fades.get(scenario.key) ?? new Map())
    entities.push(...rows.entities)
    relationships.push(...rows.relationships)
  }
  return {entities, relationships}
}
