// What the CLI writes into an exported page (`projections show|compare --html FILE`), as one JSON script element:
// `<script type="application/json" id="projections-export">`. Its `<` are escaped, so no text in it ends the element.
import type {ComparisonDocument, ExtractionDocument} from '@githubnext/projections-schemas'

export interface ExportData {
  format: 'projections.html-export'
  version: 0
  /** The extraction or comparison the page presents. */
  document: ExtractionDocument | ComparisonDocument
  /** The engine's Worker as one module's source, and its Wasm modules in base64. */
  engine: {worker: string; wasm: string; comparator: string}
  /** The built-in renderers the page offers: their catalog (`renderers/index.json`) and each one's document, by name. */
  renderers: {catalog: unknown; documents: Record<string, string>}
  /** The document's custom renderer's document, when it draws with one the CLI could serve. */
  custom?: string
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** The export data in `document`'s `#projections-export` element, or an error saying what is wrong with it. */
export function readExport(document: Document): ExportData {
  const text = document.getElementById('projections-export')?.textContent
  if (!text) throw new Error('The exported page holds no projection')
  return parseExport(JSON.parse(text))
}

const strings = (record: unknown) => isRecord(record) && Object.values(record).every(item => typeof item === 'string')

/** Whether `value` has the shape of the export data. */
function isExport(value: unknown): value is ExportData {
  return (
    isRecord(value) &&
    value.format === 'projections.html-export' &&
    value.version === 0 &&
    isRecord(value.document) &&
    strings(value.engine) &&
    isRecord(value.renderers) &&
    strings(value.renderers.documents) &&
    (value.custom === undefined || typeof value.custom === 'string')
  )
}

/** Checks the shape of the export data. */
export function parseExport(value: unknown): ExportData {
  if (!isExport(value)) {
    throw new Error('The exported page holds no projection it can read; export it again with this version of Projections')
  }
  return value
}
