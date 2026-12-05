/** Most layouts a stage keeps: a check run's pictures, a few per scenario, with room to spare. */
const limit = 64

/**
 * The layouts a stage's check runs share across the frames they load (see `SharedLayouts`): each picture is laid out in
 * the first frame that shows it, and every later frame takes it from here. The least recently used go first.
 */
export class LayoutStore {
  private readonly layouts = new Map<string, unknown>()
  /** How many layouts frames gave to keep, and how many times a frame took one instead of laying out. */
  readonly counts = {kept: 0, reused: 0}

  get(key: string): unknown {
    const layout = this.layouts.get(key)
    if (layout === undefined) return undefined
    this.layouts.delete(key)
    this.layouts.set(key, layout)
    this.counts.reused++
    return layout
  }

  set(key: string, layout: unknown): void {
    if (layout === undefined) return
    this.layouts.delete(key)
    this.layouts.set(key, layout)
    this.counts.kept++
    if (this.layouts.size > limit) this.layouts.delete(this.layouts.keys().next().value!)
  }
}
