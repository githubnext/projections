// The page of an HTML export (`projections show|compare --html FILE`): one file that opens from `file://` with no
// server and no network, and presents its document as the Inspector's chrome-free view does. The CLI writes this
// script, the Inspector's stylesheet and everything the view reads into the file (see `readExport`): the document,
// the engine's Worker and Wasm modules, and the renderer documents, gzipped (see `unpackExport`). Nothing is fetched: the transport answers from
// the file, Workers start from `data:` URLs (a `file://` page can't start a module Worker from a Blob URL), and
// renderer documents open as Blob documents in their sandboxed frames, with this page's nonce on their scripts.
import {loadRendererCatalog, mountInspector, relayRendererFrames, rendererDocumentHtml, type InspectorAssets} from '../mount.js'
import {InspectorRequestError, type InspectorTransport} from '../transport.js'
import {addBundledFonts} from '../fonts.js'
import {readExport, unpackExport, type ExportData} from './data.js'
import {httpNotFound} from '../constants.js'

/** The origin the page's transport names. It is never fetched: `.invalid` never resolves, and nothing here fetches. */
const origin = 'https://projections.invalid'
const customRenderers = `${origin}/custom-renderers/`

/** A module Worker's source as a `data:` URL. */
const moduleUrl = (source: string) => `data:text/javascript;charset=utf-8,${encodeURIComponent(source)}`

/** The runner, answered from the file: its document, and its custom renderer when it has one. */
export function exportTransport(data: ExportData): InspectorTransport {
  return {
    origin,
    request({path}) {
      const route = path.split('?')[0]
      if (route === '/api/document') return Promise.resolve({document: data.document})
      if (route === '/api/renderers') {
        return Promise.resolve({renderers: [], ...(data.custom === undefined ? {} : {customRendererBase: '/custom-renderers/'})})
      }
      return Promise.reject(new InspectorRequestError(`${route} is not part of an exported page`, httpNotFound))
    },
  }
}

/** The Inspector's assets, from the file. */
export function exportAssets(data: ExportData, nonce: string): InspectorAssets {
  const documents = new Map(Object.entries(data.renderers.documents))
  const inline: typeof fetch = input => {
    const url = new URL(input instanceof Request ? input.url : String(input))
    if (url.href === `${origin}/renderers/index.json`) {
      return Promise.resolve(new Response(JSON.stringify(data.renderers.catalog), {headers: {'content-type': 'application/json'}}))
    }
    return Promise.resolve(new Response('Not part of an exported page', {status: httpNotFound}))
  }
  return {
    engine: {
      workerUrl: moduleUrl(data.engine.worker),
      wasm: {module: data.engine.wasm},
      comparator: {module: data.engine.comparator},
    },
    // Custom comparators don't run here: the document's comparison is presented as it was computed.
    comparator: {workerUrl: moduleUrl('throw new Error("An exported page runs no comparator")'), rulesInterpreterUrl: 'data:,'},
    async renderers() {
      const entries = await loadRendererCatalog({base: `${origin}/renderers/`, fetch: inline})
      return entries.flatMap(entry => {
        const source = documents.get(entry.name)
        if (source === undefined) return []
        const html = rendererDocumentHtml(source, nonce)
        return [{...entry, url: URL.createObjectURL(new Blob([html], {type: 'text/html'})), document: () => Promise.resolve(html)}]
      })
    },
  }
}

/** Mounts the exported view into `element`, from the data the CLI wrote into the page. */
export function mountExport(element: HTMLElement, data: ExportData, nonce: string): void {
  if (data.custom !== undefined) {
    const url = URL.createObjectURL(new Blob([rendererDocumentHtml(data.custom, nonce)], {type: 'text/html'}))
    relayRendererFrames(customRenderers, () => Promise.resolve(url))
  }
  mountInspector(element, {transport: exportTransport(data), assets: exportAssets(data, nonce), chrome: 'none'})
}

const root = typeof document === 'undefined' ? null : document.getElementById('root')
if (root) {
  addBundledFonts(document)
  // A module script has no `currentScript`; the page's scripts all carry its nonce.
  const nonce = document.querySelector<HTMLScriptElement>('script[nonce]')?.nonce ?? ''
  Promise.resolve()
    .then(() => unpackExport(readExport(document)))
    .then(data => mountExport(root, data, nonce))
    .catch((error: unknown) => {
      root.textContent = error instanceof Error ? error.message : String(error)
    })
}
