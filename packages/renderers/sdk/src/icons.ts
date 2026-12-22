import {
  Activity,
  AppWindow,
  ArrowLeftRight,
  Binary,
  Bot,
  CircleMinus,
  CirclePlus,
  CircleQuestionMark,
  CircleX,
  Code,
  Container,
  Database,
  Ellipsis,
  Equal,
  Eye,
  EyeOff,
  File,
  Globe,
  Info,
  KeyRound,
  Layers,
  Maximize2,
  Minimize2,
  Package,
  PanelTop,
  Plug,
  Puzzle,
  RadioTower,
  Settings,
  Sparkle,
  Server,
  Shield,
  ShieldCheck,
  ShieldOff,
  SquareTerminal,
  Table,
  Terminal,
  TriangleAlert,
  Workflow,
  type IconNode,
} from 'lucide'
import {partIconSvgs} from './part-icons.generated.js'
import {
  iconTokenLength,
  badgeStrokeWidth,
  arrowRight,
  badgeBox,
  bareIconMaskPosition,
  bareIconMaskSize,
  bareStraightStrokeWidth,
  badgeDiscRadius,
  hexRadix,
  outlineIconStrokeWidth,
  upwardTurns,
  viewBoxPrecision,
} from './constants.js'
export {iconTokenLength} from './constants.js'

/**
 * The icon vocabulary: semantic names a renderer asks for, never a specific
 * glyph. Each is a theme token, `icon-<name>`, whose value is a CSS image
 * (an SVG data URL) that renderers draw as a mask in `currentColor`, so its
 * shape comes from the host and its color from the text beside it. An icon
 * never carries meaning alone: it always accompanies its word.
 *
 * - Changes: `added`, `removed`, `modified`, `renamed`, `moved`.
 * - Severity: `warning`, `error`, `breaking`, `info`, `unknown`.
 * - Compatibility and versions: `additive`, `compatible`, `upgraded`,
 *   `downgraded`, `changed` (changed either way).
 * - Policy and coverage: `enforced`, `unenforced`, `include`, `exclude`,
 *   `visible`, `hidden`, `expand`, `collapse`, `rescoped` (a scope changed
 *   either way), `settings`, `agent`.
 * - Planned actions: `replace`, `redeploy`, `import`, `read`, `blocked`.
 * - Marks, plain answers in a table's cells and its legend: `check` (yes: present, offered or passed), `search` (found
 *   by searching, such as a tool an agent finds through tool search) and `x` (no: absent or not offered).
 * - Volatile data: `varied`, a volatile value (one an extraction declares may
 *   vary between runs) that changed beyond its tolerance. Neutral, never a
 *   change kind: draw it in the text color beside the change's own status.
 *   `generated`, a value an extractor generated from a recorded basis (a
 *   summary a language model wrote, say): the quiet mark beside every
 *   generated field's name. Neutral, never a change kind.
 * - Subjects (`subjectIconNames`), what kind of thing a section holds or a
 *   card is, beside a section's title or a card's kind word, never instead of
 *   it: `host` (a service, app or server, or the nodes a system runs on),
 *   `policy`, `workload` (a container, image or workload), `credential` (a
 *   secret, key or token), `process`, `file`, `network`, `module` (a module,
 *   library or loadable extension, such as a kernel module), `bytecode` (a
 *   loaded program, such as BPF), `namespace` (an isolation boundary or
 *   mount), `application` (user-space programs), `route` (an HTTP route or
 *   endpoint), `command` (a CLI command or script), `package` (a dependency,
 *   crate or gem), `table` (a database table), `schema` (a database or
 *   store), `event` (an event, message or topic), `job` (a CI job or pipeline
 *   step), `symbol` (a function, type or other API member), `page` (a UI page
 *   or view), `plugin` (a plugin or adapter), `setting` (a config key or
 *   flag; the same gear as `settings`, the note) and `other`.
 * - Projection parts: `extractor`, `comparator`, `renderer`, and a
 *   projection's structural `rules`. Their own drawings, not Lucide's: a dot
 *   is the extraction, the same size in all four; strokes converge on it
 *   (extract), two dots sit either side of a dashed divider (compare),
 *   strokes leave it (render), and three arcs ring it (the rules judge it).
 *
 * The change kinds, the version changes, the planned actions, `breaking` and
 * the marks are drawn by Projections in three variants (`iconVariants`,
 * `variantIconNames`): filled (a badge, by default), outline (in a ring) and
 * bare (the glyph alone).
 */
export const iconNames = [
  'added',
  'removed',
  'modified',
  'renamed',
  'moved',
  'warning',
  'error',
  'breaking',
  'info',
  'unknown',
  'additive',
  'compatible',
  'upgraded',
  'downgraded',
  'changed',
  'enforced',
  'unenforced',
  'include',
  'exclude',
  'visible',
  'hidden',
  'expand',
  'collapse',
  'rescoped',
  'settings',
  'agent',
  'replace',
  'redeploy',
  'import',
  'read',
  'blocked',
  'check',
  'search',
  'x',
  'varied',
  'generated',
  'host',
  'policy',
  'workload',
  'credential',
  'process',
  'file',
  'network',
  'module',
  'bytecode',
  'namespace',
  'application',
  'route',
  'command',
  'package',
  'table',
  'schema',
  'event',
  'job',
  'symbol',
  'page',
  'plugin',
  'setting',
  'other',
  'extractor',
  'comparator',
  'renderer',
  'rules',
] as const

/** A name in the icon vocabulary (`iconNames`); validate untrusted input with `isIconName`. */
export type IconName = (typeof iconNames)[number]
/** The theme token that holds an icon's image, `icon-<name>` (`iconToken`). */
export type IconTokenName = `icon-${IconName}`

/**
 * The subjects (see `iconNames`): what kind of thing a section holds or a card is. Only these may lead a section's title
 * or a card's kind word, and only these (and the kit's own card icons) may an extraction's data name for a graph card.
 */
export const subjectIconNames = [
  'host',
  'policy',
  'workload',
  'credential',
  'process',
  'file',
  'network',
  'module',
  'bytecode',
  'namespace',
  'application',
  'route',
  'command',
  'package',
  'table',
  'schema',
  'event',
  'job',
  'symbol',
  'page',
  'plugin',
  'setting',
  'other',
] as const satisfies readonly IconName[]

/** A subject icon's name (`subjectIconNames`): what kind of thing a section holds or a card is. */
export type SubjectIconName = (typeof subjectIconNames)[number]

/** Whether a value names a subject icon (`subjectIconNames`). */
export function isSubjectIconName(value: unknown): value is SubjectIconName {
  return typeof value === 'string' && (subjectIconNames as readonly string[]).includes(value)
}

/** The theme token that holds an icon's image. */
export function iconToken(name: IconName): IconTokenName {
  return `icon-${name}`
}

/** Whether a value is in the icon vocabulary. */
export function isIconName(value: unknown): value is IconName {
  return typeof value === 'string' && (iconNames as readonly string[]).includes(value)
}

/**
 * Whether a token value is a valid icon image: `none`, or a `url("data:image/svg+xml,…")`
 * whose data is percent-encoded, so it needs no quoting and can't close the `url()`.
 */
export function isIconValue(value: string): boolean {
  return value === 'none' || (value.length <= iconTokenLength && /^url\("data:image\/svg\+xml,[\w%.~!$&'*+,;=:@/?-]*"\)$/u.test(value))
}

/** An SVG document as a CSS image value, for an icon token. */
export function svgIconValue(svg: string): string {
  return `url("data:image/svg+xml,${encodeURIComponent(svg).replaceAll(/[()]/gu, character => `%${character.charCodeAt(0).toString(hexRadix).toUpperCase()}`)}")`
}

function lucide(node: IconNode): string {
  const attributes = (values: Record<string, string | number | undefined>) =>
    Object.entries(values)
      .filter(([, value]) => value !== undefined)
      .map(([key, value]) => ` ${key}="${String(value).replaceAll('"', '&quot;')}"`)
      .join('')
  const children = node.map(([tag, values]) => `<${tag}${attributes(values as Record<string, string | number | undefined>)}/>`).join('')
  return svgIconValue(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="${outlineIconStrokeWidth}" stroke-linecap="round" stroke-linejoin="round">${children}</svg>`,
  )
}

const badges = [
  'added',
  'removed',
  'modified',
  'renamed',
  'moved',
  'upgraded',
  'downgraded',
  'changed',
  'replace',
  'redeploy',
  'import',
  'read',
  'blocked',
  'breaking',
  'check',
  'search',
  'x',
] as const

/**
 * How an icon Projections draws itself (`variantIconNames`) is drawn, each from the same glyph:
 *
 * - `filled`: a badge, a solid disc with the glyph cut out of it, so it reads as a mark rather than text;
 * - `outline`: the glyph inside an unfilled ring, both at the outline icons' stroke (`outlineIconStrokeWidth`), the
 *   glyph its badge's drawn smaller about the centre in an image of its own (`outlineIconValues`);
 * - `bare`: the glyph alone, drawn again on the outline icons' grid (`bareIconValues`) so that it matches them, as
 *   Lucide draws its icons: the same stroke, padding and optical size.
 *
 * Every other icon has one form, its glyph alone, which is `bare`.
 */
export const iconVariants = ['filled', 'outline', 'bare'] as const
/** A way to draw a drawn icon (`iconVariants`): filled, outline or bare. */
export type IconVariant = (typeof iconVariants)[number]

/**
 * The icons Projections draws itself, each in every variant (`iconVariants`): the change kinds (`added` to `moved`,
 * and a version's `upgraded`, `downgraded` or `changed`), the planned actions (`replace` to `blocked`),
 * `breaking`, which sits beside them in a change's status, and the marks (`check`, `search` and `x`). Each glyph is
 * drawn for its disc at one stroke, so it fits the disc and the ring alike. Every other icon (severity, compatibility levels, the notes a comparator adds after a
 * change's status, `varied`, the subjects and the projection parts) has one form, its glyph alone.
 */
export const variantIconNames: readonly VariantIconName[] = badges
/** A drawn icon's name (`variantIconNames`): one Projections draws itself, in every variant. */
export type VariantIconName = (typeof badges)[number]

/** Whether an icon is drawn in every variant (`variantIconNames`). */
export function isVariantIconName(name: string): name is VariantIconName {
  return (variantIconNames as readonly string[]).includes(name)
}

/** The variant an icon is drawn in when none is asked for: `filled` for a drawn icon (`variantIconNames`), else `bare`. */
export function defaultIconVariant(name: string): IconVariant {
  return isVariantIconName(name) ? 'filled' : 'bare'
}

/** The variants an icon can be drawn in: all of them for a drawn icon (`variantIconNames`), else only `bare`. */
export function iconVariantsOf(name: string): readonly IconVariant[] {
  return isVariantIconName(name) ? iconVariants : ['bare']
}

/** The variant icon `name` is drawn in when `variant` is asked for: that variant if the icon has it, else its default. */
export function resolveIconVariant(name: string, variant?: IconVariant): IconVariant {
  if (variant && iconVariantsOf(name).includes(variant)) return variant
  return defaultIconVariant(name)
}

/**
 * The icons drawn as badges by default, a solid disc with the glyph cut out of it so they read as marks rather than
 * text (`defaultIconVariant` is `filled`): every drawn icon (`variantIconNames`). Every other icon is an outline glyph.
 * A note asks for an outline icon of its own, never a change kind's.
 */
export const badgeIconNames: readonly IconName[] = variantIconNames.filter(name => defaultIconVariant(name) === 'filled')

const centre = badgeBox / 2

/** A badge's disc by default (`--projections-icon-badge`): a solid circle filling the icon's box, as in icons.css. */
export const badgeDiscValue = svgIconValue(
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${badgeBox} ${badgeBox}"><circle cx="${centre}" cy="${centre}" r="${badgeDiscRadius}"/></svg>`,
)

/**
 * An outline variant's ring by default (`--projections-icon-ring`), as in icons.css: a circle at the outline icons'
 * stroke (`outlineIconStrokeWidth`), its outer edge on the badge's disc's.
 */
export const iconRingValue = svgIconValue(
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${badgeBox} ${badgeBox}" fill="none" stroke="#000" stroke-width="${outlineIconStrokeWidth}"><circle cx="${centre}" cy="${centre}" r="${badgeDiscRadius - outlineIconStrokeWidth / 2}"/></svg>`,
)

/**
 * Each drawn icon's bare glyph: its badge's glyph drawn again on the outline icons' grid, Lucide's 24 units with
 * about 2 of padding, at their stroke (`outlineIconStrokeWidth`), round caps and joins, so a bare glyph beside a Lucide
 * icon matches it in stroke, size and weight rather than being the badge's smaller, heavier glyph. Where Lucide has
 * the same drawing it is Lucide's own (ISC license): `added` its plus, `removed` its minus, the arrows its arrows,
 * `changed` its move-vertical, `redeploy` its rotate-cw (whose head ends the ring, where Lucide's padding leaves it room,
 * rather than at twelve), `import` its arrow-down-to-line, `read` its eye and `blocked` the slash of its ban. The rest
 * are the badge's drawings fitted to a Lucide neighbour's box: `modified` to equal's, `renamed` to text-cursor's,
 * `replace` to ellipsis-vertical's (three dashes where it has dots) and `breaking`'s crack to activity's height. The
 * marks are Projections' own drawings, derived from no icon library and licensed with this repository (MIT): `check`
 * (set lower optically, as its badge is) and `x` are their badges' drawings at 1.5 times about the centre, and `search`'s magnifier its badge's in the same
 * proportions, larger, filling the live area as the outline icons' rounder glyphs do.
 */
const bareGlyphs: Record<VariantIconName, readonly string[]> = {
  added: ['M5 12h14', 'M12 5v14'],
  removed: ['M5 12h14'],
  // One period of a sine, its ends level on the centre line: two equal arcs, in equal's box (5 to 19 across, 9 to 15 down).
  modified: ['M5 12C7.97 8 9.03 8 12 12S16.03 16 19 12'],
  renamed: ['M7 2h10', 'M12 2v20', 'M7 22h10'],
  moved: ['M5 12h14', 'm12 5 7 7-7 7'],
  upgraded: ['m5 12 7-7 7 7', 'M12 19V5'],
  downgraded: ['M12 5v14', 'm19 12-7 7-7-7'],
  changed: ['M12 2v20', 'm8 18 4 4 4-4', 'm8 6 4-4 4 4'],
  replace: ['M12 3.75v2.5', 'M12 10.75v2.5', 'M12 17.75v2.5'],
  redeploy: ['M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8', 'M21 3v5h-5'],
  import: ['M12 17V3', 'm6 11 6 6 6-6', 'M19 21H5'],
  read: [
    'M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0',
    'M9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0',
  ],
  blocked: ['M4.929 4.929 19.071 19.071'],
  breaking: ['M13.75 2L7.75 7.5L17 10.5L7 13.5L16.25 16.5L10.25 22'],
  check: ['M4.5 12.1875L9.75 17.4375L19.5 7.6875'],
  // A lens of radius 6.5 about (10, 10) and its handle out to (20.5, 20.5): the ink's box is centred on the icon's.
  search: ['M16.5 10A6.5 6.5 0 1 1 3.5 10A6.5 6.5 0 1 1 16.5 10', 'M14.596 14.596L20.5 20.5'],
  x: ['M5.625 5.625L18.375 18.375', 'M18.375 5.625L5.625 18.375'],
}

/** A path that is one move and then straight strokes across or down only, which can lie on the pixel grid. */
const axisAlignedPath = /^M[\d.]+ [\d.]+(?:[HhVv]-?[\d.]+)+$/u

/**
 * A bare glyph's paths as an icon image, drawn as the outline icons are. A stroke straight across or down is one CSS
 * pixel wide at any size (`bareStraightStrokeWidth`, not scaled with the image): in an odd image on whole pixels (icons.css's bare
 * variant, `iconMaskStyle`) its centre is a pixel's, so it covers whole rows or columns, as a hinted text `+` does,
 * rather than smearing over two at half ink. Curves and diagonals keep the outline icons' stroke and antialiasing.
 */
function bareIconValue(name: VariantIconName): string {
  const path = (d: string) =>
    axisAlignedPath.test(d)
      ? `<path d="${d}" vector-effect="non-scaling-stroke" stroke-width="${bareStraightStrokeWidth}"/>`
      : `<path d="${d}"/>`
  return svgIconValue(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${badgeBox} ${badgeBox}" fill="none" stroke="#000" stroke-width="${outlineIconStrokeWidth}" stroke-linecap="round" stroke-linejoin="round">${bareGlyphs[name].map(path).join('')}</svg>`,
  )
}

/**
 * Each drawn icon's bare glyph as an icon image: its badge's glyph drawn again on the outline icons' grid, at their
 * stroke (`outlineIconStrokeWidth`), padding and optical size, Lucide's own drawing where Lucide has one. The default
 * of `--projections-icon-<name>-bare`, which a host sets to draw its own, as it sets the disc and the ring.
 */
export const bareIconValues: Readonly<Record<VariantIconName, string>> = {
  added: bareIconValue('added'),
  removed: bareIconValue('removed'),
  modified: bareIconValue('modified'),
  renamed: bareIconValue('renamed'),
  moved: bareIconValue('moved'),
  upgraded: bareIconValue('upgraded'),
  downgraded: bareIconValue('downgraded'),
  changed: bareIconValue('changed'),
  replace: bareIconValue('replace'),
  redeploy: bareIconValue('redeploy'),
  import: bareIconValue('import'),
  read: bareIconValue('read'),
  blocked: bareIconValue('blocked'),
  breaking: bareIconValue('breaking'),
  check: bareIconValue('check'),
  search: bareIconValue('search'),
  x: bareIconValue('x'),
}

/** The arrow turned a whole number of quarter turns clockwise about the disc's centre, so every arrow is the same shape. */
function arrow(quarterTurns: number): string[] {
  return arrowRight.map(line => {
    const points = line.map(([x, y]) => {
      let point: [number, number] = [x, y]
      for (let turn = 0; turn < quarterTurns; turn++) point = [badgeBox - point[1], point[0]]
      return point
    })
    return `M${points.map(([x, y]) => `${x} ${y}`).join('L')}`
  })
}

/**
 * Each badge's glyph, drawn for its badge rather than scaled from an icon set, so every glyph has the same stroke:
 * strokes (a dot is a stroke of no length) in the badge's own box, no transform, each placed so its ink's bounding
 * box, round caps and joins included, is centred on the disc's centre, (12, 12): the same margin on opposite sides,
 * so an arrow's head points the way it goes rather than being pulled back towards the centre by its weight. The
 * exception is `redeploy`, whose ring is concentric with the disc, its head left where the ring puts it. No glyph's
 * ink comes further than 8 from the centre. Drawn in Lucide's style.
 */
const badgeGlyphs: Record<VariantIconName, readonly string[]> = {
  added: ['M7.5 12H16.5', 'M12 7.5V16.5'],
  removed: ['M7.5 12H16.5'],
  // A tilde: one period of a sine, 11 across and 4.5 from crest to trough, its ends level on the centre line, so its
  // two arcs are the same and its ink is centred both ways. Each arc is one cubic: control points 4/3 of the swing out
  // and 4/(3π) of the arc's width along, so the curve meets the sine's crest and its slope at the ends.
  modified: ['M6.5 12C8.83 9 9.67 9 12 12S15.17 15 17.5 12'],
  // A text cursor: renamed, a change to an item's name (moved is the arrow).
  renamed: ['M9.5 7.5H14.5', 'M12 7.5V16.5', 'M9.5 16.5H14.5'],
  moved: arrow(0),
  upgraded: arrow(upwardTurns),
  downgraded: arrow(1),
  // The arrow with a head at each end: changed either way, beside upgraded and downgraded.
  changed: ['M12 5.5V18.5', 'M8.5 9L12 5.5L15.5 9', 'M8.5 15L12 18.5L15.5 15'],
  // A dashed line: replace, one item swapped for another. Three dashes 4 long, caps included, 2 apart, spanning 16.
  replace: ['M12 5.375V6.625', 'M12 11.375V12.625', 'M12 17.375V18.625'],
  // A ring arrow, clockwise: an arc of radius 5.25 about the disc's centre and, at twelve, an equilateral head of side
  // 2.75 pointing along the ring's tangent, filled by its own stroke (so its corners are rounded uniformly).
  redeploy: ['M17.153 10.995A5.25 5.25 0 1 1 12 6.75', 'M12 5.375L14.382 6.75L12 8.125Z'],
  import: ['M12 7V13', 'M9 10L12 13L15 10', 'M8 17H16'],
  read: ['M5.75 12C5.75 12 8 7.5 12 7.5S18.25 12 18.25 12S16 16.5 12 16.5S5.75 12 5.75 12Z', 'M11.995 12h.01'],
  // A slash: blocked, a no-entry sign whose circle is its badge's disc.
  blocked: ['M7.75 7.75L16.25 16.25'],
  // A crack: breaking, the disc split by a jagged line, point-symmetric about the centre.
  breaking: ['M12.7 3.875L10.3 8.344L14 10.781L10 13.219L13.7 15.656L11.3 20.125'],
  // A check: yes. Two strokes at right angles, 3.5 and 6.5 across, meeting at its lowest point. Centred optically
  // rather than by its box: its lower point is light and carries little of its weight, so it is set 0.375 below the
  // disc's centre (a quarter of a CSS pixel at 16px), which reads level beside `x` and `search`.
  check: ['M7 12.125L10.5 15.625L17 9.125'],
  // A magnifier: search. A lens of radius 3.5 about (10.875, 10.875), its handle leaving it at 45° down to the right.
  search: ['M14.375 10.875A3.5 3.5 0 1 1 7.375 10.875A3.5 3.5 0 1 1 14.375 10.875', 'M13.35 13.35L16.625 16.625'],
  // A cross: no. Two of blocked's slashes, crossed.
  x: ['M7.75 7.75L16.25 16.25', 'M16.25 7.75L7.75 16.25'],
}

/** The outline glyphs' view box, about the badge's centre: the badge's box grown so its glyphs draw at the ring's stroke. */
const outlineBox = Math.round(((badgeBox * badgeStrokeWidth) / outlineIconStrokeWidth) * viewBoxPrecision) / viewBoxPrecision
const outlineOrigin = Math.round((centre - outlineBox / 2) * viewBoxPrecision) / viewBoxPrecision

/**
 * A drawn icon's outline glyph as an icon image: its badge's glyph, at the badge's stroke, in a view box grown about
 * the centre, so inside its ring it draws smaller, at the ring's stroke (`outlineIconStrokeWidth`), in an image the
 * icon's own size. Scaled in its image rather than by a mask smaller than the icon, which browsers snap to whole pixels
 * (Chromium to CSS pixels, a glyph half a pixel off its ring's centre at any density). The default of
 * `--projections-icon-<name>-outline`, which a host sets to draw its own, as it sets the bare glyph.
 */
function outlineIconValue(name: VariantIconName): string {
  return svgIconValue(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${outlineOrigin} ${outlineOrigin} ${outlineBox} ${outlineBox}" fill="none" stroke="#000" stroke-width="${badgeStrokeWidth}" stroke-linecap="round" stroke-linejoin="round">${badgeGlyphs[name].map(d => `<path d="${d}"/>`).join('')}</svg>`,
  )
}

/** Each drawn icon's outline glyph as an icon image (`outlineIconValue`). */
export const outlineIconValues: Readonly<Record<VariantIconName, string>> = {
  added: outlineIconValue('added'),
  removed: outlineIconValue('removed'),
  modified: outlineIconValue('modified'),
  renamed: outlineIconValue('renamed'),
  moved: outlineIconValue('moved'),
  upgraded: outlineIconValue('upgraded'),
  downgraded: outlineIconValue('downgraded'),
  changed: outlineIconValue('changed'),
  replace: outlineIconValue('replace'),
  redeploy: outlineIconValue('redeploy'),
  import: outlineIconValue('import'),
  read: outlineIconValue('read'),
  blocked: outlineIconValue('blocked'),
  breaking: outlineIconValue('breaking'),
  check: outlineIconValue('check'),
  search: outlineIconValue('search'),
  x: outlineIconValue('x'),
}

/** Mask properties, unprefixed and WebKit's, for a style object. */
function maskStyle(image: string, size: string, composite?: {standard: string; webkit: string}): Record<string, string> {
  return {
    WebkitMaskImage: image,
    WebkitMaskSize: size,
    WebkitMaskRepeat: 'no-repeat',
    WebkitMaskPosition: 'center',
    ...(composite ? {WebkitMaskComposite: composite.webkit} : {}),
    maskImage: image,
    maskSize: size,
    maskRepeat: 'no-repeat',
    maskPosition: 'center',
    ...(composite ? {maskComposite: composite.standard} : {}),
  }
}

/**
 * The mask that draws icon `name` where the SDK's icons.css doesn't apply, such as a host's own UI, exactly as
 * icons.css draws it in a frame, in `variant` (`iconVariants`; by default the icon's own, `defaultIconVariant`): its
 * token (`--projections-icon-<name>`, defined on the element or an ancestor) and, for a drawn icon
 * (`variantIconNames`), filled with the disc (`--projections-icon-badge`, a circle by default) with the glyph cut out,
 * outline inside the ring (`--projections-icon-ring`), or bare, its own glyph (`--projections-icon-<name>-bare`, by
 * default `bareIconValues`). An icon without variants is its glyph whatever
 * `variant` asks for. Camel-cased CSS properties for a style object; give the element a size and a `currentColor`
 * background. A name the theme lacks draws nothing.
 */
export function iconMaskStyle(name: string, variant?: IconVariant): Record<string, string> {
  // Without the token, an empty layer rather than no mask, which would paint the whole box.
  const glyph = `var(--projections-icon-${name}, linear-gradient(transparent, transparent))`
  if (!isVariantIconName(name)) return maskStyle(glyph, 'contain')
  const drawn = resolveIconVariant(name, variant)
  if (drawn === 'filled') {
    return maskStyle(`${glyph}, var(--projections-icon-badge, ${badgeDiscValue})`, 'contain', {standard: 'exclude', webkit: 'xor'})
  }
  if (drawn === 'outline') {
    return maskStyle(
      `var(--projections-icon-${name}-outline, ${outlineIconValues[name]}), var(--projections-icon-ring, ${iconRingValue})`,
      'contain',
      {
        standard: 'add',
        webkit: 'source-over',
      },
    )
  }
  return {
    ...maskStyle(`var(--projections-icon-${name}-bare, ${bareIconValues[name]})`, bareIconMaskSize),
    WebkitMaskPosition: bareIconMaskPosition,
    maskPosition: bareIconMaskPosition,
  }
}

/**
 * A drawn icon's glyph: its variants are CSS (icons.css), the glyph a mask layer excluded from the disc's (filled),
 * added to the ring's (outline) or alone (bare), so every variant stays a vector at any size and density.
 */
function badgeGlyph(name: VariantIconName): string {
  return svgIconValue(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="${badgeStrokeWidth}" stroke-linecap="round" stroke-linejoin="round">${badgeGlyphs[name].map(d => `<path d="${d}"/>`).join('')}</svg>`,
  )
}

/** The projection parts, drawn by Projections rather than Lucide (`partIconSvgs`, generated from brand/parts). */
type PartIconName = keyof typeof partIconSvgs

/**
 * The Lucide icon (ISC license) drawn for each outline icon by default, the default UI's icon set. The subjects follow
 * the metaphors of GitHub's Octicons in Lucide's drawing (a host can send Octicons themselves): `route` the globe, an
 * endpoint reached over the web, as `network` is (two names may share a glyph when no view needs them told apart, and
 * none does: routes are an API's, a network a workflow's or a policy's); `module` the puzzle piece, since `namespace`
 * is the stack; `setting` the gear, and `settings` (the note) too, as the graph card icon and the VS Code codicon of
 * that name are.
 */
const lucideIcons: Record<Exclude<IconName, PartIconName | VariantIconName>, IconNode> = {
  warning: TriangleAlert,
  error: CircleX,
  info: Info,
  unknown: CircleQuestionMark,
  additive: CirclePlus,
  compatible: Equal,
  enforced: ShieldCheck,
  unenforced: ShieldOff,
  include: CirclePlus,
  exclude: CircleMinus,
  visible: Eye,
  hidden: EyeOff,
  expand: Maximize2,
  collapse: Minimize2,
  rescoped: ArrowLeftRight,
  settings: Settings,
  agent: Bot,
  varied: Activity,
  generated: Sparkle,
  host: Server,
  policy: Shield,
  workload: Container,
  credential: KeyRound,
  process: SquareTerminal,
  file: File,
  network: Globe,
  module: Puzzle,
  bytecode: Binary,
  namespace: Layers,
  application: AppWindow,
  route: Globe,
  command: Terminal,
  package: Package,
  table: Table,
  schema: Database,
  event: RadioTower,
  job: Workflow,
  symbol: Code,
  page: PanelTop,
  plugin: Plug,
  setting: Settings,
  other: Ellipsis,
}

const isPartIcon = (name: IconName): name is PartIconName => name in partIconSvgs

/** An icon's default token value: a part icon's SVG, a badge's glyph, or a Lucide icon. */
function defaultIconValue(name: IconName): string {
  if (isPartIcon(name)) return svgIconValue(partIconSvgs[name])
  return isVariantIconName(name) ? badgeGlyph(name) : lucide(lucideIcons[name])
}

/** The default value of every icon token: the badge glyphs, Lucide icons and the part icons, the same in light and dark. */
export const defaultIconTokens = Object.fromEntries(iconNames.map(name => [iconToken(name), defaultIconValue(name)])) as Record<
  IconTokenName,
  string
>
