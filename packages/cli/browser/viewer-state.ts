// What the viewer's control API answers, as viewer.spec.ts reads it, checked where it arrives: a malformed record fails
// there, not as a TypeError where a test reads it. Replies hold token-bearing viewer URLs, so a failed check never
// quotes them (see `checked`).
import {isRecord} from './support.js'

/** A view's or a page's selection and mode. */
interface Selection {
  selection?: string | null
  mode?: string | null
}

/** A viewer's state, as the control API reports it and these tests read it. */
export interface ViewerState {
  pages: number
  views: Selection[]
  page?:
    | (Selection & {
        view?: {status?: string | null} | null
        theme?: {seeded?: boolean | null; ignored?: string | null} | null
        /** The page's summary: these tests read whether it names a projection, not what it says about it. */
        summary?: {projection?: unknown; failures?: unknown[] | null} | null
      })
    | null
  state: {mode?: string | null; projection?: string | null; chosenBy?: string | null}
}

/** The `current_view` tool's result. */
export interface CurrentView {
  content: [{text: string}]
  structuredContent: {mode?: string | null; pages?: number | null}
}

const optional = (value: unknown, matches: (value: unknown) => boolean) => value === undefined || value === null || matches(value)
const isString = (value: unknown) => typeof value === 'string'
const isCount = (value: unknown) => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0
const optionalString = (value: unknown) => optional(value, isString)
const optionalRecord = (value: unknown, matches: (record: Record<string, unknown>) => boolean) =>
  optional(value, record => isRecord(record) && matches(record))
const hasSelection = (value: Record<string, unknown>) => optionalString(value.selection) && optionalString(value.mode)
const isPage = (value: Record<string, unknown>) =>
  hasSelection(value) &&
  optionalRecord(value.view, view => optionalString(view.status)) &&
  optionalRecord(value.theme, theme => optional(theme.seeded, seeded => typeof seeded === 'boolean') && optionalString(theme.ignored)) &&
  optionalRecord(value.summary, summary => optional(summary.failures, Array.isArray))

export const isViewerState = (value: unknown): value is ViewerState =>
  isRecord(value) &&
  isCount(value.pages) &&
  Array.isArray(value.views) &&
  value.views.every(view => isRecord(view) && hasSelection(view)) &&
  optionalRecord(value.page, isPage) &&
  isRecord(value.state) &&
  optionalString(value.state.mode) &&
  optionalString(value.state.projection) &&
  optionalString(value.state.chosenBy)

export const isCurrentView = (value: unknown): value is CurrentView =>
  isRecord(value) &&
  Array.isArray(value.content) &&
  value.content.length === 1 &&
  isRecord(value.content[0]) &&
  typeof value.content[0].text === 'string' &&
  isRecord(value.structuredContent) &&
  optionalString(value.structuredContent.mode) &&
  optional(value.structuredContent.pages, isCount)
