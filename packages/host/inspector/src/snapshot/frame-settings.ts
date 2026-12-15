/**
 * How the image frames what it shows: `card` (the default), one rounded card with a hairline border holding the
 * stage, the legend and the summary bar divided by hairlines, on no background; `none`, the stage alone, edge to
 * edge; `page`, the Inspector's look: the stage edge to edge, then the legend and the summary bar as bands below it
 * (sweep thumbnails).
 */
export type SnapshotFrame = 'card' | 'none' | 'page'

export interface SnapshotFrameSettings {
  frame: SnapshotFrame
  /** A card frame's corners in this colour (`#rgb` or `#rrggbb`) instead of transparent. */
  matte?: string
  /**
   * A card frame hugs the renderer's content: one frame's stage takes the height the renderer asks for, at most the
   * page's, so a short table leaves no empty stage above the summary bar (what `--png` captures, cropped to the card).
   */
  hug?: boolean
  /**
   * A hugging card (or bare stage, with `none`) fills the page's height instead of ending where its content does, its
   * stage taking what the legend and the summary bar leave: `--height`'s exact height. The page still marks what the
   * content asks for, so a capture can tell when the box cuts it off.
   */
  fill?: boolean
  /**
   * The room, CSS px, around a card frame inside the page: 1 by default, more for a page captured smaller, so the
   * image keeps a whole pixel around the card's anti-aliased edge.
   */
  room?: number
  /**
   * The least height, CSS px, a hugging card's stage takes, whatever its renderer asks for: `--png` gives the stage the
   * content's own height when the renderer asked for less than it draws, cutting it off at the top or bottom.
   */
  tall?: number
}

/** Reads `frame`, `matte`, `hug`, `fill` and `tall` from the snapshot page's query, rejecting anything unexpected. */
export function snapshotFrameSettings(query: URLSearchParams): SnapshotFrameSettings {
  const frame = query.get('frame') ?? 'card'
  if (frame !== 'card' && frame !== 'none' && frame !== 'page') throw new Error(`Unknown snapshot frame ${frame}`)
  const hug = query.get('hug') === '1'
  if (hug && frame === 'page') throw new Error('Only the card and bare frames hug their content')
  const fill = query.get('fill') === '1'
  if (fill && !hug) throw new Error('Only a hugging frame fills the page height')
  const tallText = query.get('tall') ?? undefined
  const tall = tallText === undefined ? undefined : Number(tallText)
  if (tall !== undefined && !(Number.isInteger(tall) && tall > 0)) {
    throw new Error('The snapshot stage height must be a positive whole number')
  }
  if (tall !== undefined && !hug) throw new Error('Only a hugging card takes a stage height')
  const roomText = query.get('room') ?? undefined
  const room = roomText === undefined ? undefined : Number(roomText)
  if (room !== undefined && !(Number.isInteger(room) && room > 0)) throw new Error('The snapshot room must be a positive whole number')
  const hugging = {
    ...(hug ? {hug} : {}),
    ...(fill ? {fill} : {}),
    ...(tall === undefined ? {} : {tall}),
    ...(room === undefined ? {} : {room}),
  }
  const matte = query.get('matte') ?? undefined
  if (matte === undefined) return {frame, ...hugging}
  if (!/^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/iu.test(matte)) throw new Error('The snapshot matte must be #rgb or #rrggbb')
  if (frame !== 'card') throw new Error('The snapshot matte fills the corners of the card frame')
  return {frame, matte, ...hugging}
}
