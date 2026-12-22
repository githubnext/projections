import {test} from 'node:test'
import assert from 'node:assert/strict'
import {pathSpline, smoothRoute, splinePath, squareRoute} from '@githubnext/projections-renderer-kit'
import {morphPicture, pictureTravel, stageHold} from '../node_modules/.cache/test/scope-morph.js'

// A scope switch moves the diff from one layout to the other: cards, frames, arrows and bounds on one clock.

const unit = (id, x, y) => ({id, x, y, width: 200, height: 60})
const route = (start, end) => ({d: `M${start.x} ${start.y} L${end.x} ${end.y}`, start, base: end, end})
const picture = (units, routes = {}, frames = [], links = []) => ({
  units,
  routes: new Map(Object.entries(routes)),
  frames,
  bounds: {x: 0, y: 0, width: 1000, height: 800},
  links,
  folds: new Map(),
  arriving: new Map(),
})
/** A link's record, as a picture draws it. */
const link = (key, fromId, toId) => ({id: key, key, fromId, toId, from: {x: 0, y: 0}, to: {x: 0, y: 0}, status: 'unchanged', opacity: 1})

test('a card both layouts draw moves, and an arrow both draw moves square with it', () => {
  const from = picture([unit('api', 100, 100), unit('db', 100, 300)], {'api>db': route({x: 100, y: 130}, {x: 100, y: 270})})
  const to = picture([unit('api', 300, 100), unit('db', 300, 500)], {'api>db': route({x: 300, y: 130}, {x: 300, y: 470})})
  const half = morphPicture(from, to, 0.5, new Map([['api>db', {from: 'api', to: 'db'}]]))
  assert.deepEqual(
    half.units.map(({id, x, y}) => [id, x, y]),
    [
      ['api', 200, 100],
      ['db', 200, 400],
    ],
  )
  const moved = half.routes.get('api>db')
  assert.deepEqual(
    [moved.start, moved.base],
    [
      {x: 200, y: 130},
      {x: 200, y: 370},
    ],
  )
  assert.equal(moved.d, 'M200,130 C200,210 200,290 200,370')
  assert.equal(pictureTravel(from, to), Math.hypot(200, 200))
})

test('a card and an arrow only the new layout draws fade in, the arrow on the cards it joins while they move', () => {
  const from = picture([unit('api', 100, 100)])
  const to = picture([unit('api', 100, 300), unit('cache', 400, 300)], {'api>cache': route({x: 200, y: 300}, {x: 300, y: 300})}, [
    {module: 'Shop', x: 0, y: 200, width: 600, height: 200},
  ])
  const half = morphPicture(from, to, 0.5, new Map([['api>cache', {from: 'api', to: 'cache'}]]))
  assert.ok(half.arriving.get('cache') < 1)
  assert.ok(half.arriving.get('api>cache') < 1)
  assert.ok(half.arriving.has('frame:Shop'))
  // Its source is still on its way down, 100 above where it goes: the arrow leaves from where it is.
  assert.deepEqual(half.routes.get('api>cache').start, {x: 200, y: 200})
  assert.equal(morphPicture(from, to, 1, new Map()).arriving.get('cache'), 1)
})

test('a listing card whose collection line only the new layout draws grows its service part with the move, its rows under it', () => {
  const kinds = {after: [{y: 14, text: 'IEventSink'}]}
  const collection = {after: [{y: 28, text: 'every registration injected as a collection by Publisher'}]}
  const listed = (split, withCollection) => ({
    ...unit('sinks', 100, 100),
    listing: {rows: [], layout: {height: 120, kind: kinds, ...(withCollection ? {collection} : {}), split, rows: [], dependencies: []}},
  })
  const from = picture([listed(24, false)])
  const to = picture([listed(38, true)])
  const half = morphPicture(from, to, 0.5, new Map())
  assert.deepEqual(half.units[0].scopeSplit, {split: 31, collection: {lines: collection, presence: 0.5}})
  const back = morphPicture(to, from, 0.25, new Map())
  assert.deepEqual(back.units[0].scopeSplit, {split: 34.5, collection: {lines: collection, presence: 0.75}}, 'and shrinks it back')
  assert.equal(morphPicture(from, from, 0.5, new Map()).units[0].scopeSplit, undefined, 'one both draw alike is drawn as it is')
  // Switched back halfway, it goes on from where it was drawn.
  const reversed = morphPicture(half, from, 0, new Map())
  assert.deepEqual(reversed.units[0].scopeSplit, {split: 31, collection: {lines: collection, presence: 0.5}})
  assert.deepEqual(morphPicture(half, from, 0.5, new Map()).units[0].scopeSplit, {
    split: 27.5,
    collection: {lines: collection, presence: 0.25},
  })
})

test("the old picture is drawn in the new one's bounds, where it sat in its own", async () => {
  const {rebased} = await import('../node_modules/.cache/test/scope-morph.js')
  const from = {
    ...picture([unit('api', 100, 100)], {'api>db': route({x: 100, y: 130}, {x: 100, y: 270})}),
    bounds: {x: 40, y: 60, width: 600, height: 400},
  }
  const moved = rebased(from, {x: -60, y: 10, width: 900, height: 700})
  assert.deepEqual(
    moved.units.map(({x, y}) => [x, y]),
    [[0, 50]],
  )
  assert.deepEqual(moved.routes.get('api>db').start, {x: 0, y: 80})
  assert.equal(moved.bounds.x, -60)
})

test('an arrow whose ends change faces is drawn again with its cards rather than moved through them', () => {
  // The cycle that put db below api is broken: db moves above it, so the arrow leaves api's top for db's bottom.
  const from = picture([unit('api', 100, 100), unit('db', 100, 300)], {'api>db': route({x: 100, y: 130}, {x: 100, y: 270})})
  const to = picture([unit('api', 100, 300), unit('db', 100, 100)], {'api>db': route({x: 100, y: 270}, {x: 100, y: 130})})
  const half = morphPicture(from, to, 0.5, new Map([['api>db', {from: 'api', to: 'db'}]]))
  assert.ok(half.arriving.get('api>db') < 1)
  // Its source is halfway down, 100 above where it goes: the arrow leaves from its top there, not from inside it.
  assert.deepEqual(half.routes.get('api>db').start, {x: 100, y: 170})
})

test('a card that grows grows as it moves, and an arrow arriving on it leaves from where its bottom is drawn', async () => {
  const {diMetrics} = await import('../node_modules/.cache/test/geometry.js')
  const tall = (id, x, y, height) => ({...unit(id, x, y), height})
  const top = 100 - diMetrics.height / 2
  const from = picture([tall('list', 100, 100, 60)])
  // In All the listing holds more rows: it is twice as tall, and a new arrow leaves its bottom.
  const to = picture([tall('list', 100, 100, 120), unit('db', 100, 400)], {
    'list>db': route({x: 100, y: top + 120}, {x: 100, y: 370}),
  })
  const half = morphPicture(from, to, 0.5, new Map([['list>db', {from: 'list', to: 'db'}]]))
  assert.equal(half.units.find(({id}) => id === 'list').height, 90)
  // Its bottom is drawn 30 above where it goes, and so is where the arrow leaves it.
  assert.deepEqual(half.routes.get('list>db').start, {x: 100, y: top + 90})
})

test('an arrow whose course another way can only be matched by cutting a corner is drawn again, never blended', () => {
  // Routes as the kit draws them: runs joined by quarter turns, leaving each card square to its face.
  const drawn = (...corners) => {
    const points = corners.map(([x, y]) => ({x, y}))
    const [start, next, end] = [points[0], points[1], points.at(-1)]
    const axis = next.x === start.x ? {x: 0, y: 1} : {x: 1, y: 0}
    return {d: splinePath(smoothRoute(points, axis, {lead: false})), start, base: end, end}
  }
  // Down from api's bottom into db's top, then, with db beside it, out of api's right side into db's left.
  const from = picture([unit('api', 100, 100), unit('db', 100, 300)], {
    'api>db': drawn([100, 130], [100, 200], [300, 200], [300, 270]),
  })
  const to = picture([unit('api', 100, 100), unit('db', 400, 300)], {
    'api>db': drawn([200, 100], [250, 100], [250, 300], [300, 300]),
  })
  const ends = new Map([['api>db', {from: 'api', to: 'db'}]])
  for (const mix of [0.2, 0.8]) {
    const frame = morphPicture(from, to, mix, ends)
    assert.ok(frame.arriving.get('api>db') < 1, `faded ${mix} of the way`)
    // Its course reads as square: runs across and along the page joined by quarter turns, never a slant.
    assert.ok(squareRoute(pathSpline(frame.routes.get('api>db').d)), frame.routes.get('api>db').d)
  }
})

test("a scope switch's scale is held, the view's own scale from before it isn't restored, and one set since wins", () => {
  const module = {key: 'module', scale: 0.5}
  const scope = {key: 'scope', scale: 0.8}
  assert.equal(stageHold(undefined, module, undefined), module)
  // The switch began with the module's hold in place: the switch holds, and the module's isn't restored after.
  assert.equal(stageHold(scope, module, 'module'), scope)
  assert.equal(stageHold(undefined, module, 'module'), undefined)
  // A module opened since the switch began is the person's latest choice, even while the switch still holds (as under
  // reduced motion, until the next switch).
  const later = {key: 'later', scale: 0.6}
  assert.equal(stageHold(scope, later, 'module'), later)
  assert.equal(stageHold(scope, later, undefined), later)
})

test('a card arriving in a module that moves and grows stays inside the module as it is drawn', async () => {
  const {diMetrics} = await import('../node_modules/.cache/test/geometry.js')
  const {pad, header} = (await import('../node_modules/.cache/test/constants.js')).moduleFrameMetrics
  const top = card => card.y - diMetrics.height / 2
  // The Shop module moves to another column and gains the cache card in All.
  const from = picture([unit('api', 150, 100)], {}, [{module: 'Shop', x: 30, y: 40, width: 240, height: 140}])
  const to = picture([unit('api', 650, 400), unit('cache', 650, 500)], {}, [{module: 'Shop', x: 530, y: 340, width: 240, height: 240}])
  for (let step = 0; step <= 10; step++) {
    const {units, frames} = morphPicture(from, to, step / 10, new Map())
    const frame = frames.find(each => each.module === 'Shop')
    const cache = units.find(each => each.id === 'cache')
    const inside =
      cache.x - cache.width / 2 >= frame.x + pad - 1e-9 &&
      cache.x + cache.width / 2 <= frame.x + frame.width - pad + 1e-9 &&
      top(cache) >= frame.y + header - 1e-9 &&
      top(cache) + cache.height <= frame.y + frame.height - pad + 1e-9
    assert.ok(inside, `the arriving card is inside its module, below its label, at ${step / 10}`)
  }
  assert.deepEqual(
    ['x', 'y'].map(key => morphPicture(from, to, 1, new Map()).units.find(each => each.id === 'cache')[key]),
    [650, 500],
  )
})

test('a listing arriving taller than its module is drawn stays inside it, below its label, as tall as its room', async () => {
  const {diMetrics} = await import('../node_modules/.cache/test/geometry.js')
  const {pad, header} = (await import('../node_modules/.cache/test/constants.js')).moduleFrameMetrics
  const top = card => card.y - diMetrics.height / 2
  const listing = (id, x, y, height) => ({...unit(id, x, y), height})
  const from = picture([unit('api', 150, 100)], {}, [{module: 'Shop', x: 30, y: 40, width: 240, height: 140}])
  const to = picture([unit('api', 150, 100), listing('ledger', 150, 150 + diMetrics.height / 2, 500)], {}, [
    {module: 'Shop', x: 30, y: 40, width: 240, height: 640},
  ])
  for (let step = 0; step <= 10; step++) {
    const {units, frames} = morphPicture(from, to, step / 10, new Map())
    const frame = frames.find(each => each.module === 'Shop')
    const ledger = units.find(each => each.id === 'ledger')
    assert.ok(top(ledger) >= frame.y + header - 1e-9, `below the module's label at ${step / 10}`)
    assert.ok(top(ledger) + ledger.height <= frame.y + frame.height - pad + 1e-9, `inside the module at ${step / 10}`)
  }
  assert.equal(morphPicture(from, to, 1, new Map()).units.find(each => each.id === 'ledger').height, 500)
})

test('an arrow whose route both layouts draw alike keeps its own path, curves and all, through the move', () => {
  const curved = {d: 'M100 130 C100 200 300 200 300 270', start: {x: 100, y: 130}, base: {x: 300, y: 270}, end: {x: 300, y: 270}}
  const cards = [unit('api', 100, 100), unit('db', 300, 300)]
  const from = picture(cards, {'api>db': curved})
  const to = picture([...cards, unit('cache', 600, 300)], {'api>db': curved})
  assert.equal(morphPicture(from, to, 0.5, new Map()).routes.get('api>db')?.d, curved.d)
})

test('an arrow arriving between cards already where it was laid out for them keeps its own path as it fades in', () => {
  const curved = {d: 'M100 130 C100 200 300 200 300 270', start: {x: 100, y: 130}, base: {x: 300, y: 270}, end: {x: 300, y: 270}}
  const cards = [unit('api', 100, 100), unit('db', 300, 300)]
  const from = picture(cards)
  const to = picture(cards, {'api>db': curved})
  const ends = new Map([['api>db', {from: 'api', to: 'db'}]])
  const {routes, arriving} = morphPicture(from, to, 0.5, ends)
  assert.ok(arriving.has('api>db'), 'it arrives')
  assert.equal(routes.get('api>db')?.d, curved.d)
})

test("a curved route the new layout draws alike, only its bounds' origin moved, keeps its curves through the move", () => {
  const curve = (dx, dy) => ({
    d: `M${100 + dx} ${130 + dy} C${100 + dx} ${200 + dy} ${300 + dx} ${200 + dy} ${300 + dx} ${270 + dy}`,
    start: {x: 100 + dx, y: 130 + dy},
    base: {x: 300 + dx, y: 270 + dy},
    end: {x: 300 + dx, y: 270 + dy},
  })
  const from = {
    ...picture([unit('api', 100, 100), unit('db', 300, 300)], {'api>db': curve(0, 0)}),
    bounds: {x: 0, y: 0, width: 600, height: 400},
  }
  // The new layout reaches further up and left, so its bounds start 50 across and 20 down from the old: the same
  // picture, drawn 50 and 20 further on.
  const to = {
    ...picture([unit('api', 150, 120), unit('db', 350, 320), unit('cache', 650, 320)], {'api>db': curve(50, 20)}),
    bounds: {x: 50, y: 20, width: 800, height: 400},
  }
  const drawn = morphPicture(from, to, 0.5, new Map()).routes.get('api>db')?.d
  assert.equal(drawn, curve(50, 20).d)
})

test('a card arriving in a module narrower than it is drawn no wider than the module has room for', async () => {
  const {pad} = (await import('../node_modules/.cache/test/constants.js')).moduleFrameMetrics
  // The module opens from one card's width to two side by side; the second card arrives in it.
  const from = picture([unit('api', 150, 100)], {}, [{module: 'Shop', x: 30, y: 40, width: 120, height: 140}])
  const to = picture([unit('api', 150, 100), unit('cache', 380, 100)], {}, [{module: 'Shop', x: 30, y: 40, width: 480, height: 140}])
  for (const mix of [0, 0.25, 0.5]) {
    const {units, frames} = morphPicture(from, to, mix, new Map())
    const frame = frames.find(each => each.module === 'Shop')
    const cache = units.find(each => each.id === 'cache')
    assert.ok(cache.x - cache.width / 2 >= frame.x + pad - 1e-9, `inside its left at ${mix}`)
    assert.ok(cache.x + cache.width / 2 <= frame.x + frame.width - pad + 1e-9, `inside its right at ${mix}`)
  }
  assert.equal(morphPicture(from, to, 1, new Map()).units.find(each => each.id === 'cache').width, 200)
})

test('what only the old layout draws fades out where it was, its arrows with it, rather than vanishing', () => {
  // All to Changes: the Store module, its cache card and the arrow to it leave; api stays. The new scope's links don't
  // hold the arrow's record: the old picture carries it.
  const from = picture(
    [unit('api', 150, 100), unit('cache', 500, 100)],
    {'api>cache': route({x: 250, y: 100}, {x: 400, y: 100})},
    [
      {module: 'Shop', x: 30, y: 0, width: 240, height: 200},
      {module: 'Store', x: 380, y: 0, width: 240, height: 200},
    ],
    [link('api>cache', 'api', 'cache')],
  )
  const to = picture([unit('api', 150, 100)], {}, [{module: 'Shop', x: 30, y: 0, width: 240, height: 200}])
  const early = morphPicture(from, to, 0.2, new Map())
  const cache = early.units.find(each => each.id === 'cache')
  assert.deepEqual([cache?.x, cache?.y], [500, 100], 'drawn where it was')
  for (const key of ['cache', 'api>cache', 'frame:Store']) {
    const presence = early.arriving.get(key)
    assert.ok(presence !== undefined && presence > 0 && presence < 1, `${key} fading out: ${presence}`)
  }
  assert.ok(early.routes.has('api>cache'))
  assert.deepEqual(
    early.links.map(each => each.key),
    ['api>cache'],
    'drawn by its own record',
  )
  assert.ok(early.frames.some(frame => frame.module === 'Store'))
  assert.equal(morphPicture(from, to, 0.8, new Map()).arriving.get('cache'), 0, 'gone before the move ends')
})

test('a fold card leaving is drawn as a fold until it has gone', () => {
  const fold = {members: ['a', 'b']}
  const from = {...picture([unit('api', 150, 100), unit('more', 500, 100)]), folds: new Map([['more', fold]])}
  const to = picture([unit('api', 150, 100)])
  assert.equal(morphPicture(from, to, 0.2, new Map()).folds.get('more'), fold)
})

test('a move turned back mid-way fades each card on from how present it was drawn, not from whole', () => {
  // Drawn mid-way to All: cache was arriving, a third present; Changes, switched back to, leaves it out.
  const given = {...picture([unit('api', 150, 100), unit('cache', 500, 100)]), arriving: new Map([['cache', 1 / 3]])}
  const back = morphPicture(given, picture([unit('api', 150, 100)]), 0, new Map())
  assert.ok(Math.abs((back.arriving.get('cache') ?? 1) - 1 / 3) < 1e-9, 'leaves from a third present, not whole')
  // Switched back again to All: it comes back to whole from a third, not from nothing.
  const again = morphPicture(given, picture([unit('api', 150, 100), unit('cache', 500, 100)]), 0, new Map())
  assert.ok(Math.abs((again.arriving.get('cache') ?? 1) - 1 / 3) < 1e-9, 'shared again, from a third present')
  assert.equal(morphPicture(given, picture([unit('api', 150, 100), unit('cache', 500, 100)]), 1, new Map()).arriving.get('cache'), 1)
  // An arrow fading back in on a new course, turned back: its old course fades out from as present as it was drawn.
  const fading = {
    ...picture([unit('api', 100, 100), unit('db', 100, 300)], {'api>db': route({x: 100, y: 130}, {x: 100, y: 270})}),
    arriving: new Map([['api>db', 0.4]]),
  }
  const turned = picture([unit('api', 100, 300), unit('db', 100, 100)], {'api>db': route({x: 100, y: 270}, {x: 100, y: 130})})
  const reversed = morphPicture(fading, turned, 0, new Map([['api>db', {from: 'api', to: 'db'}]]))
  assert.ok(Math.abs(reversed.arriving.get('api>db') - 0.4) < 1e-9, 'its old course from 0.4, not whole')
})

test('a card leaving is drawn inside its box as drawn, so nothing it holds spills past it as its module shrinks', async () => {
  const {createElement} = await import('react')
  const {renderToStaticMarkup} = await import('react-dom/server')
  const {Growing} = await import('../node_modules/.cache/test/scope-move.js')
  const drawn = size =>
    renderToStaticMarkup(
      createElement('svg', null, createElement(Growing, {unit: unit('legacy', 100, 100), size, presence: 0.5, id: 'clip-legacy'}, 'rows')),
    )
  assert.match(drawn(undefined), /clip-path="url\(#clip-legacy\)"/u)
  assert.doesNotMatch(drawn({width: 200, height: 60}), /clip-path/u, 'a card at its full size is drawn as it is')
})

test('an arrow whose fold the new layout swaps for its member leaves on its old course with the fold, not detached', () => {
  // Out of api's bottom into the fold in the old layout; out of api's right into the member in the new one.
  const from = picture(
    [unit('api', 100, 100), unit('fold', 100, 300)],
    {k: route({x: 100, y: 130}, {x: 100, y: 270})},
    [],
    [link('k', 'api', 'fold')],
  )
  const to = picture(
    [unit('api', 100, 100), unit('fold', 400, 300), unit('member', 600, 100)],
    {k: route({x: 200, y: 100}, {x: 500, y: 100})},
    [],
    [link('k', 'api', 'member')],
  )
  const early = morphPicture(from, to, 0.25, new Map([['k', {from: 'api', to: 'member'}]]))
  // The fold is a quarter of the way to its new place: the old course's end goes with it.
  assert.ok(Math.abs(early.routes.get('k').end.x - 175) < 1e-6, `its end at ${early.routes.get('k').end.x}`)
  // Its record names the card its course ends on, the fold, until it is drawn on its new course.
  assert.equal(early.links.find(each => each.key === 'k').toId, 'fold')
  // Switched back from there: it goes back with the fold, from where it was drawn.
  const back = morphPicture(early, from, 0.1, new Map([['k', {from: 'api', to: 'fold'}]]))
  assert.ok(Math.abs(back.routes.get('k').end.x - 167.5) < 1, `back, its end at ${back.routes.get('k').end.x}`)
})

test('what only the old layout draws is drawn no more once it has faded out, while what arrives stays drawn', () => {
  const from = picture(
    [unit('api', 100, 100), unit('legacy', 100, 300)],
    {'api>legacy': route({x: 100, y: 130}, {x: 100, y: 270})},
    [{module: 'Old', x: 0, y: 240, width: 240, height: 140}],
    [link('api>legacy', 'api', 'legacy')],
  )
  const to = picture([unit('api', 100, 100), unit('cache', 400, 100)])
  const ends = new Map()
  const early = morphPicture(from, to, 0.1, ends)
  assert.ok(early.units.some(each => each.id === 'legacy') && early.routes.has('api>legacy'))
  const late = morphPicture(from, to, 0.9, ends)
  assert.equal(late.arriving.get('legacy'), 0)
  assert.ok(!late.units.some(each => each.id === 'legacy'), 'the faded card is gone')
  assert.ok(!late.routes.has('api>legacy') && !late.links.some(each => each.key === 'api>legacy'), 'its arrow is gone')
  assert.ok(!late.frames.some(each => each.module === 'Old'), 'its module is gone')
  assert.ok(
    early.units.some(each => each.id === 'cache'),
    'an arrival is drawn from the start',
  )
})

test('an arrow whose member the new layout swaps for a fold it already drew is drawn again, never moved between them', () => {
  const from = picture(
    [unit('api', 100, 100), unit('member', 100, 300), unit('fold', 400, 300)],
    {k: route({x: 100, y: 130}, {x: 100, y: 270})},
    [],
    [link('k', 'api', 'member')],
  )
  // The same course, now into the fold, which moves under where the member was.
  const to = picture(
    [unit('api', 100, 100), unit('fold', 100, 300)],
    {k: route({x: 100, y: 130}, {x: 100, y: 270})},
    [],
    [link('k', 'api', 'fold')],
  )
  const early = morphPicture(from, to, 0.25, new Map([['k', {from: 'api', to: 'fold'}]]))
  assert.ok(early.arriving.get('k') < 1, 'it fades out on its old course into the member')
  assert.equal(early.links.find(each => each.key === 'k').toId, 'member')
})
