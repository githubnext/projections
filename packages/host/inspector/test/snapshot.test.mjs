import {test} from 'node:test'
import assert from 'node:assert/strict'
import {playbackRequest} from '../dist/ui/snapshot/playback.js'
import {snapshotScope} from '../dist/ui/snapshot/scope.js'
import {customRendererPrefix, snapshotSettings} from '../dist/ui/snapshot/settings.js'

test('snapshot settings come from the query string, with the light color mode, the card frame and no explicit mode or progress by default', () => {
  assert.deepEqual(snapshotSettings('?view=snapshot'), {colorMode: 'light', frame: 'card', withheld: false})
  const commit = 'a'.repeat(40)
  assert.deepEqual(snapshotSettings(`?view=snapshot&color-mode=dark&mode=side-by-side&progress=0.25&definition=${commit}&withheld=1`), {
    colorMode: 'dark',
    frame: 'card',
    withheld: true,
    progress: 0.25,
    mode: 'side-by-side',
    definition: commit,
  })
  assert.equal(snapshotSettings('?progress=0').progress, 0)
  assert.equal(snapshotSettings('?definition=working-tree').definition, 'working-tree')
  // --locale, as Intl writes the tag.
  assert.equal(snapshotSettings('?locale=de-ch').locale, 'de-CH')
  assert.throws(() => snapshotSettings('?locale=not_a_locale'), /isn't a BCP 47 locale tag/u)
  // --focus, --entity and --fit become the renderers' focus.
  assert.deepEqual(snapshotSettings('?focus=changes&fit=1').focus, {on: 'changes', fit: true})
  assert.deepEqual(snapshotSettings('?entity=service%3Aapi').focus, {id: 'service:api'})
  // --focus all shows everything, not the Changes scope; focus=all alone frames what is drawn.
  assert.equal(snapshotSettings('?focus=all&scope=all').scope, 'all')
  assert.equal(snapshotSettings('?focus=all').scope, undefined)
  assert.equal(snapshotSettings('?frame=none').frame, 'none')
  assert.equal(snapshotSettings('?frame=card&matte=%230d1117').matte, '#0d1117')
  // --png gives a hugging card's stage the content's own height when its renderer asks for less.
  assert.equal(snapshotSettings('?frame=card&hug=1&tall=1284').tall, 1284)
  // An exact --height: the hugging box fills the page; --frame none hugs as a card does.
  assert.equal(snapshotSettings('?frame=card&hug=1&fill=1').fill, true)
  assert.equal(snapshotSettings('?frame=none&hug=1').hug, true)
  assert.equal(snapshotSettings('?frame=card&hug=1&room=3').room, 3)
  assert.equal(snapshotSettings('?direction=backward').direction, -1)
  assert.equal(snapshotSettings('?direction=forward').direction, 1)
  assert.equal(snapshotSettings('?turn=80').turnFrameMs, 80)
})

test('--focus all opens a comparison on everything, else on the scope it opens on', () => {
  assert.deepEqual(snapshotScope(snapshotSettings('?focus=all&scope=all')), {changesOnly: false})
  for (const query of ['?focus=all', '?focus=changes', '']) assert.deepEqual(snapshotScope(snapshotSettings(query)), {})
})

test('--entity naming an item the Changes scope leaves out opens a comparison on everything, so the item is drawn', () => {
  const graph = version => ({
    protocolVersion: 0,
    schema: 'graph/v0',
    entities: [
      {id: 'changed', kind: 'service', label: 'Changed', data: {version}},
      {id: 'quiet', kind: 'service', label: 'Quiet', data: {}},
    ],
    relationships: [],
  })
  const subject = {
    mode: 'comparison',
    before: graph('1'),
    after: graph('2'),
    comparison: {
      protocolVersion: 0,
      changes: [
        {id: 'changed', collection: 'entities', before: ['changed'], after: ['changed'], status: 'modified', correspondence: 'exact'},
      ],
      steps: [{changes: ['changed']}],
    },
  }
  // An unchanged item no change needs as context: the snapshot opens on every item.
  assert.deepEqual(snapshotScope(snapshotSettings('?entity=quiet'), subject), {changesOnly: false})
  // A change, an ID no row has (a part a renderer draws), --focus changes or one extraction keep the scope.
  assert.deepEqual(snapshotScope(snapshotSettings('?entity=changed'), subject), {})
  assert.deepEqual(snapshotScope(snapshotSettings('?entity=quiet%2Fpart'), subject), {})
  assert.deepEqual(snapshotScope(snapshotSettings('?entity=quiet&focus=changes'), subject), {})
  assert.deepEqual(snapshotScope(snapshotSettings('?entity=quiet'), {mode: 'extraction', extraction: graph('1')}), {})
})

test('snapshot settings reject anything the CLI never sends', () => {
  assert.throws(() => snapshotSettings('?color-mode=sepia'), /color mode/u)
  // A theme: a built-in theme's name or a seed, as a link's `?theme=`; anything else is refused.
  assert.deepEqual(snapshotSettings('?theme=github').theme, {name: 'github'})
  assert.deepEqual(snapshotSettings(`?theme=${encodeURIComponent('{"dark":{"background":"#000000"}}')}`).theme, {
    seed: {dark: {background: '#000000'}},
  })
  assert.throws(() => snapshotSettings('?theme=sepia'), /isn't a built-in theme/u)
  assert.throws(() => snapshotSettings('?mode=swipe'), /mode/u)
  for (const progress of ['2', '-0.1', '', 'NaN', 'one']) assert.throws(() => snapshotSettings(`?progress=${progress}`), /progress/u)
  assert.throws(() => snapshotSettings('?definition=HEAD'), /full commit/u)
  assert.throws(() => snapshotSettings('?focus=middle'), /focus/u)
  assert.throws(() => snapshotSettings('?scope=changes'), /scope/u)
  assert.throws(() => snapshotSettings('?entity='), /entity/u)
  assert.throws(() => snapshotSettings('?frame=polaroid'), /frame/u)
  for (const matte of ['white', '#12345', '0d1117']) assert.throws(() => snapshotSettings(`?matte=${encodeURIComponent(matte)}`), /matte/u)
  assert.throws(() => snapshotSettings('?frame=none&matte=%23fff'), /matte/u)
  for (const tall of ['0', '-5', '1.5', '', 'tall']) assert.throws(() => snapshotSettings(`?hug=1&tall=${tall}`), /stage height/u)
  assert.throws(() => snapshotSettings('?tall=900'), /stage height/u)
  assert.throws(() => snapshotSettings('?fill=1'), /fills the page height/u)
  for (const room of ['0', '1.5', '']) assert.throws(() => snapshotSettings(`?room=${room}`), /room/u)
  assert.throws(() => snapshotSettings('?frame=page&hug=1'), /hug their content/u)
  assert.throws(() => snapshotSettings('?direction=sideways'), /direction/u)
  for (const turn of ['0', '', 'NaN', '1001']) assert.throws(() => snapshotSettings(`?turn=${turn}`), /turn/u)
})

test('a recording steps the playback in place only with a progress, a direction and a name for the step', () => {
  assert.deepEqual(playbackRequest({progress: 0.25, direction: 'backward', step: '7'}), {progress: 0.25, direction: -1, step: '7'})
  assert.deepEqual(playbackRequest({progress: 1, direction: 'forward', step: '1'}), {progress: 1, direction: 1, step: '1'})
  for (const detail of [
    undefined,
    'light',
    {progress: 2, direction: 'forward', step: '1'},
    {progress: Number.NaN, direction: 'forward', step: '1'},
    {progress: 0.5, direction: 'sideways', step: '1'},
    {progress: 0.5, direction: 'forward', step: ''},
    {progress: 0.5, direction: 'forward', step: 'x'.repeat(65)},
    {progress: 0.5, direction: 'forward'},
  ]) {
    assert.equal(playbackRequest(detail), undefined, JSON.stringify(detail))
  }
})

test('the custom renderer prefix must be a same-origin directory, and is absent when the server serves none', () => {
  const origin = 'http://127.0.0.1:4100'
  assert.equal(
    customRendererPrefix({renderers: [], customRendererBase: '/custom-renderers/ab12/'}, origin),
    `${origin}/custom-renderers/ab12/`,
  )
  assert.equal(customRendererPrefix({renderers: [], customRendererBase: null}, origin), undefined)
  assert.equal(customRendererPrefix({renderers: []}, origin), undefined)
  for (const base of ['https://example.com/x/', '/custom-renderers/ab12', '/x/?q=1', 7]) {
    assert.throws(() => customRendererPrefix({customRendererBase: base}, origin), /custom renderer base/u)
  }
})

test('an animated snapshot is painted at the progress it asked for, not where a step snapped the controller', async () => {
  const {snapshotReadiness} = await import('../dist/ui/snapshot/readiness.js')
  const capabilities = {protocolVersion: 1, comparisonModes: ['animated']}
  const pane = rendered => ({status: 'ready', capabilities, rendered, steps: [0.5], rendererErrors: [], rejected: 0, controls: []})
  const state = rendered => {
    const main = pane(rendered)
    const projection = {
      renderer: {title: 'API', url: '/api'},
      comparing: true,
      mode: 'animated',
      availableModes: ['animated'],
      progress: 0.5,
      panes: {main, before: main, after: main},
    }
    return {
      projection,
      settings: {colorMode: 'light', frame: 'card', withheld: false, progress: 0.4999995},
      comparing: true,
      requested: 'api',
      custom: false,
      notice: undefined,
      panes: [main],
    }
  }
  assert.equal(snapshotReadiness(state(0.5)), 'waiting')
  assert.equal(snapshotReadiness(state(0.4999995)), 'painted')
})

test('a snapshot that waits says for what: its renderer loading, its mode, or the paint it has not acknowledged', async () => {
  const {snapshotReadiness, snapshotWaiting} = await import('../dist/ui/snapshot/readiness.js')
  const capabilities = {protocolVersion: 1, comparisonModes: ['animated']}
  const state = (main, mode = 'animated') => ({
    projection: {
      renderer: {title: 'API', url: '/api'},
      comparing: true,
      mode,
      availableModes: ['animated'],
      progress: 0.5,
      panes: {main, before: main, after: main},
    },
    settings: {colorMode: 'light', frame: 'card', withheld: false, progress: 0.5},
    comparing: true,
    requested: 'api',
    custom: false,
    notice: undefined,
    panes: [main],
  })
  const pane = (status, rendered, more = {}) => ({
    status,
    capabilities,
    rendered,
    steps: [],
    rendererErrors: [],
    rejected: 0,
    controls: [],
    ...more,
  })
  const waits = [
    [state(pane('loading', undefined, {capabilities: undefined})), 'its renderer is still loading'],
    // Said what it can draw, but the paint that reveals its frame isn't acknowledged, or the page hasn't shown it yet.
    [state(pane('loading')), "its renderer hasn't acknowledged painting progress 0.5; it has acknowledged no paint"],
    [state(pane('loading', 0.5)), "its renderer has painted, and the page hasn't shown its frame yet"],
    [state(pane('ready', undefined, {capabilities: undefined})), "its renderer hasn't said what it can draw yet"],
    [state(pane('ready', 0.5), 'diff'), "the stage is still in diff mode, which its renderer doesn't offer"],
    [state(pane('ready')), "its renderer hasn't acknowledged painting progress 0.5; it has acknowledged no paint"],
    [state(pane('ready', 0.25)), "its renderer hasn't acknowledged painting progress 0.5; it last acknowledged progress 0.25"],
  ]
  for (const [waiting, reason] of waits) {
    assert.equal(snapshotReadiness(waiting), 'waiting', reason)
    assert.equal(snapshotWaiting(waiting), reason)
  }
  assert.equal(snapshotReadiness(state(pane('ready', 0.5))), 'painted')
  assert.equal(snapshotWaiting(state(pane('ready', 0.5))), undefined)
})

test('a snapshot waits for a paint at the size its frame has now, not one from before the page grew it', async () => {
  const {snapshotReadiness} = await import('../dist/ui/snapshot/readiness.js')
  const capabilities = {protocolVersion: 1, comparisonModes: ['diff']}
  const state = renderedSize => {
    const main = {
      status: 'ready',
      capabilities,
      rendered: 1,
      renderedSize,
      frameSize: {width: 1280, height: 4000},
      steps: [],
      rendererErrors: [],
      rejected: 0,
      controls: [],
    }
    const projection = {
      renderer: {title: 'Graph', url: '/graph'},
      comparing: true,
      mode: 'diff',
      availableModes: ['diff'],
      progress: 1,
      panes: {main, before: main, after: main},
    }
    return {
      projection,
      settings: {colorMode: 'light', frame: 'card', withheld: false},
      comparing: true,
      requested: 'graph',
      custom: false,
      notice: undefined,
      panes: [main],
    }
  }
  assert.equal(snapshotReadiness(state({width: 1280, height: 200})), 'waiting')
  assert.equal(snapshotReadiness(state({width: 1280, height: 4000})), 'painted')
  // A capture that runs out of time names the size the renderer painted at and its frame's.
  const {sizeWaiting} = await import('../dist/ui/snapshot/readiness.js')
  assert.equal(
    sizeWaiting(state({width: 1280, height: 200}).panes),
    'its renderer last painted its frame at 1280x200 px, and the frame is 1280x4000 px',
  )
  assert.equal(sizeWaiting(state({width: 1280, height: 4000}).panes), undefined)
  // A mode the renderer lacks fails with a kind the CLI reads, beside the message a person reads.
  const asked = state({width: 1280, height: 4000})
  asked.settings.mode = 'side-by-side'
  assert.deepEqual(snapshotReadiness(asked), {
    failure: 'The Graph renderer has no side-by-side mode; it offers diff',
    kind: 'mode-unavailable',
  })
})

test("a snapshot whose renderers couldn't load says so, not that the build lacks the renderer", async () => {
  const {snapshotReadiness} = await import('../dist/ui/snapshot/readiness.js')
  const state = catalogFailure => ({
    projection: {renderer: undefined, availableModes: [], panes: {}},
    settings: {colorMode: 'light', frame: 'card', withheld: false},
    comparing: false,
    requested: 'api',
    custom: false,
    notice: undefined,
    ...(catalogFailure === undefined ? {} : {catalogFailure}),
    panes: [],
  })
  assert.deepEqual(snapshotReadiness(state(undefined)), {failure: 'The renderer "api" is not available in this build of Projections'})
  assert.deepEqual(snapshotReadiness(state('renderers/index.json returned 404')), {
    failure: "The renderers couldn't load: renderers/index.json returned 404",
  })
})

test("a hugging card's two panes ask for what both need in their arrangement", async () => {
  const {pairedHeight} = await import('../dist/ui/snapshot/hug.js')
  // A stage 800 px tall whose panes' frames got 700 px; the after pane asks for 1500.
  const panes = {current: 800, requested: [600, 1500], actual: [700, 700]}
  assert.equal(pairedHeight({...panes, stacked: false}), 1600, 'left and right: the taller pane decides')
  assert.equal(pairedHeight({...panes, stacked: true}), 2400, 'stacked: each equal row grows by it')
  assert.equal(pairedHeight({...panes, requested: [300, 400], stacked: false}), 500, 'content shorter than its frames hugs closer')
  assert.equal(pairedHeight({...panes, requested: [600, undefined], stacked: false}), undefined, 'until both panes ask')
})

test("a hugging card's renderers ask for the page width their content takes where they open", async () => {
  const {requestedWidth} = await import('../dist/ui/snapshot/hug.js')
  // A 1280 px page whose one frame is 1276 px wide; the content is ten times as wide as tall, and asks for 300 px.
  const pane = {aspect: 10, requested: 300, actual: 1276}
  assert.equal(requestedWidth({current: 1280, panes: [pane], columns: false}), 3004, 'one pane: what its frame lacks')
  assert.equal(requestedWidth({current: 1280, panes: [pane, {...pane, aspect: 2}], columns: true}), 4728, 'side by side: twice the most')
  assert.equal(requestedWidth({current: 1280, panes: [{...pane, aspect: 1000}], columns: false}), 30004, 'within rendererLimits')
  assert.equal(
    requestedWidth({current: 1280, panes: [{...pane, aspect: undefined}], columns: false}),
    undefined,
    'until it reports a shape',
  )
})

test("a hugging image is as wide as its renderers' content at its own size, and only when every renderer says", async () => {
  const {naturalWidth} = await import('../dist/ui/snapshot/hug.js')
  // One pane whose frame is 1278 px of a 1280 px page, its content 640 px at its own size: the page loses what it spares.
  assert.equal(naturalWidth({current: 1280, panes: [{natural: 640, actual: 1278}], columns: false}), 642)
  assert.equal(naturalWidth({current: 1280, panes: [{natural: 2000, actual: 1278}], columns: false}), 2002, 'or grows by what it lacks')
  // Side by side, each column gets half of what the page changes by, for the pane that lacks most.
  const panes = [
    {natural: 700, actual: 620},
    {natural: 500, actual: 620},
  ]
  assert.equal(naturalWidth({current: 1280, panes, columns: true}), 1440)
  // A renderer whose content fills whatever width it is given reports none: the page has no width of its own.
  assert.equal(naturalWidth({current: 1280, panes: [{natural: undefined, actual: 1278}], columns: false}), undefined)
  assert.equal(naturalWidth({current: 1280, panes: [], columns: false}), undefined)
})

test('a snapshot of a change that adds what the projection describes says so in its summary bar, not as every item added', async () => {
  const {readFileSync} = await import('node:fs')
  const {createElement} = await import('react')
  const {renderToStaticMarkup} = await import('react-dom/server')
  const {useProjection} = await import('@githubnext/projections-host')
  const {SnapshotFrame} = await import('../dist/ui/snapshot/frames.js')
  const cases = JSON.parse(readFileSync(new URL('../../../schemas/fixtures/missing-input-notices.json', import.meta.url), 'utf8'))
  const render = id => {
    const {before, after} = cases.comparisons.find(item => item.id === id)
    const ids = extraction => [...extraction.entities, ...extraction.relationships].map(item => item.id)
    const changes = [
      ...ids(after.extraction).map(item => ({
        id: `+${item}`,
        status: 'added',
        collection: 'entities',
        correspondence: 'none',
        before: [],
        after: [item],
      })),
      ...ids(before.extraction).map(item => ({
        id: `-${item}`,
        status: 'removed',
        collection: 'entities',
        correspondence: 'none',
        before: [item],
        after: [],
      })),
    ]
    const subject = {
      mode: 'comparison',
      before: before.extraction,
      after: after.extraction,
      comparison: {protocolVersion: 0, changes, steps: [{changes: changes.map(change => change.id)}]},
    }
    function Snapshot() {
      const projection = useProjection({subject, projection: {id: 'ci', title: 'CI'}})
      return createElement(SnapshotFrame, {projection, settings: {frame: 'card', colorMode: 'light'}, comparing: true})
    }
    return renderToStaticMarkup(createElement(Snapshot))
  }
  const added = render('workflow-added')
  assert.match(added, /data-summary-presence="added"/u)
  assert.match(added, /data-sentence="Added in this change · /u)
  assert.doesNotMatch(added, /data-summary-delta=/u)
  assert.match(render('workflow-removed'), /data-sentence="Removed in this change · /u)
  assert.doesNotMatch(render('nothing-missing'), /data-summary-presence/u)
})

test("a snapshot measures its picture by the largest pane's drawn size, and not at all while a pane hasn't said", async () => {
  const {snapshotDrawn} = await import('../dist/ui/snapshot/drawn.js')
  assert.deepEqual(snapshotDrawn([{drawn: {items: 30, changes: 4}}]), {items: 30, changes: 4})
  // Side by side: the pane drawing more changes, then more items.
  assert.deepEqual(snapshotDrawn([{drawn: {items: 30, changes: 4}}, {drawn: {items: 12, changes: 9}}]), {items: 12, changes: 9})
  assert.deepEqual(snapshotDrawn([{drawn: {items: 30, changes: 4}}, {drawn: {items: 31, changes: 4}}]), {items: 31, changes: 4})
  assert.equal(snapshotDrawn([{drawn: {items: 30, changes: 4}}, {}]), undefined)
  assert.equal(snapshotDrawn([{}]), undefined)
  // Opened on an item: framed on it when a pane draws it, not when every pane says it draws nothing the ID names, and
  // unknown when a pane doesn't say.
  const framed = snapshotDrawn([{drawn: {items: 3, changes: 0, focused: false}}, {drawn: {items: 4, changes: 0, focused: true}}])
  assert.deepEqual(framed, {items: 4, changes: 0, focused: true})
  assert.equal(snapshotDrawn([{drawn: {items: 3, changes: 0, focused: false}}]).focused, false)
  assert.equal(snapshotDrawn([{drawn: {items: 3, changes: 0, focused: false}}, {drawn: {items: 4, changes: 0}}]).focused, undefined)
})
