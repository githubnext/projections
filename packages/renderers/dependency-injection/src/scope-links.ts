// Each arrow's record as a scope switch moves the picture: the cards it joined in the old layout, and the record drawn
// with the course it is drawn on.
import type {DiLinkFrame} from './transition.js'

/** The cards an arrow joins, by its key. */
type Ends = ReadonlyMap<string, {from: string; to: string}>

/**
 * An arrow's records across a switch from the old layout's links (`was`) to the new one's (`now`), whose ends the new
 * layout gives (`ends`): its old ends (`oldEnds`, from its own record, since a fold swapped for its member keeps the
 * arrow's key), whether it joins the same cards in both (`sameEnds`), and the links to draw (`drawn`): each arrow's new
 * record, or its old one while it is drawn on its old course (`onOldCourse`), and those only the old layout draws that
 * are still drawn (`kept`).
 */
export function linkRecords(was: readonly DiLinkFrame[], now: readonly DiLinkFrame[], ends: Ends) {
  const old = new Map(was.map(link => [link.key, link]))
  const oldEnds = (key: string) => {
    const link = old.get(key)
    return link ? {from: link.fromId, to: link.toId} : ends.get(key)
  }
  const sameEnds = (key: string, joined: {from: string; to: string}) => {
    const then = oldEnds(key)
    return then?.from === joined.from && then.to === joined.to
  }
  const newKeys = new Set(now.map(link => link.key))
  const drawn = (onOldCourse: ReadonlySet<string>, kept: (key: string) => boolean): DiLinkFrame[] => [
    ...now.map(link => (onOldCourse.has(link.key) ? (old.get(link.key) ?? link) : link)),
    ...was.filter(link => !newKeys.has(link.key) && kept(link.key)),
  ]
  return {oldEnds, sameEnds, drawn}
}
