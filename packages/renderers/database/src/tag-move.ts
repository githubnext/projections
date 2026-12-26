// The tags under a schema's cards while it moves between two frames (a change of scope): each slot moves from where
// the old frame drew it to where the new frame's wrap places it, and a tag only the old frame drew fades out in its own.
import {useLayoutEffect, useMemo, useRef, useState} from 'react'
import type {SchemaFrame} from './frame.js'
import {movedTags, type TagLayout} from './tag-wrap.js'

/**
 * Where `frame`'s tags sit: `wrapped`, the wrap of the tags it shows, or, while it moves (`SchemaFrame.tagMove`), each
 * slot `mix` of the way from where the frame it moves from was drawn. Each layout drawn is kept by its frame, so a move
 * starts from the one its old frame drew, even after a frame of the new scope has committed, unmoved, before the move
 * began; and each move, by the frame it starts from, starts afresh, however alike its tags are to the last one's.
 */
export function useTagMove(frame: SchemaFrame, wrapped: TagLayout | undefined): TagLayout | undefined {
  const origin = frame.tagMove?.origin
  const drawnLayouts = useRef(new WeakMap<SchemaFrame, TagLayout>())
  const [start, setStart] = useState<{origin: SchemaFrame; layout: TagLayout | undefined}>()
  const was = origin !== undefined && origin === start?.origin ? start.layout : undefined
  const mix = frame.tagMove?.mix ?? 1
  const layout = useMemo(() => (was ? movedTags(was, wrapped ?? was, mix) : wrapped), [was, wrapped, mix])
  useLayoutEffect(() => {
    if (origin === start?.origin) return
    setStart(origin === undefined ? undefined : {origin, layout: drawnLayouts.current.get(origin)})
  }, [origin, start])
  useLayoutEffect(() => {
    if (layout) drawnLayouts.current.set(frame, layout)
  })
  return layout
}
