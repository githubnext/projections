// What the CLI writes into an exported page (`projections show|compare --html FILE`), as one JSON script element:
// `<script type="application/json" id="projections-export">`. Its `<` are escaped, so no text in it ends the element.
// The document, the engine's Worker and Wasm modules and the renderer documents are gzipped, in base64 (`Packed`), which
// `unpackExport` inflates in the browser.
import type {ComparisonDocument, ExtractionDocument} from '@githubnext/projections-schemas'

/** Bytes gzipped, in base64. */
type Packed = string

/** The page's data as the file holds it. */
export interface ExportFile {
  format: 'projections.html-export'
  version: 0
  /** The extraction or comparison the page presents, as JSON. */
  document: Packed
  /** The engine's Worker as one module's source, and its Wasm modules. */
  engine: {worker: Packed; wasm: Packed; comparator: Packed}
  /** The built-in renderers the page offers: their catalog (`renderers/index.json`) and each one's document, by name. */
  renderers: {catalog: unknown; documents: Record<string, Packed>}
  /** The document's custom renderer's document, when it draws with one the CLI could serve. */
  custom?: Packed
}

/** The page's data, inflated. */
export interface ExportData {
  document: ExtractionDocument | ComparisonDocument
  engine: {worker: string; wasm: Uint8Array<ArrayBuffer>; comparator: Uint8Array<ArrayBuffer>}
  renderers: {catalog: unknown; documents: Record<string, string>}
  custom?: string
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)
const strings = (record: unknown) => isRecord(record) && Object.values(record).every(item => typeof item === 'string')

/** Whether `value` has the shape of the export data. */
function isExport(value: unknown): value is ExportFile {
  return (
    isRecord(value) &&
    value.format === 'projections.html-export' &&
    value.version === 0 &&
    typeof value.document === 'string' &&
    strings(value.engine) &&
    isRecord(value.renderers) &&
    strings(value.renderers.documents) &&
    (value.custom === undefined || typeof value.custom === 'string')
  )
}

/**
 * Whether `value` is an extraction or comparison document by its format. The CLI wrote a document it validated; the
 * Inspector validates it again with the Engine as it presents it.
 */
function isDocument(value: unknown): value is ExtractionDocument | ComparisonDocument {
  return isRecord(value) && (value.format === 'projections.extraction' || value.format === 'projections.comparison')
}

const unreadable = 'The exported page holds no projection it can read; export it again with this version of Projections'

/** Checks the shape of the export data. */
export function parseExport(value: unknown): ExportFile {
  if (!isExport(value)) throw new Error(unreadable)
  return value
}

/** The export data in `document`'s `#projections-export` element, or an error saying what is wrong with it. */
export function readExport(document: Document): ExportFile {
  const text = document.getElementById('projections-export')?.textContent
  if (!text) throw new Error('The exported page holds no projection')
  return parseExport(JSON.parse(text))
}

/** The bytes `packed` holds, inflated. */
async function inflate(packed: Packed): Promise<Uint8Array<ArrayBuffer>> {
  const bytes = Uint8Array.from(atob(packed), character => character.charCodeAt(0))
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))
  return new Uint8Array(await new Response(stream).arrayBuffer())
}

const text = async (packed: Packed) => new TextDecoder().decode(await inflate(packed))

/** The file's data, inflated. */
export async function unpackExport(file: ExportFile): Promise<ExportData> {
  const [document, worker, wasm, comparator, custom, documents] = await Promise.all([
    text(file.document),
    text(file.engine.worker),
    inflate(file.engine.wasm),
    inflate(file.engine.comparator),
    file.custom === undefined ? undefined : text(file.custom),
    Promise.all(Object.entries(file.renderers.documents).map(async ([name, packed]) => [name, await text(packed)] as const)),
  ])
  const parsed: unknown = JSON.parse(document)
  if (!isDocument(parsed)) throw new Error(unreadable)
  return {
    document: parsed,
    engine: {worker, wasm, comparator},
    renderers: {catalog: file.renderers.catalog, documents: Object.fromEntries(documents)},
    ...(custom === undefined ? {} : {custom}),
  }
}
