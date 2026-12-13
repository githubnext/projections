// A queue of buckets by size (`identicalChangeGroups`): the largest first, then by key, each read in logarithmic time.
import {byCodeUnits} from './delta.js'

/** A bucket's place in the queue: its size when queued and its key. */
export interface Queued {
  size: number
  key: string
}

/** Whether `a` comes before `b`: larger first, then by key. */
const before = (a: Queued, b: Queued) => a.size > b.size || (a.size === b.size && byCodeUnits(a.key, b.key) < 0)

/** A binary heap of queued buckets, the one that comes first on top. */
export class BucketQueue {
  private readonly items: Queued[] = []

  push(item: Queued): void {
    const {items} = this
    items.push(item)
    for (let index = items.length - 1; index > 0;) {
      const parent = (index - 1) >> 1
      const [child, above] = [items[index], items[parent]]
      if (!child || !above || !before(child, above)) break
      items[index] = above
      items[parent] = child
      index = parent
    }
  }

  pop(): Queued | undefined {
    const {items} = this
    const top = items[0]
    const last = items.pop()
    if (!top || !last || !items.length) return top
    items[0] = last
    for (let index = 0; ;) {
      const [left, right] = [2 * index + 1, 2 * index + 2]
      let first = index
      for (const child of [left, right]) {
        const [candidate, current] = [items[child], items[first]]
        if (candidate && current && before(candidate, current)) first = child
      }
      if (first === index) return top
      const [moved, swapped] = [items[index], items[first]]
      if (!moved || !swapped) return top
      items[index] = swapped
      items[first] = moved
      index = first
    }
  }
}
