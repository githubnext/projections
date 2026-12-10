import {test} from 'node:test'
import assert from 'node:assert/strict'
import {
  arrowHeadLeadIn,
  arrowHeadLength,
  arrowHeadReach,
  boundaryAround,
  boundaryGaps,
  gapAlignedPort,
  boundaryGutter,
  boundaryPadding,
  gapLanes,
  routeBoxEdge,
} from '../dist/index.js'
import {respectsBoundaries} from '../dist/edge-arrows/boundaries.js'

/** Points along an SVG path of M, L and C commands, about every `spacing` units. */
function samplePath(d, spacing = 1) {
  const tokens = d.match(/[MLC]|-?[\d.]+(?:e-?\d+)?/gu)
  const points = []
  let command,
    at = {x: 0, y: 0}
  const number = () => Number(tokens.shift())
  const point = () => ({x: number(), y: number()})
  while (tokens.length) {
    if (/[MLC]/u.test(tokens[0])) command = tokens.shift()
    if (command === 'M') {
      at = point()
      points.push(at)
    } else if (command === 'L') {
      const to = point()
      const steps = Math.max(1, Math.ceil(Math.hypot(to.x - at.x, to.y - at.y) / spacing))
      for (let step = 1; step <= steps; step++) {
        points.push({x: at.x + ((to.x - at.x) * step) / steps, y: at.y + ((to.y - at.y) * step) / steps})
      }
      at = to
    } else {
      const [c1, c2, to] = [point(), point(), point()]
      for (let step = 1; step <= 32; step++) {
        const t = step / 32,
          s = 1 - t
        points.push({
          x: s ** 3 * at.x + 3 * s ** 2 * t * c1.x + 3 * s * t ** 2 * c2.x + t ** 3 * to.x,
          y: s ** 3 * at.y + 3 * s ** 2 * t * c1.y + 3 * s * t ** 2 * c2.y + t ** 3 * to.y,
        })
      }
      at = to
    }
  }
  return points
}

/** How far back from its end a path runs straight, along the line it ends on. */
function straightEnd(points) {
  const end = points.at(-1),
    before = points.at(-2)
  const length = Math.hypot(end.x - before.x, end.y - before.y)
  const direction = {x: (end.x - before.x) / length, y: (end.y - before.y) / length}
  let run = 0
  for (let index = points.length - 1; index > 0; index--) {
    const point = points[index - 1]
    if (Math.abs((point.x - end.x) * direction.y - (point.y - end.y) * direction.x) > 0.05) break
    run = Math.hypot(point.x - end.x, point.y - end.y)
  }
  return run
}

// A board like a composed renderer's: an app on the left, its contracts in a column in the middle, each column in a
// dotted boundary with a heading, and a card under the contracts' heading that a route into the lower contract passes.
const app = {x: 0, y: 140, width: 200, height: 120}
const contracts = [
  {x: 320, y: 60, width: 240, height: 120},
  {x: 320, y: 240, width: 240, height: 120},
]
const heading = {width: 140, height: 16}
const boundaries = [boundaryAround([app], {heading}), boundaryAround(contracts, {heading})]

test('a boundary holds its members with room for a route and its arrowhead inside, and its heading above them', () => {
  const [around] = boundaries
  assert.equal(boundaryPadding, Math.ceil(arrowHeadReach + boundaryGutter))
  assert.equal(around.x, app.x - boundaryPadding)
  assert.equal(around.x + around.width, app.x + app.width + boundaryPadding)
  assert.ok(around.heading.y >= around.y && around.heading.y + around.heading.height + boundaryGutter <= app.y)
  assert.equal(boundaryAround([]), undefined)
})

test('the shaft runs straight into its arrowhead for at least the head’s length: no bend right behind the head', () => {
  assert.equal(arrowHeadLeadIn, arrowHeadLength)
  for (const style of ['curved', 'orthogonal']) {
    for (const target of contracts) {
      const routed = routeBoxEdge(app, target, [contracts.find(other => other !== target)], {style, boundaries})
      assert.ok(!('blocked' in routed))
      const straight = straightEnd(samplePath(routed.d))
      assert.ok(straight >= arrowHeadLeadIn - 0.01, `${style}: straight for ${straight.toFixed(1)}`)
    }
  }
})

test('with boundaries, a route crosses outlines only to leave and enter, off their corners, never along one or over a heading', () => {
  const own = new Set(boundaries)
  for (const style of ['curved', 'orthogonal']) {
    for (const [index, target] of contracts.entries()) {
      const others = [contracts[1 - index]]
      const kept = routeBoxEdge(app, target, others, {style, boundaries})
      assert.ok(respectsBoundaries(samplePath(kept.d, 2), boundaries, own), `${style} into contract ${index}`)
    }
  }
  // Round a boundary that holds neither end rather than through it.
  const below = {x: 0, y: 520, width: 200, height: 80}
  const kept = routeBoxEdge(contracts[1], below, [app], {style: 'orthogonal', boundaries})
  assert.ok(respectsBoundaries(samplePath(kept.d, 2), boundaries, new Set([boundaries[1]])))
})

test('without boundaries, a route round a card runs along a tight outline drawn round it; with them, a gutter off it', () => {
  // A source and target either side of a card whose boundary is drawn as tightly as the router's clearance.
  const from = {x: 0, y: 0, width: 120, height: 60}
  const to = {x: 0, y: 260, width: 120, height: 60}
  const middle = {x: -40, y: 120, width: 200, height: 60}
  const tight = [boundaryAround([middle], {padding: 12})]
  const plain = routeBoxEdge(from, to, [middle], {style: 'orthogonal'})
  assert.ok(!respectsBoundaries(samplePath(plain.d, 2), tight, new Set()))
  const kept = routeBoxEdge(from, to, [middle], {style: 'orthogonal', boundaries: tight})
  assert.ok(respectsBoundaries(samplePath(kept.d, 2), tight, new Set()))
})

test('the positional arguments still route as before, and an options object takes them all', () => {
  const positional = routeBoxEdge(app, contracts[0], [contracts[1]], 'orthogonal', {}, 1)
  const options = routeBoxEdge(app, contracts[0], [contracts[1]], {style: 'orthogonal', outset: 1})
  assert.deepEqual(options, positional)
})

test('a heading wider than its members widens the outline, and one outside its outline is still kept to', () => {
  const narrow = boundaryAround([{x: 0, y: 0, width: 20, height: 40}], {heading: {width: 140, height: 16}})
  assert.ok(narrow.heading.x + narrow.heading.width < narrow.x + narrow.width, 'the heading inside its outline')
  // A heading drawn outside its outline (not by boundaryAround): a route crossing only the heading is refused.
  const outside = {x: 0, y: 0, width: 50, height: 50, heading: {x: 80, y: 10, width: 60, height: 16}}
  const down = Array.from({length: 40}, (_, index) => ({x: 100, y: -20 + index * 4}))
  assert.equal(respectsBoundaries(down, [outside], new Set()), false)
})

test('a route clears a card its straight lead-in into the head would cross, not only its curve', () => {
  const source = {x: -40, y: -20, width: 40, height: 40}
  const target = {x: 50, y: -100, width: 100, height: 40}
  const card = {x: 90, y: -145, width: 20, height: 24}
  const routed = routeBoxEdge(source, target, [card], {ports: {start: {x: 0, y: 0}, end: {x: 100, y: -100}}, outset: 0})
  const arrow = 'blocked' in routed ? routed.least : routed
  const inside = samplePath(arrow.d, 0.25).filter(
    point => point.x > card.x && point.x < card.x + card.width && point.y > card.y && point.y < card.y + card.height,
  )
  assert.deepEqual(inside, [])
})

test('facing ports on one line closer than a lead-in and head join with a straight shaft', () => {
  const source = {x: 60, y: 10, width: 40, height: 40}
  const target = {x: 118, y: 10, width: 40, height: 40}
  const routed = routeBoxEdge(source, target, [], {ports: {start: {x: 100, y: 30}, end: {x: 118, y: 30}}, outset: 0})
  const points = samplePath(routed.d, 0.25)
  assert.ok(
    points.every(point => Math.abs(point.y - 30) < 1e-9 && point.x >= 100 && point.x <= 118),
    routed.d,
  )
  assert.deepEqual(routed.base, {x: 118 - arrowHeadLength, y: 30})
})

/** The straight runs of a sampled path parallel to `axis` (`x` for vertical runs) at least `shortest` long, as boxes. */
function straightRuns(points, axis, shortest = 8) {
  const along = axis === 'x' ? 'y' : 'x'
  const runs = []
  let run = [points[0]]
  for (const point of points.slice(1)) {
    if (Math.abs(point[axis] - run[0][axis]) < 1e-6) run.push(point)
    else {
      runs.push(run)
      run = [point]
    }
  }
  runs.push(run)
  return runs.flatMap(stretch => {
    const values = stretch.map(point => point[along])
    const [low, high] = [Math.min(...values), Math.max(...values)]
    if (high - low < shortest) return []
    const across = stretch.map(point => point[axis])
    return [{low: Math.min(...across), high: Math.max(...across), from: low, to: high}]
  })
}

// Two columns side by side, each in its own boundary, and a card below both: the owner's board, where a route leaves
// one column's card for the card below, and another leaves the left column for the right one.
const left = {x: 0, y: 60, width: 200, height: 120}
const right = [
  {x: 320, y: 0, width: 200, height: 100},
  {x: 320, y: 160, width: 200, height: 100},
]
const below = {x: 0, y: 420, width: 520, height: 80}
const columns = [boundaryAround([left]), boundaryAround(right)]

test('boundaryGaps finds the gap between facing outlines, and none through a third, too narrow or nested', () => {
  const [gap] = boundaryGaps(columns)
  assert.deepEqual(gap, {
    id: 'x:0:1',
    across: 'x',
    low: columns[0].x + columns[0].width,
    high: columns[1].x,
    from: columns[0].y,
    to: columns[0].y + columns[0].height,
  })
  assert.equal(boundaryGaps(columns).length, 1)
  const middle = {x: columns[0].x + columns[0].width + 20, y: -100, width: 10, height: 500}
  assert.deepEqual(
    boundaryGaps([...columns, middle]).filter(found => found.id === 'x:0:1'),
    [],
  )
  const narrow = [columns[0], {...columns[1], x: columns[0].x + columns[0].width + 2 * boundaryGutter}]
  assert.deepEqual(boundaryGaps(narrow), [])
  const inside = {x: columns[1].x + 40, y: columns[1].y + 40, width: 40, height: 40}
  assert.deepEqual(boundaryGaps([columns[1], inside]), [])
})

test('a run through the gap between two boundaries lies on its centre line, as far from one outline as the other', () => {
  const [low, high] = [columns[0].x + columns[0].width, columns[1].x]
  const wires = [
    // Across from the left column to the top card on the right: its turn down the gap.
    {from: left, to: right[0], ports: {start: {x: 200, y: 150}, end: {x: 320, y: 50}}},
    // Down from the left column's card to the card below both: its drop down the gap.
    {from: left, to: below, ports: {start: {x: 200, y: 160}, end: {x: 250, y: 420}}},
  ]
  for (const style of ['orthogonal', 'curved']) {
    for (const [index, {from, to, ports}] of wires.entries()) {
      if (style === 'curved' && index === 1) continue
      const others = [left, ...right, below].filter(card => card !== from && card !== to)
      const routed = routeBoxEdge(from, to, others, {style, ports, outset: 0, boundaries: columns})
      const [gap] = boundaryGaps(columns)
      const inGap = straightRuns(samplePath(routed.d, 0.5), 'x').filter(
        run => run.low > low && run.high < high && run.to > gap.from && run.from < gap.to,
      )
      assert.equal(inGap.length, 1, `${style} ${index}: one run down the gap, in ${routed.d}`)
      const [run] = inGap
      assert.ok(Math.abs(run.high - run.low) < 1e-6, `${style} ${index}: the run is straight`)
      assert.ok(Math.abs(run.low - low - (high - run.high)) < 0.01, `${style} ${index}: ${run.low} is centred between ${low} and ${high}`)
      assert.deepEqual(
        routed.gaps?.map(found => found.at),
        [(low + high) / 2],
      )
    }
  }
})

test('routes sharing a gap are spread evenly about its centre line, in lanes whose legs cross least', () => {
  const [gap] = boundaryGaps(columns)
  const centre = (gap.low + gap.high) / 2
  // Three routes up the gap, each entering lower and leaving lower than the last.
  const wires = [
    {start: {x: 200, y: 100}, end: {x: 320, y: 30}},
    {start: {x: 200, y: 140}, end: {x: 320, y: 50}},
    {start: {x: 200, y: 170}, end: {x: 320, y: 70}},
  ]
  const route = lanes =>
    wires.map((ports, index) =>
      routeBoxEdge(left, right[0], [right[1]], {
        style: 'orthogonal',
        ports,
        outset: 0,
        boundaries: columns,
        ...(lanes ? {gapLanes: lanes[index]} : {}),
      }),
    )
  const first = route()
  assert.deepEqual(
    first.map(routed => routed.gaps?.map(run => run.at)),
    [[centre], [centre], [centre]],
  )
  const lanes = gapLanes(
    first.map(routed => routed.gaps),
    [gap],
  )
  const xs = route(lanes).map(routed => {
    const run = straightRuns(samplePath(routed.d, 0.5), 'x').find(found => found.low > gap.low && found.high < gap.high)
    return run.low
  })
  // Evenly about the centre: the outermost as far either side, and the middle one on it.
  assert.deepEqual(
    xs.toSorted((a, b) => a - b),
    [centre - 10, centre, centre + 10],
  )
  // Nested so none crosses another: the one entering and leaving highest nearest the side they enter from.
  assert.deepEqual(xs, [centre - 10, centre, centre + 10])
})

test('an end port aligned with the gap the arrow drops down takes it straight in, with no jog after the gap', () => {
  const [gap] = boundaryGaps(columns)
  const centre = (gap.low + gap.high) / 2
  const others = [...right]
  const options = {style: 'orthogonal', outset: 0, boundaries: columns}
  const first = routeBoxEdge(left, below, others, {...options, ports: {start: {x: 200, y: 160}, end: {x: 250, y: 420}}})
  // Off the gap's line, the drop jogs once it leaves the gap.
  assert.equal(straightRuns(samplePath(first.d, 0.5), 'x').length, 2)
  const end = gapAlignedPort(first.gaps, below)
  assert.deepEqual(end, {x: centre, y: below.y})
  const aligned = routeBoxEdge(left, below, others, {...options, ports: {start: {x: 200, y: 160}, end}})
  const drops = straightRuns(samplePath(aligned.d, 0.5), 'x')
  assert.equal(drops.length, 1, aligned.d)
  assert.deepEqual([drops[0].low, drops[0].high, drops[0].to], [centre, centre, below.y - arrowHeadLength])
  // Not for a target beside the run rather than ahead of it, nor one whose side the line meets by its corner.
  const across = routeBoxEdge(left, right[0], [right[1]], {...options, ports: {start: {x: 200, y: 150}, end: {x: 320, y: 50}}})
  assert.equal(gapAlignedPort(across.gaps, right[0]), undefined)
  assert.equal(gapAlignedPort(first.gaps, {x: centre - 8, y: below.y, width: 200, height: 80}), undefined)
})

test('a curved route through a gap is drawn on its line, as the gaps it reports say', () => {
  const [gap] = boundaryGaps(columns)
  const centre = (gap.low + gap.high) / 2
  const routed = routeBoxEdge(left, below, [...right], {
    style: 'curved',
    ports: {start: {x: 200, y: 160}, end: {x: 250, y: 420}},
    outset: 0,
    boundaries: columns,
  })
  assert.deepEqual(
    routed.gaps?.map(run => run.at),
    [centre],
  )
  const runs = straightRuns(samplePath(routed.d, 0.5), 'x').filter(run => run.low > gap.low && run.high < gap.high && run.to > gap.from)
  assert.ok(
    runs.some(run => run.low === centre && run.high === centre),
    routed.d,
  )
})

test('an arrow between ports in line keeps its straight shaft through a gap, for the renderer to align its ports', () => {
  const top = {x: 0, y: 0, width: 100, height: 60}
  const bottom = {x: 0, y: 300, width: 100, height: 60}
  const sides = [boundaryAround([{x: -200, y: 0, width: 100, height: 360}]), boundaryAround([{x: 260, y: 0, width: 100, height: 360}])]
  const [gap] = boundaryGaps(sides)
  const x = 60
  assert.ok(x > gap.low + boundaryGutter && x < gap.high - boundaryGutter && x !== (gap.low + gap.high) / 2)
  for (const style of ['orthogonal', 'curved']) {
    const routed = routeBoxEdge(top, bottom, [], {style, ports: {start: {x, y: 60}, end: {x, y: 300}}, outset: 0, boundaries: sides})
    const points = samplePath(routed.d, 0.5)
    assert.ok(
      points.every(point => Math.abs(point.x - x) < 1e-6),
      `${style}: ${routed.d}`,
    )
  }
})

test('gapAlignedPort aligns only a target ahead of the run in the direction it travels', () => {
  const run = {
    gap: 'x:0:1',
    across: 'x',
    at: 50,
    from: 0,
    to: 100,
    ends: [
      {along: 0, side: -1},
      {along: 100, side: 0},
    ],
  }
  assert.deepEqual(gapAlignedPort([run], {x: 0, y: 140, width: 100, height: 40}), {x: 50, y: 140})
  assert.equal(gapAlignedPort([run], {x: 0, y: -60, width: 100, height: 40}), undefined)
  const up = {...run, ends: [run.ends[1], run.ends[0]]}
  assert.deepEqual(gapAlignedPort([up], {x: 0, y: -60, width: 100, height: 40}), {x: 50, y: -20})
  assert.equal(gapAlignedPort([up], {x: 0, y: 140, width: 100, height: 40}), undefined)
})

test('gapLanes gives a route one lane in a gap however many of its runs share it with others', () => {
  const gap = {id: 'x:0:1', across: 'x', low: 0, high: 100, from: 0, to: 1000}
  const run = (from, to) => ({
    gap: gap.id,
    across: 'x',
    at: 50,
    from,
    to,
    ends: [
      {along: from, side: 0},
      {along: to, side: 0},
    ],
  })
  const lanes = gapLanes([[run(100, 300)], [run(100, 300), run(600, 800)], [run(600, 800)]], [gap]).map(lane => lane.get(gap.id))
  assert.equal(new Set(lanes).size, 3, `lanes ${lanes}`)
  assert.deepEqual(
    lanes.toSorted((a, b) => a - b),
    [-10, 0, 10],
  )
})

test("gap centring keeps the renderer's ports, routing from them uncentred before trying another side", () => {
  const walls = [
    {x: -100, y: -100, width: 100, height: 600},
    {x: 400, y: -100, width: 100, height: 600},
  ]
  const ports = {start: {x: 300, y: 60}, end: {x: 300, y: 300}}
  const routed = routeBoxEdge({x: 260, y: 0, width: 100, height: 60}, {x: 260, y: 300, width: 100, height: 60}, [], {
    style: 'orthogonal',
    ports,
    outset: 0,
    boundaries: walls,
  })
  assert.deepEqual([routed.start, routed.end], [ports.start, ports.end])
})

test('a corridor run through a gap is left to the centred search, which reports its runs', () => {
  const from = {x: 0, y: 0, width: 120, height: 60}
  const to = {x: 0, y: 400, width: 120, height: 60}
  const block = {x: -20, y: 180, width: 160, height: 80}
  assert.ok(routeBoxEdge(from, to, [block], {style: 'curved'}).corridor, 'a corridor without boundaries')
  const walls = [
    {x: -400, y: -100, width: 300, height: 700},
    {x: 260, y: -100, width: 200, height: 700},
  ]
  const routed = routeBoxEdge(from, to, [block], {style: 'curved', boundaries: walls})
  assert.equal(routed.corridor, undefined)
  assert.ok(routed.gaps?.length, routed.d)
})

test('an S reports its run through a gap only where it has one, between its turns', () => {
  const sides = [
    {x: 0, y: -100, width: 140, height: 400},
    {x: 260, y: -100, width: 140, height: 400},
  ]
  const source = {x: 40, y: 20, width: 60, height: 60}
  const options = {style: 'curved', outset: 0, boundaries: sides}
  const shallow = routeBoxEdge(source, {x: 300, y: 30, width: 60, height: 60}, [], {
    ...options,
    ports: {start: {x: 100, y: 50}, end: {x: 300, y: 60}},
  })
  assert.equal(shallow.gaps, undefined, shallow.d)
  const tall = routeBoxEdge(source, {x: 300, y: 220, width: 60, height: 60}, [], {
    ...options,
    ports: {start: {x: 100, y: 50}, end: {x: 300, y: 250}},
  })
  const [run] = tall.gaps
  const drawn = straightRuns(samplePath(tall.d, 0.5), 'x').find(found => found.low === run.at)
  assert.deepEqual([run.from, run.to], [drawn.from, drawn.to])
})

test('a boundary enclosing two others leaves the gap between them', () => {
  const kids = [
    {x: 0, y: 0, width: 100, height: 200},
    {x: 200, y: 0, width: 100, height: 200},
  ]
  const parent = {x: -50, y: -50, width: 400, height: 300}
  assert.deepEqual(
    boundaryGaps([...kids, parent]).map(gap => [gap.low, gap.high]),
    [[100, 200]],
  )
})

test('a straight shaft between aligned ports stays straight past a gap it crosses only in part', () => {
  const sides = [
    {x: -200, y: 150, width: 100, height: 100},
    {x: 260, y: 150, width: 100, height: 100},
  ]
  const routed = routeBoxEdge({x: 0, y: 0, width: 100, height: 60}, {x: 0, y: 400, width: 100, height: 60}, [], {
    style: 'orthogonal',
    ports: {start: {x: 60, y: 60}, end: {x: 60, y: 400}},
    outset: 0,
    boundaries: sides,
  })
  assert.ok(
    samplePath(routed.d, 0.5).every(point => point.x === 60),
    routed.d,
  )
})

test('a corridor in a gap is judged where its lane draws it, kept between the corridor sides', () => {
  const from = {x: 0, y: 0, width: 120, height: 60}
  const to = {x: 0, y: 400, width: 120, height: 60}
  const block = {x: -20, y: 180, width: 160, height: 80}
  const walls = [
    {x: -400, y: -100, width: 300, height: 700},
    {x: 260, y: -100, width: 200, height: 700},
  ]
  const routed = routeBoxEdge(from, to, [block], {style: 'curved', boundaries: walls, lane: 400})
  assert.equal(routed.corridor, undefined)
  assert.ok(routed.gaps?.length, routed.d)
})

test('an S across gaps with different centres is left to the grid, which centres each leg in its own gap', () => {
  // Two columns of boundaries; the gap between the upper pair is centred at x=150, the lower pair's at x=160.
  const boxes = [
    {x: -100, y: -50, width: 200, height: 145},
    {x: 200, y: -50, width: 200, height: 145},
    {x: -100, y: 105, width: 220, height: 145},
    {x: 200, y: 105, width: 200, height: 145},
  ]
  const centres = Object.fromEntries(boundaryGaps(boxes).map(gap => [gap.id, (gap.low + gap.high) / 2]))
  const routed = routeBoxEdge({x: 0, y: 0, width: 60, height: 40}, {x: 260, y: 200, width: 60, height: 40}, [], {
    style: 'curved',
    ports: {start: {x: 60, y: 20}, end: {x: 260, y: 220}},
    outset: 0,
    boundaries: boxes,
  })
  assert.deepEqual(
    routed.gaps.map(run => run.gap),
    Object.keys(centres),
  )
  for (const run of routed.gaps) assert.equal(run.at, centres[run.gap], `${run.gap} in ${routed.d}`)
  // Drawn there too, stepping between the lines where the gaps meet, and no wider than the boundaries round them.
  const xs = samplePath(routed.d, 0.5).map(point => point.x)
  assert.ok(Math.min(...xs) >= 60 && Math.max(...xs) <= 260, routed.d)
})

test("a corridor whose S bends cross a gap is left to the centred search, which runs them on the gap's line", () => {
  const boxes = [
    {x: -200, y: -80, width: 600, height: 180},
    {x: -200, y: 160, width: 600, height: 500},
  ]
  const [gap] = boundaryGaps(boxes)
  const routed = routeBoxEdge(
    {x: 0, y: 0, width: 120, height: 60},
    {x: 0, y: 400, width: 120, height: 60},
    [{x: -20, y: 180, width: 160, height: 80}],
    {style: 'curved', ports: {start: {x: 60, y: 60}, end: {x: 60, y: 400}}, outset: 0, boundaries: boxes},
  )
  assert.equal(routed.corridor, undefined)
  assert.deepEqual(
    routed.gaps.map(run => run.at),
    [(gap.low + gap.high) / 2],
  )
})

test("an S whose band can't reach a gap's line is left to the centred search", () => {
  const boxes = [
    {x: -100, y: -100, width: 700, height: 200},
    {x: -100, y: 480, width: 700, height: 200},
  ]
  const [gap] = boundaryGaps(boxes)
  const routed = routeBoxEdge(
    {x: 0, y: 0, width: 100, height: 60},
    {x: 300, y: 500, width: 100, height: 60},
    [{x: 800, y: 200, width: 50, height: 50}],
    {style: 'curved', ports: {start: {x: 50, y: 60}, end: {x: 350, y: 500}}, outset: 0, boundaries: boxes},
  )
  assert.deepEqual(
    routed.gaps.map(run => run.at),
    [(gap.low + gap.high) / 2],
  )
})

test('gapLanes keeps a port-fixed shaft on its line and places the other routes clear of it', () => {
  const gap = {id: 'x:0:1', across: 'x', low: 0, high: 400, from: 0, to: 1000}
  const run = (from, to, fixed) => ({
    gap: gap.id,
    across: 'x',
    at: 200,
    from,
    to,
    ends: [
      {along: from, side: 0},
      {along: to, side: 0},
    ],
    ...(fixed ? {fixed} : {}),
  })
  const lanes = gapLanes([[run(0, 500, true)], [run(100, 400)], [run(100, 400)]], [gap]).map(lane => lane.get(gap.id))
  assert.deepEqual(lanes, [undefined, -10, 10])
})

test('gaps that meet end to end can be stepped between where they meet', () => {
  const boxes = [
    {x: -100, y: -50, width: 200, height: 150},
    {x: 200, y: -50, width: 200, height: 150},
    {x: -100, y: 100, width: 220, height: 150},
    {x: 200, y: 100, width: 200, height: 150},
  ]
  const centres = Object.fromEntries(boundaryGaps(boxes).map(gap => [gap.id, (gap.low + gap.high) / 2]))
  const routed = routeBoxEdge({x: 0, y: 0, width: 60, height: 40}, {x: 260, y: 200, width: 60, height: 40}, [], {
    style: 'curved',
    ports: {start: {x: 60, y: 20}, end: {x: 260, y: 220}},
    outset: 0,
    boundaries: boxes,
  })
  for (const run of routed.gaps) assert.equal(run.at, centres[run.gap], routed.d)
  const xs = samplePath(routed.d, 0.5).map(point => point.x)
  assert.ok(Math.min(...xs) >= 60 && Math.max(...xs) <= 260, routed.d)
})

test('in a narrow gap, lanes beside a fixed shaft close up to fit rather than land on it', () => {
  const gap = {id: 'x:0:1', across: 'x', low: 0, high: 2 * boundaryGutter + 10, from: 0, to: 1000}
  const centre = (gap.low + gap.high) / 2
  const run = (from, to, fixed) => ({
    gap: gap.id,
    across: 'x',
    at: centre,
    from,
    to,
    ends: [
      {along: from, side: 0},
      {along: to, side: 0},
    ],
    ...(fixed ? {fixed} : {}),
  })
  const lanes = gapLanes([[run(0, 500, true)], [run(100, 400)], [run(100, 400)]], [gap]).map(lane => lane.get(gap.id))
  assert.deepEqual(lanes, [undefined, -5, 5])
})

test('lanes beside a fixed shaft try the minimum spacing itself before giving up on keeping clear of it', () => {
  const gap = {id: 'x:0:1', across: 'x', low: 0, high: 2 * boundaryGutter + 8, from: 0, to: 1000}
  const run = (from, to, fixed) => ({
    gap: gap.id,
    across: 'x',
    at: (gap.low + gap.high) / 2,
    from,
    to,
    ends: [
      {along: from, side: 0},
      {along: to, side: 0},
    ],
    ...(fixed ? {fixed} : {}),
  })
  const lanes = gapLanes([[run(0, 500, true)], [run(100, 400)], [run(100, 400)], [run(100, 400)]], [gap]).map(lane => lane.get(gap.id))
  assert.deepEqual(lanes, [undefined, -4, -2, 2])
})
