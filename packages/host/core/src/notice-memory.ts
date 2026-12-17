// Which notices a person dismissed, by kind, so a dismissal outlasts the notice's exact words: a run on another commit
// says the same thing with another hash, count or file, and stays dismissed.
import {useCallback, useMemo, useSyncExternalStore} from 'react'
import {noticeKindLength, rememberedNoticeKinds} from './constants.js'

/**
 * The bands the default view draws notices in, above the stage: the attribution lead (`viewAttributionLead`), the
 * renderer's notice (`rendererNotice`) and the informational notices.
 */
export type NoticeBand = 'attribution' | 'renderer' | 'notices'

/** Inline code and quoted names, which may hold anything, a colon included: taken out before a notice is read. */
const quoted: readonly (readonly [RegExp, string])[] = [
  [/\x60[^\x60]*\x60/gu, '\x60…\x60'],
  [/"[^"]*"/gu, '"…"'],
]

/**
 * What else varies between notices of one kind, each with what stands in for it: paths, file names, commit hashes and
 * digests, then numbers. In this order, so a path's digits go with the path.
 */
const varying: readonly (readonly [RegExp, string])[] = [
  [/\S*[/\\]\S*/gu, '…'],
  [/[\w-]+(?:\.[A-Za-z]\w*)+/gu, '…'],
  [/\b(?:sha256:)?[0-9a-f]{7,}…?/giu, '…'],
  [/\d+(?:[.,]\d+)*/gu, '#'],
]

/** Where a notice that opens with what it is about says it, before a colon: "Compared saved extractions: …". */
const opening = ': '

const replaced = (text: string, patterns: readonly (readonly [RegExp, string])[]) =>
  patterns.reduce((said, [pattern, stand]) => said.replace(pattern, stand), text)

/**
 * A notice's kind: its band and its words, with what varies between runs taken out. A notice that opens with what it
 * is about, then a colon, is known by that opening alone ("Compared saved extractions: before is …", whatever the
 * files are called); in any other, inline code, quoted names, paths, file names, hashes and numbers are taken out.
 * "The custom renderer `a/dist` is not available here." and the same about `b/dist` are one kind, and dismissing one
 * dismisses the other.
 */
export function noticeKind(band: NoticeBand, text: string): string {
  const unquoted = replaced(text.trim(), quoted)
  const colon = unquoted.indexOf(opening)
  const words = replaced(colon > 0 ? unquoted.slice(0, colon) : unquoted, varying)
  return `${band}:${words}`.slice(0, noticeKindLength)
}

/** A notice the default view shows, and the band it shows in. */
export interface ViewNotice {
  band: NoticeBand
  text: string
}

/**
 * Where a view's notices show: above the stage (`shown`), unless their kind was dismissed, when they show in About this
 * projection instead (`dismissed`), in the order the bands had them.
 */
export function shelveNotices(
  notices: readonly ViewNotice[],
  dismissed: ReadonlySet<string>,
): {shown: ViewNotice[]; dismissed: ViewNotice[]} {
  const isDismissed = (notice: ViewNotice) => dismissed.has(noticeKind(notice.band, notice.text))
  return {shown: notices.filter(notice => !isDismissed(notice)), dismissed: notices.filter(isDismissed)}
}

/**
 * Where dismissed notices are remembered (`ProjectionViewProps.noticeMemory`): under `key` (a surface's projection),
 * in `localStorage` (`local`), so a dismissal outlasts the page, or only while the page is open (`page`).
 */
export interface NoticeMemory {
  key: string
  storage: 'local' | 'page'
}

const storageKey = (key: string) => `projections:dismissed-notices:${key}`
const none: readonly string[] = []
/** What each key holds while the page is open: read from storage once, then kept here, so every view of it agrees. */
const remembered = new Map<string, readonly string[]>()
const listeners = new Set<() => void>()

const isKinds = (value: unknown): value is string[] => Array.isArray(value) && value.every(item => typeof item === 'string')

/** What storage holds under `key`, or that it can't be read (a sandboxed frame), which a page then does without. */
type Stored = {readable: true; kinds: readonly string[]} | {readable: false}

function storedKinds(key: string): Stored {
  try {
    const text = (globalThis.localStorage as Storage | undefined)?.getItem(storageKey(key))
    const value: unknown = text ? JSON.parse(text) : undefined
    return {readable: true, kinds: isKinds(value) ? value.slice(-rememberedNoticeKinds) : none}
  } catch {
    return {readable: false}
  }
}

const stored = (key: string): readonly string[] => {
  const read = storedKinds(key)
  return read.readable ? read.kinds : none
}
/** Kinds dismissed on this page that storage refused to keep, by key: kept beside what storage holds. */
const unsaved = new Map<string, readonly string[]>()

/** The kinds dismissed under `memory`, the same array until they change. */
function dismissedKinds({key, storage}: NoticeMemory): readonly string[] {
  const id = `${storage}:${key}`
  let kinds = remembered.get(id)
  if (!kinds) {
    kinds = storage === 'local' ? stored(key) : none
    remembered.set(id, kinds)
  }
  return kinds
}

/**
 * What a new dismissal adds to: what storage holds when it can be read, which other tabs may have added to since this
 * page read it, with what this page dismissed but couldn't save; else what this page remembers.
 */
function remembering(memory: NoticeMemory): readonly string[] {
  const saved: Stored = memory.storage === 'local' ? storedKinds(memory.key) : {readable: false}
  if (!saved.readable) return dismissedKinds(memory)
  const local = unsaved.get(memory.key) ?? none
  return [...saved.kinds.filter(kind => !local.includes(kind)), ...local]
}

/** Remembers `kinds` as dismissed under `memory`, the latest `rememberedNoticeKinds`, and tells every view. */
export function dismissNoticeKinds(memory: NoticeMemory, kinds: readonly string[]): void {
  const after = [...remembering(memory).filter(kind => !kinds.includes(kind)), ...kinds].slice(-rememberedNoticeKinds)
  remembered.set(`${memory.storage}:${memory.key}`, after)
  if (memory.storage === 'local') {
    try {
      globalThis.localStorage.setItem(storageKey(memory.key), JSON.stringify(after))
      unsaved.delete(memory.key)
    } catch {
      // Kept for this page only.
      unsaved.set(memory.key, after)
    }
  }
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

/**
 * The notice kinds (`noticeKind`) dismissed under `memory`, following every view's dismissals, and how to dismiss
 * more.
 */
export function useDismissedNotices(memory: NoticeMemory): {dismissed: ReadonlySet<string>; dismiss: (kinds: readonly string[]) => void} {
  const {key, storage} = memory
  const read = useCallback(() => dismissedKinds({key, storage}), [key, storage])
  const kinds = useSyncExternalStore(subscribe, read, read)
  const dismissed = useMemo(() => new Set(kinds), [kinds])
  const dismiss = useCallback((more: readonly string[]) => dismissNoticeKinds({key, storage}, more), [key, storage])
  return {dismissed, dismiss}
}
