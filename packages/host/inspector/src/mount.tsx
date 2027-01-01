import type {ReactNode} from 'react'
import {loadArtifact} from '@githubnext/projections-engine/artifacts'
import {createRulesRuntime} from '@githubnext/projections-comparator-runtime/browser'
import {rendererCatalog} from '@githubnext/projections-host'
import type {InspectorOpenedOn} from './index.js'
import {createInspectorClient} from './client/create.js'
import {including, type InspectorTransport} from './transport.js'
import type {InspectorHost} from './host.js'
import type {InspectorHandle} from './control.js'
import {FixturesStore} from './fixtures/session.js'
import {FixturesWorkbench} from './fixtures/workbench.js'
import {StagePage} from './fixtures/stage-page.js'
import {ExplorePage} from './explore.js'
import type {SweepLabels} from './sweep/grid.js'
import {SnapshotPage} from './snapshot/page.js'
import {customRendererPrefix, snapshotSettings} from './snapshot/settings.js'
import {markSnapshot} from './snapshot/marker.js'
import {snapshotDocument} from './snapshot/document.js'
import {
  artifactLoader,
  inspectorApp,
  startInspector,
  type InspectorViewOptions,
  type MountedInspector,
  type StartAssets,
  type Started,
} from './start.js'

export type {InspectorAnnotations, InspectorHost, InspectorHostTheme} from './host.js'
export type {InspectorOpenedOn} from './index.js'
export type {
  InspectorHandle,
  InspectorKeptResult,
  InspectorPairRequest,
  InspectorResultIdentity,
  InspectorRunning,
  InspectorSummary,
} from './control.js'
export type {InspectorTransport, InspectorTransportRequest, InspectorChangeChannel, TransportMessage, TransportReply} from './transport.js'
/**
 * The host's renderer catalog loaders, for hosts that supply their own `InspectorAssets.renderers`: `rendererCatalog`
 * loads once and retries after a failure; `loadRendererCatalog` is the single request it makes.
 */
export {loadRendererCatalog, rendererCatalog} from '@githubnext/projections-host'
export type {RendererCatalog, RendererCatalogResult} from '@githubnext/projections-host'
/** Renderer documents as Blob URLs with the page's script nonce, for hosts whose frames load them that way. */
export {rendererBlobDocument, rendererDocumentHtml} from '@githubnext/projections-host'
export {relayRendererFrames} from './frames.js'
export {StartupShell, type MountedInspector} from './start.js'
export {
  createMessageTransport,
  including,
  InspectorRequestError,
  isApiPath,
  parseTransportMessage,
  requestErrorMessage,
  transportTag,
} from './transport.js'

/**
 * Where the Inspector's browser assets are: the shared engine (its Worker and Wasm modules), the comparator
 * runtime's Worker and the rules interpreter, and the built-in renderer bundles. A web page serves them beside itself
 * (`webAssets`); a host whose document can't start Workers from its resource URLs supplies Blob URLs and bytes.
 */
export interface InspectorAssets extends StartAssets {
  comparator: {workerUrl: URL | string; rulesInterpreterUrl: URL | string}
}

/** The assets as the Inspector's build lays them out under `base` (by default, beside the page). */
export function webAssets(base: URL | string = new URL('./', document.baseURI)): InspectorAssets {
  const at = (path: string) => new URL(path, base)
  // Shared by every mount of these assets; a failure is forgotten, so the next mount asks again.
  const catalog = rendererCatalog({base: at('renderers/')})
  return {
    engine: {
      workerUrl: at('engine/worker-entry.js'),
      wasm: {url: at('engine/engine.wasm')},
      comparator: {url: at('engine/default-comparator.wasm')},
    },
    comparator: {workerUrl: at('comparator/worker-entry.js'), rulesInterpreterUrl: at('comparator/rules.wasm')},
    renderers: catalog.load,
  }
}

/** The options of `mountInspector`: the runner's transport, the host's capabilities and assets, and what to open. */
export interface MountInspectorOptions extends InspectorViewOptions {
  transport: InspectorTransport
  host?: InspectorHost
  assets?: InspectorAssets
  /**
   * The view to open (the page's `?view=`): `explore` (the Explore view), `inspect` (the Inspector, even in an
   * explore session), or the headless pages' `snapshot` and `stage`. By default an explore session opens on Explore.
   */
  view?: string | null
  /**
   * Follow the pages' own `?view=` links by switching the mounted view, for hosts without page navigation (webviews).
   * A link's `projection`, `before` and `after` (as Explore's sweep opens a change) become the next `initial`.
   */
  viewLinksInPlace?: boolean
  /**
   * The projection and pair the Inspector opens on, instead of the page's `?projection&before&after`. The projection
   * may be an explore candidate the runner offers but doesn't list; the Inspector asks for it to be listed too.
   */
  initial?: InspectorOpenedOn
  /** The page's query, for the snapshot view's settings. */
  search?: string
  /** Receives the handle a host drives the Inspector with, once it is shown (`null` when it goes away). */
  onHandle?: (handle: InspectorHandle | null) => void
  /** The Explore view's recent-changes grid copy, in the host's words (its buttons and empty state). */
  sweepLabels?: SweepLabels
}

/**
 * Mounts the Inspector into `element`: it starts the shared engine, reads the runner through `transport` and
 * presents the repository (or the runner's document, or its fixtures). Host capabilities are optional; without
 * them it behaves as the web page does.
 */
export function mountInspector(element: HTMLElement, options: MountInspectorOptions): MountedInspector {
  const {transport} = options
  let view = options.view ?? null
  let initial = options.initial
  const assets = options.assets ?? webAssets()
  const rules = createRulesRuntime({workerUrl: assets.comparator.workerUrl, rulesInterpreterUrl: assets.comparator.rulesInterpreterUrl})

  /** What the runner asks to be shown: its fixtures, its Explore view, a snapshot, or the Inspector. */
  async function open(started: Started): Promise<ReactNode> {
    const api = createInspectorClient({transport: initial?.projection ? including(transport, initial.projection) : transport})
    const {engine, builtins, rendererFailure} = started
    // A viewer's server presents a repository, never fixtures, and doesn't answer for them.
    const fixtures = options.chrome === 'viewer' ? null : await api.fixtures()
    if (fixtures) {
      const context = {api, engine, rules, builtins: await builtins, rendererFailure: await rendererFailure}
      const store = new FixturesStore(context, fixtures)
      void store.watch()
      const stop = () => store.stop()
      addEventListener('pagehide', stop)
      started.onStop(stop)
      started.onStop(() => removeEventListener('pagehide', stop))
      return view === 'stage' ? <StagePage store={store} context={context} /> : <FixturesWorkbench store={store} context={context} />
    }
    const [supplied, {base, withheld, origin}] = await Promise.all([
      api.document(),
      api.renderers().then(
        list => ({base: list?.customRendererBase, withheld: list?.customRendererWithheld, origin: list?.customRendererOrigin}),
        () => ({base: undefined, withheld: undefined, origin: undefined}),
      ),
    ])
    // An explore session opens on its Explore view; `inspect` opens the Inspector.
    if (!supplied && (view === 'explore' || (view === null && (await api.explore().catch(() => undefined))?.session))) {
      return <ExplorePage api={api} {...(options.sweepLabels ? {sweepLabels: options.sweepLabels} : {})} />
    }
    if (view === 'snapshot') {
      // Presents the document the CLI computed, as `projections snapshot` asked.
      const settings = snapshotSettings(options.search ?? '')
      if (!supplied) throw new Error('The snapshot page needs a document; it is opened by projections snapshot')
      const snapshot = await snapshotDocument(supplied, engine)
      const review = snapshot.format === 'projections.comparison' ? await engine.review(snapshot.comparison) : undefined
      const custom =
        settings.definition && !settings.withheld
          ? customRendererPrefix(await transport.request({method: 'GET', path: '/api/renderers'}), transport.origin)
          : undefined
      return (
        <SnapshotPage
          document={snapshot}
          review={review}
          settings={settings}
          renderers={await builtins}
          rendererFailure={await rendererFailure}
          customRendererBase={custom}
        />
      )
    }
    const decode = artifactLoader(loadArtifact, engine, options)
    const initialDocument = supplied ? await decode(JSON.stringify(supplied)) : undefined
    return inspectorApp(options, started, {
      ...(supplied ? {} : {api}),
      engine,
      loadArtifact: decode,
      renderers: await builtins,
      rendererFailure: await rendererFailure,
      rules,
      ...(initial ? {initial} : {}),
      ...(base ? {customRendererBase: base} : {}),
      ...(withheld ? {customRendererWithheld: withheld} : {}),
      ...(origin ? {customRendererOrigin: origin} : {}),
      ...(initialDocument ? {initialDocument} : {}),
    })
  }

  const onFailure = (message: string) => {
    if (view === 'snapshot') markSnapshot('failed', message)
  }
  const mounted = startInspector(element, {...options, assets, onFailure}, open)
  if (!options.viewLinksInPlace) return {handle: mounted.handle, unmount: mounted.unmount}
  // Following a view link in place opens that view, on the link's projection and pair, as the next start.
  const click = (event: MouseEvent) => {
    const href = (event.target as Element | null)?.closest('a[href]')?.getAttribute('href')
    const query = href?.startsWith('?') ? new URLSearchParams(href) : undefined
    const next = query?.get('view')
    if (!query || !next) return
    event.preventDefault()
    view = next
    const opened = Object.fromEntries(
      (['projection', 'before', 'after'] as const).flatMap(key => (query.get(key) ? [[key, query.get(key)!]] : [])),
    ) as InspectorOpenedOn
    initial = Object.keys(opened).length ? opened : undefined
    mounted.restart()
  }
  element.addEventListener('click', click)
  return {
    handle: mounted.handle,
    unmount() {
      element.removeEventListener('click', click)
      mounted.unmount()
    },
  }
}
