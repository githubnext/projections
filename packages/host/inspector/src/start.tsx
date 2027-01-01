// Starting a mounted Inspector: its root, the host's accent and links, the engine, the built-in renderers, and the
// startup failure with its retry. What it then opens is the caller's: `mountInspector` asks the runner (its fixtures,
// Explore, a snapshot or the Inspector), and an exported page presents the one document written into it. An exported
// page imports this and not `mount.tsx`, so its script carries none of the views it never opens.
import type {ReactNode} from 'react'
import {createRoot} from 'react-dom/client'
import {createWorkerEngine, type WorkerEngine, type WorkerEngineOptions} from '@githubnext/projections-engine/worker'
import type {ArtifactComparisons, ArtifactDocument} from '@githubnext/projections-engine/artifacts/written'
import type {ProjectionEngine} from '@githubnext/projections-schemas'
import {LoadingStatus, catalogRenderers, type RendererCatalogResult, type RendererEntry} from '@githubnext/projections-host'
import {Alert, AlertDescription, Button, ScopedRoot, useColorMode} from '@githubnext/projections-host/ui/components'
import {CircleAlert} from 'lucide-react'
import {InspectorApp} from './app/inspector-app.js'
import type {InspectorAppProps} from './app/props.js'
import {InspectorHostProvider, externalUrl, useHostTheme, type InspectorHost} from './host.js'
import type {InspectorHandle} from './control.js'
import {noop} from './noop.js'

/** The engine and built-in renderers a mount starts (`InspectorAssets`' `engine` and `renderers`). */
export interface StartAssets {
  /**
   * The engine's Worker and modules, or, for a page that may start neither Workers nor WebAssembly (a pull request
   * artifact's preview), an engine in the document (the export page's `savedEngine`).
   */
  engine: Pick<WorkerEngineOptions, 'workerUrl' | 'wasm' | 'comparator'> | {inDocument: () => Promise<ProjectionEngine>}
  /**
   * The built-in renderer bundles: a list, or a `RendererCatalogResult` (`rendererCatalog(...).load()`), whose
   * `failure` the views show instead of saying no renderer fits. Without any, the host's table and text views still
   * present everything.
   */
  renderers: () => Promise<readonly RendererEntry[] | RendererCatalogResult>
}

/** What `mountInspector` and the export page pass on to the Inspector they open (see `MountInspectorOptions`). */
export interface InspectorViewOptions {
  /** A host UI's projection view (see `InspectorAppProps.projectionView`), such as the VS Code UI's. */
  projectionView?: InspectorAppProps['projectionView']
  /** A host UI's loading state (see `InspectorAppProps.loadingStatus`), also while the engine starts. */
  loadingStatus?: InspectorAppProps['loadingStatus']
  /**
   * `none` presents only the projection (`initial.projection`) and its notices, with no Inspector shell, for a host
   * that shows one projection per editor tab (see `InspectorAppProps.chrome`).
   */
  chrome?: InspectorAppProps['chrome']
  /** A line above the projection in a bare view (see `InspectorAppProps.banner`), such as the viewer's header. */
  banner?: InspectorAppProps['banner']
  /** The viewer's pane beside the projection (see `InspectorAppProps.aside`): its pinned projections pane. */
  aside?: InspectorAppProps['aside']
  /**
   * How a saved comparison is checked as it loads (`loadArtifact`'s `comparisons`): `saved`, against its extractions
   * only, for a page whose comparison its maker verified and which holds no comparator, whose comparator sentence then
   * says the comparison was made with the page (`InspectorAppProps.comparisonMade`); omitted, rerun.
   */
  comparisons?: ArtifactComparisons
  /** Detail the selection in a docked panel (see `InspectorAppProps.detailsPanel`). */
  detailsPanel?: boolean
  /** What a one-revision view shows, at its toolbar's start (see `InspectorAppProps.toolbarStart`), such as the viewer's. */
  toolbarStart?: InspectorAppProps['toolbarStart']
  /** The stage's utility area in a bare view (see `InspectorAppProps.utilityArea`), such as the viewer's. */
  utilityArea?: InspectorAppProps['utilityArea']
  /** How long a dismissed notice stays dismissed (see `InspectorAppProps.noticeStorage`): `page` for an exported page. */
  noticeStorage?: InspectorAppProps['noticeStorage']
  /** `manual`: working-tree changes don't extract the shown pair again; the host refreshes (see `InspectorAppProps.refresh`). */
  refresh?: InspectorAppProps['refresh']
  /**
   * Extractions of `initial.projection` the host kept (`InspectorHandle.results`), by ref, presented as they are
   * instead of extracting those refs again: a webview that was dropped while hidden comes back as it was.
   */
  initialResults?: InspectorAppProps['initialResults']
  /** The revision whose definition applies to both sides (see `InspectorAppProps.definitionRevision`). */
  definitionRevision?: InspectorAppProps['definitionRevision']
}

/** The options of `startInspector`. */
export interface StartOptions extends InspectorViewOptions {
  host?: InspectorHost | undefined
  assets: StartAssets
  /** Receives the handle a host drives the Inspector with, once it is shown (`null` when it goes away). */
  onHandle?: ((handle: InspectorHandle | null) => void) | undefined
  /** Told why startup couldn't continue, besides the failure the mount shows. */
  onFailure?: (message: string) => void
}

/** What a started mount opens with: its engine, the built-in renderers, and how to keep the handle and stop work. */
export interface Started {
  engine: ProjectionEngine
  builtins: Promise<readonly RendererEntry[]>
  /** Why the built-in renderers failed to load, if they did. */
  rendererFailure: Promise<string | undefined>
  handleRef: (handle: InspectorHandle | null) => void
  /** Runs `stop` when the mount goes away. */
  onStop: (stop: () => void) => void
}

/** What `mountInspector` returns: the Inspector's handle once it has started, and `unmount` to remove it. */
export interface MountedInspector {
  /** The handle, once the Inspector has started and shows a repository or artifact. */
  handle: () => Promise<InspectorHandle>
  unmount: () => void
}

/** A started mount, which may start again (after following a view link in place). */
export interface StartedInspector extends MountedInspector {
  restart: () => void
}

/** `assets`' built-in renderers as a catalog result: a list is its renderers, and a rejection is a failure to retry. */
function loadCatalog(assets: StartAssets): Promise<RendererCatalogResult> {
  // Inside the chain, so a host's `renderers` that throws before it returns a promise fails like one that rejects.
  return Promise.resolve()
    .then(() => assets.renderers())
    .then(
      answer => ('failure' in answer || 'renderers' in answer ? answer : {renderers: answer}),
      (error: unknown) => ({failure: error instanceof Error ? error.message : String(error), retry: () => loadCatalog(assets)}),
    )
}

/** Root attributes the browser checks read: `data-projections-stage="failed"` when startup couldn't continue. */
function markFailed() {
  document.documentElement.dataset.projectionsStage = 'failed'
}

/** The full-viewport frame shown while starting, or when startup can't continue. */
export function StartupShell({children}: {children: ReactNode}) {
  const host = useHostTheme()
  const system = useColorMode()
  return (
    <ScopedRoot colorMode={host?.colorMode ?? system} className="pi">
      <div className="pj:flex pj:min-h-dvh pj:items-center pj:justify-center pj:bg-background pj:p-6 pj:text-foreground">
        <div className="pj:flex pj:w-full pj:max-w-lg pj:flex-col pj:gap-3">{children}</div>
      </div>
    </ScopedRoot>
  )
}

/** Applies the host theme's accent to the Inspector's lens color (focus, selection, playback). */
function applyAccent(element: HTMLElement, host: InspectorHost | undefined) {
  const update = () => {
    const accent = host?.theme?.get().accent
    if (accent && CSS.supports('color', accent)) {
      element.dataset.piAccent = ''
      element.style.setProperty('--pi-accent', accent)
    } else {
      delete element.dataset.piAccent
      element.style.removeProperty('--pi-accent')
    }
  }
  update()
  return host?.theme?.subscribe(update) ?? noop
}

/** What the Inspector shows besides the `options` it was mounted with: its engine, renderers and documents. */
export type InspectorShows = Omit<InspectorAppProps, keyof InspectorViewOptions | 'comparisonMade' | 'handleRef'>

/** The Inspector, as `options` mount it, showing `shows`. */
export function inspectorApp(options: InspectorViewOptions, started: Started, shows: InspectorShows): ReactNode {
  return (
    <InspectorApp
      {...shows}
      handleRef={started.handleRef}
      {...(options.projectionView ? {projectionView: options.projectionView} : {})}
      {...(options.loadingStatus ? {loadingStatus: options.loadingStatus} : {})}
      {...(options.chrome ? {chrome: options.chrome} : {})}
      {...(options.banner !== undefined ? {banner: options.banner} : {})}
      {...(options.aside !== undefined ? {aside: options.aside} : {})}
      {...(options.detailsPanel ? {detailsPanel: true} : {})}
      {...(options.comparisons === 'saved' ? {comparisonMade: 'with-page' as const} : {})}
      {...(options.toolbarStart !== undefined ? {toolbarStart: options.toolbarStart} : {})}
      {...(options.utilityArea ? {utilityArea: options.utilityArea} : {})}
      {...(options.noticeStorage ? {noticeStorage: options.noticeStorage} : {})}
      {...(options.refresh ? {refresh: options.refresh} : {})}
      {...(options.initialResults ? {initialResults: options.initialResults} : {})}
      {...(options.definitionRevision ? {definitionRevision: options.definitionRevision} : {})}
    />
  )
}

/** The loader of saved artifacts `options` ask for (their `comparisons`), with `load` and `engine`. */
export function artifactLoader(
  load: (json: string, options: {engine: ProjectionEngine; comparisons?: ArtifactComparisons}) => Promise<ArtifactDocument>,
  engine: ProjectionEngine,
  options: InspectorViewOptions,
): (json: string) => Promise<ArtifactDocument> {
  return json => load(json, {engine, ...(options.comparisons ? {comparisons: options.comparisons} : {})})
}

/**
 * Starts an Inspector in `element`: the host's accent and links, the engine and the built-in renderers, then what
 * `open` renders with them. While it starts it shows a loading state; if it can't continue, the failure and a retry.
 */
export function startInspector(
  element: HTMLElement,
  options: StartOptions,
  open: (started: Started) => Promise<ReactNode>,
): StartedInspector {
  const {host, assets} = options
  const root = createRoot(element)
  const render = (node: ReactNode) => root.render(<InspectorHostProvider host={host}>{node}</InspectorHostProvider>)
  let workerEngine: WorkerEngine | undefined
  let disposed = false
  const stops: (() => void)[] = [applyAccent(element, host)]
  let resolveHandle: (handle: InspectorHandle) => void
  const handled = new Promise<InspectorHandle>(resolve => {
    resolveHandle = resolve
  })
  const handleRef = (handle: InspectorHandle | null) => {
    if (handle) resolveHandle(handle)
    options.onHandle?.(handle)
  }
  // A host may open external links itself (an editor's browser); same-origin and non-web links are left alone.
  if (host?.openExternal) {
    const click = (event: MouseEvent) => {
      const anchor = event.target instanceof Element ? event.target.closest('a[href]') : null
      const url = anchor && externalUrl(anchor.getAttribute('href'), document.baseURI)
      if (!url) return
      event.preventDefault()
      host.openExternal?.(url)
    }
    element.addEventListener('click', click)
    stops.push(() => element.removeEventListener('click', click))
  }
  const pagehide = (event: PageTransitionEvent) => {
    if (!event.persisted) {
      disposed = true
      workerEngine?.dispose()
    }
  }
  addEventListener('pagehide', pagehide)
  stops.push(() => removeEventListener('pagehide', pagehide))

  async function start() {
    const Loading = options.loadingStatus ?? LoadingStatus
    render(
      <StartupShell>
        <Loading label="Starting the shared engine…" />
      </StartupShell>,
    )
    try {
      workerEngine?.dispose()
      workerEngine =
        'inDocument' in assets.engine ? {...(await assets.engine.inDocument()), dispose: noop} : await createWorkerEngine(assets.engine)
      if (disposed) {
        workerEngine.dispose()
        return
      }
      // A failure to load is kept apart from an empty catalog, so the views can say why no renderer presents.
      const renderers = loadCatalog(assets)
      const node = await open({
        engine: workerEngine,
        builtins: renderers.then(catalogRenderers),
        rendererFailure: renderers.then(result => ('failure' in result ? result.failure : undefined)),
        handleRef,
        onStop: stop => {
          stops.push(stop)
        },
      })
      render(node)
    } catch (failure) {
      workerEngine?.dispose()
      if (disposed) return
      markFailed()
      const message = failure instanceof Error ? failure.message : String(failure)
      options.onFailure?.(message)
      render(
        <StartupShell>
          <Alert variant="destructive" className="pi-error">
            <CircleAlert className="pj:h-4 pj:w-4" />
            <AlertDescription className="pj:break-words">Could not start the Inspector: {message}</AlertDescription>
          </Alert>
          <Button type="button" variant="outline" className="pj:self-start" onClick={() => void start()}>
            Retry startup
          </Button>
        </StartupShell>,
      )
    }
  }
  void start()
  return {
    handle: () => handled,
    restart: () => void start(),
    unmount() {
      disposed = true
      workerEngine?.dispose()
      for (const stop of stops.splice(0)) stop()
      root.unmount()
    },
  }
}
