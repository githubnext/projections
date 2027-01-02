// What the probe measures of the links a renderer routes between cards (`routes`).

/** The links a renderer routes between cards (`data-projections-route`): how many, and those that cross cards. */
export interface RouteMeasurement {
  /** How many routed links the renderer marks. */
  count: number
  /** Each link drawn across cards because no route around them exists, with the IDs of the cards it crosses. */
  crossing: {id: string; crosses: string[]}[]
  /** Each link that crowds its arrowhead or a boundary round cards (see `RouteCraft`). */
  craft?: RouteCraft[]
  /** Each link whose path isn't straight runs across or along the page joined by standard quarter turns (see `RouteShape`). */
  shape?: RouteShape[]
}

/**
 * How a routed link's path breaks the kit's shape (`link-shape`), in its drawing units: only what it breaks is set.
 */
export interface RouteShape {
  /** The link: its `data-entity-id`, or its `data-edge-key`. */
  id: string
  /** Whether it declares it is drawn square (`data-projections-route-shape="square"`): then `link-shape` fails, not advises. */
  square?: boolean
  /** The length of each straight run that is neither horizontal nor vertical. */
  diagonal?: number[]
  /** Each curve that isn't a quarter circle square to the page: how far it turns and its radius. */
  curves?: {degrees: number; radius: number}[]
  /** Each quarter turn's radius that is neither the standard one nor a smaller one using up a short leg. */
  radii?: number[]
  /**
   * Each S that shifts sideways by less than two standard turns with bends and a slant, but stretches further along
   * than a brief S may (two standard turns), slants longer, or bends wider: how far it shifts, reaches and slants.
   */
  swoops?: {shift: number; extent: number; slant: number}[]
  /** How many corners are drawn without a turn: two straight runs meeting at an angle. */
  kinks?: number
}

/**
 * How a routed link meets the boundaries round cards (`data-projections-surface="group"`) and the room behind its
 * arrowhead, where it falls short; lengths in its drawing units. Only what it falls short on is set.
 */
export interface RouteCraft {
  /** The link: its `data-entity-id`, or its `data-edge-key`. */
  id: string
  /** The straight run of shaft behind its arrowhead, when shorter than the least: it bends right behind the head. */
  approach?: number
  /** Boundaries whose outline it crosses right behind its arrowhead, leaving the head no room inside. */
  crowded?: string[]
  /** Boundaries whose outline it runs along, and for how long. */
  along?: {boundary: string; length: number}[]
  /** Boundaries whose outline it crosses at a corner. */
  corners?: string[]
  /** Boundaries whose heading (text the boundary draws of its own) it crosses. */
  headings?: string[]
  /** Boundaries it passes through that hold neither of its ends. */
  through?: string[]
}
