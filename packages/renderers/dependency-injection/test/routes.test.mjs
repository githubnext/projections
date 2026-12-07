import {test} from 'node:test'
import assert from 'node:assert/strict'
import {corridorWidth, portInset, portSpacing, routeRadius, routesCross, trackSpacing} from '@githubnext/projections-renderer-kit'
import {createDiDiff} from '../node_modules/.cache/test/diff-model.js'
import {diMetrics} from '../node_modules/.cache/test/geometry.js'
import {routeLinks} from '../node_modules/.cache/test/card.js'
import {crowdedRuns, draftingIssues, portIssues} from '../../kit/test/quality.mjs'
import {compared} from './engine.mjs'
import {loadPair, scenarios} from './fixtures.mjs'

/** An arrow's SVG path (`M`, `L` and `C` commands) as a chain of cubics. */
function pathSpline(d) {
  const tokens = d.match(/[MLC]|-?[\d.]+(?:e-?\d+)?/gu)
  const chain = []
  let command,
    numbers = []
  const flush = () => {
    const points = []
    for (let index = 0; index + 1 < numbers.length; index += 2) points.push({x: Number(numbers[index]), y: Number(numbers[index + 1])})
    if (command === 'M') chain.push(points[0])
    else if (command === 'L') {
      for (const point of points) {
        const last = chain.at(-1)
        chain.push(
          {x: last.x + (point.x - last.x) / 3, y: last.y + (point.y - last.y) / 3},
          {x: last.x + (2 * (point.x - last.x)) / 3, y: last.y + (2 * (point.y - last.y)) / 3},
          point,
        )
      }
    } else if (command === 'C') chain.push(...points)
    numbers = []
  }
  for (const token of tokens) {
    if (/[MLC]/u.test(token)) {
      flush()
      command = token
    } else numbers.push(token)
  }
  flush()
  return chain
}

test("diff mode, as drafted: every arrow is axis-aligned lines and quarter circles at the standard radius, runs a track apart, no crossings among a card's own arrows drawn alike", async () => {
  for (const name of scenarios) {
    const {before, after} = loadPair(name)
    const {model} = await compared(before, after)
    const diff = createDiDiff(model)
    const half = diMetrics.width / 2
    const boxes = new Map(
      diff.units.map(unit => [unit.id, {x: unit.x - half, y: unit.y - diMetrics.height / 2, width: diMetrics.width, height: unit.height}]),
    )
    const routes = routeLinks(boxes, diff.links, 0.5)
    const arrows = diff.links.map(link => ({
      key: link.key,
      fromId: link.fromId,
      toId: link.toId,
      status: link.status,
      points: pathSpline(routes.get(link.key).d),
    }))
    const issues = []
    for (const arrow of arrows) for (const issue of draftingIssues(arrow.points, routeRadius)) issues.push(`${arrow.key}: ${issue}`)
    issues.push(...crowdedRuns(arrows, trackSpacing))
    for (let i = 0; i < arrows.length; i++) {
      for (let j = i + 1; j < arrows.length; j++) {
        const [a, b] = [arrows[i], arrows[j]]
        // Arrows drawn differently (a removed one and a plain one) leave from ports of their own rather than hide one
        // under the other, and may cross; arrows drawn alike never do.
        if (a.fromId !== b.fromId || a.status !== b.status) continue
        const shared = [a.points[0], b.points[0], ...(a.toId === b.toId ? [a.points.at(-1), b.points.at(-1)] : [])]
        if (routesCross(a.points, b.points, shared, 6)) issues.push(`${a.key} crosses ${b.key}, which leaves the same card`)
      }
    }
    // Arrows into a card from above meet its top spread evenly over a centred band, in the order they come from.
    const into = new Map()
    for (const link of diff.links) {
      const route = routes.get(link.key)
      if (route.end.y <= route.start.y) continue
      into.set(link.toId, [...(into.get(link.toId) ?? []), {link, route}])
    }
    for (const [id, list] of into) {
      const box = boxes.get(id)
      const ordered = [...list].toSorted((a, b) => a.link.from.x - b.link.from.x || (a.link.key < b.link.key ? -1 : 1))
      for (const issue of portIssues(
        ordered.map(({route}) => route.end.x),
        box.x + box.width / 2,
        box.width,
        portSpacing,
        portInset,
      )) {
        issues.push(`into ${id}: ${issue}`)
      }
    }
    assert.deepEqual(issues.slice(0, 8), [], name)
  }
})

/** A drafted route's run down a corridor: its longest straight vertical stretch. */
function corridorRun(points) {
  let best
  for (let index = 3; index < points.length; index += 3) {
    const [a, b] = [points[index - 3], points[index]]
    const straight = [points[index - 2], points[index - 1], b].every(point => Math.abs(point.x - a.x) < 0.01)
    if (straight && (!best || Math.abs(b.y - a.y) > best.bottom - best.top)) {
      best = {x: a.x, top: Math.min(a.y, b.y), bottom: Math.max(a.y, b.y)}
    }
  }
  return best
}

/**
 * How diff mode's arrows from `before` to `after` crowd the corridors between cards: runs down one from different ports
 * less than a track apart, or within the corridor's clearance of a card, and a card's arrows drawn differently leaving
 * from one port.
 */
async function corridorIssues(before, after) {
  const {model} = await compared(before, after)
  const diff = createDiDiff(model)
  const half = diMetrics.width / 2
  const boxes = new Map(
    diff.units.map(unit => [unit.id, {x: unit.x - half, y: unit.y - diMetrics.height / 2, width: diMetrics.width, height: unit.height}]),
  )
  const routes = routeLinks(boxes, diff.links, 0.5)
  const issues = []
  const runs = diff.links.flatMap(link => {
    const route = routes.get(link.key)
    return route.corridor ? [{key: link.key, start: route.start, ...corridorRun(pathSpline(route.d))}] : []
  })
  const clearance = corridorWidth(1) / 2
  for (const run of runs) {
    for (const box of boxes.values()) {
      const beside = box.y < run.bottom && box.y + box.height > run.top
      if (beside && run.x > box.x - clearance + 0.01 && run.x < box.x + box.width + clearance - 0.01) {
        issues.push(`${run.key}: runs by a card`)
      }
    }
  }
  for (const [index, a] of runs.entries()) {
    for (const b of runs.slice(index + 1)) {
      if (Math.hypot(a.start.x - b.start.x, a.start.y - b.start.y) < 0.5) continue
      const distance = Math.abs(a.x - b.x)
      if (Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 2 && distance < trackSpacing - 0.01) {
        issues.push(`${a.key} and ${b.key}: runs ${distance.toFixed(1)} apart down a corridor`)
      }
    }
  }
  const leaving = new Map()
  for (const link of diff.links) leaving.set(link.fromId, [...(leaving.get(link.fromId) ?? []), link])
  for (const [id, list] of leaving) {
    for (const [index, a] of list.entries()) {
      for (const b of list.slice(index + 1)) {
        const [p, q] = [routes.get(a.key).start, routes.get(b.key).start]
        if (a.status !== b.status && Math.hypot(p.x - q.x, p.y - q.y) < 0.5) {
          issues.push(`${id}: ${a.status} and ${b.status} arrows leave from one port`)
        }
      }
    }
  }
  return issues
}

/**
 * A container of `count` roots, `Root00` on, each injecting the services `inject(index)` names, which inject nothing.
 * More than twelve roots are one layer that wraps into rows of six.
 */
function container(count, inject) {
  const entities = [],
    relationships = []
  const register = name => {
    const service = `service:App:${name}:unkeyed`
    entities.push(
      {id: service, kind: 'service', label: name, data: {key: 'unkeyed'}},
      {
        id: `${service}:registration:0`,
        kind: 'registration',
        label: `${name} [0]`,
        data: {lifetime: 'Scoped', ordinal: 0, registrationKind: 'type'},
      },
      {id: `implementation:App:${name}`, kind: 'implementation', label: name},
    )
    relationships.push(
      {id: `registration:${name}`, kind: 'registration', from: service, to: `${service}:registration:0`},
      {id: `implements:${name}`, kind: 'implements', from: `${service}:registration:0`, to: `implementation:App:${name}`},
    )
  }
  const services = new Set()
  for (let index = 0; index < count; index++) {
    const name = `Root${String(index).padStart(2, '0')}`
    register(name)
    for (const [position, service] of inject(index).entries()) {
      services.add(service)
      relationships.push({
        id: `dependsOn:${name}:${service}`,
        kind: 'dependsOn',
        from: `implementation:App:${name}`,
        to: `service:App:${service}:unkeyed`,
        data: {parameter: service.toLowerCase(), position, collection: false, optional: false},
      })
    }
  }
  for (const service of services) register(service)
  return {protocolVersion: 0, schema: 'architecture/v0', entities, relationships}
}

test('arrows from a wrapped layer into one service, arriving spread over its top, run down the gaps between its columns a track apart, clear of the cards', async () => {
  // Thirty-six roots in six rows over the service they all inject, centred under the gap between the middle columns:
  // the arrows into its outer ports pass the cards of the rows below theirs.
  const pair = container(36, () => ['Shared'])
  assert.deepEqual(await corridorIssues(pair, pair), [])
})

test("a wrapped layer's unchanged and added arrows leave from ports of their own and run down the gaps between its columns a track apart", async () => {
  // Every root injects one service; in the after revision, the roots of the upper rows, or of their first two columns,
  // also inject another, so each such card sends an unchanged and an added arrow down.
  for (const gains of [index => index < 18, index => index < 18 && index % 6 < 2]) {
    const inject = gained => index => ['Shared', ...(gained(index) ? ['Other'] : []), ...(index === 23 ? ['Third'] : [])]
    assert.deepEqual(
      await corridorIssues(
        container(
          24,
          inject(() => false),
        ),
        container(24, inject(gains)),
      ),
      [],
    )
  }
})
