import {expect, test, type Page} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'
import {scenarios} from './scenarios.js'

/**
 * Where three lines meet and two of them share a hue, that hue paints the junction pixel and the third line stops short
 * of it. A change run (`pk-region-run`) that draws its top or bottom edge, ending on a line that its own side (or its
 * own border, as text diff's After line has) continues on its side of the edge, owns two of the lines there: the edge
 * and that side. So the junction takes the run's hue, not the hue of the line that goes on past the edge (another run's
 * side, a divider, a frame's edge). Read from the picture, at one and two device pixels per CSS pixel: each junction is
 * nearer the run's own side, read in the same column of pixels (antialiased the same way where a zoom puts the lines
 * between pixels), than the line past it.
 */

/** A junction at an end of a run's edge, in the frame's CSS pixels: where it is, and where to read the edge, the run's side and the line past it. */
interface Junction {
  what: string
  junction: Point
  edge: Point
  own: Point
  odd: Point
}

interface Point {
  x: number
  y: number
}

/** Every end of every top or bottom edge a run draws where its own side, or its own border, goes on from it. */
function junctions(body: HTMLElement): Junction[] {
  const style = (element: Element) => getComputedStyle(element)
  const length = (element: Element, property: string) => Number.parseFloat(style(element).getPropertyValue(property)) || 0
  const describe = (element: Element) =>
    `${element.tagName.toLowerCase()}[data-change=${element.getAttribute('data-change')}]${element.getAttribute('data-entity-id') ? ` ${element.getAttribute('data-entity-id')}` : ''}`
  const found: Junction[] = []
  for (const element of body.querySelectorAll<HTMLElement>('.pk-region-run[data-change]')) {
    const box = element.getBoundingClientRect()
    if (!box.width || !box.height || !element.offsetWidth) continue
    // A run drawn under a transform (the database's zoom) draws its stroke at that scale.
    const scale = box.width / element.offsetWidth
    const stroke = length(element, '--stroke') * scale
    const reach = 3 * stroke
    const edges = [
      {name: 'top', drawn: length(element, '--pk-run-out-top') > 0, y: box.top - stroke / 2, inward: reach},
      {name: 'bottom', drawn: length(element, '--pk-run-out-bottom') > 0, y: box.bottom + stroke / 2, inward: -reach},
    ]
    /** Where the run's own vertical line is at one end: its side, one stroke outside it, or else its own border. */
    const column = (side: 'left' | 'right') => {
      const outward = side === 'left' ? -1 : 1
      const edge = side === 'left' ? box.left : box.right
      if (length(element, `--pk-run-out-${side}`) > 0) return edge + (outward * stroke) / 2
      const border = length(element, `border-${side}-width`) * scale
      if (border > 0) return edge - (outward * border) / 2
      return null
    }
    for (const edge of edges.filter(item => item.drawn)) {
      for (const side of ['left', 'right'] as const) {
        const x = column(side)
        // A rounded corner turns rather than meeting a line.
        if (x === null || length(element, `border-${edge.name}-${side}-radius`) > 0) continue
        found.push({
          what: `${side} end of the ${edge.name} edge of ${describe(element)}`,
          junction: {x, y: edge.y},
          edge: {x: side === 'left' ? x + reach : x - reach, y: edge.y},
          own: {x, y: edge.y + edge.inward},
          odd: {x, y: edge.y - edge.inward},
        })
      }
    }
  }
  return found
}

/** The colour at each point (page CSS pixels) of a picture of `clip`, in device pixels. */
async function colours(page: Page, clip: {x: number; y: number; width: number; height: number}, points: Point[]) {
  const buffer = await page.screenshot({clip, animations: 'disabled', caret: 'hide', scale: 'device'})
  return page.evaluate(
    async ([url, origin, at]) => {
      const image = new Image()
      image.src = url
      await image.decode()
      const canvas = document.createElement('canvas')
      canvas.width = image.naturalWidth
      canvas.height = image.naturalHeight
      const context = canvas.getContext('2d', {willReadFrequently: true})
      if (!context) throw new Error('No canvas')
      context.drawImage(image, 0, 0)
      const scale = devicePixelRatio
      return at.map(point =>
        Array.from(
          context.getImageData(Math.floor((point.x - origin.x) * scale), Math.floor((point.y - origin.y) * scale), 1, 1).data.slice(0, 3),
        ),
      )
    },
    [`data:image/png;base64,${buffer.toString('base64')}`, {x: clip.x, y: clip.y}, points] as const,
  )
}

const distance = (a: number[], b: number[]) => Math.max(...a.map((value, index) => Math.abs(value - (b[index] ?? 0))))
/** Two colours a reader tells apart: lines nearer than this are one hue. */
const distinct = 24
/** How far a corner pixel's partial coverage moves it, where a zoom puts the lines between device pixels. */
const antialiasing = 12

/** Each junction on the stage that isn't its run's hue, described, and how many were checked. */
async function wrongJunctions(
  page: Page,
  scenario: string,
  colorMode: 'light' | 'dark' = 'light',
): Promise<{checked: number; wrong: string[]}> {
  const stage = await openStage(page, harnessInspector(), {scenario, progress: 1, comparisonMode: 'diff', highlighting: 1, colorMode})
  await stage.measure('settle')
  const offset = await stage.iframe.boundingBox()
  const viewport = page.viewportSize()
  if (!offset || !viewport) throw new Error('The stage frame has no box')
  const wrong: string[] = []
  let checked = 0
  for (const found of await stage.frame.locator('body').evaluate(junctions)) {
    const shift = (point: Point) => ({x: point.x + offset.x, y: point.y + offset.y})
    const junction = shift(found.junction)
    const margin = 8
    const clip = {x: Math.floor(junction.x - margin), y: Math.floor(junction.y - margin), width: 2 * margin, height: 2 * margin}
    if (clip.x < 0 || clip.y < 0 || clip.x + clip.width > viewport.width || clip.y + clip.height > viewport.height) continue
    const [atJunction = [], ofEdge = [], ofOwn = [], ofOdd = []] = await colours(page, clip, [
      junction,
      shift(found.edge),
      shift(found.own),
      shift(found.odd),
    ])
    // The junction says which line won only where the line past the edge is another colour, and the run owns two of the
    // lines only where its edge shows in its side's hue: a later run's top edge laid over it takes the line, and the hue.
    if (distance(ofOwn, ofOdd) < distinct || distance(ofEdge, ofOwn) >= distance(ofEdge, ofOdd)) continue
    checked += 1
    // The run's hue, not the line past the edge. Where a zoom puts the lines between device pixels, the junction is part
    // edge and part what is past it, as the edge's own pixels are, and a corner covers less of its pixel than a side:
    // it fails only nearer the line past the edge than the run's side by more than antialiasing.
    if (distance(atJunction, ofOdd) + antialiasing < distance(atJunction, ofOwn)) {
      wrong.push(
        `${scenario}: the ${found.what} is rgb(${atJunction.join(', ')}), not its side's rgb(${ofOwn.join(', ')}) (the line past it is rgb(${ofOdd.join(', ')}))`,
      )
    }
  }
  return {checked, wrong}
}

/**
 * Junctions the sweep must reach in both engines and both color modes: a database card whose modified row (`title`)
 * sits on an added one and an added row on a modified one, each row above drawing the line between them; and text
 * diff's two columns, where a changed After line's top edge crosses the line between the columns that it owns.
 */
const targeted = [
  {
    scenario: 'database/drizzle-library',
    what: 'the junctions between two changed rows take the hue of the row that draws the line between them',
  },
  {
    scenario: 'text-diff/cli-output-release',
    what: "the line between the columns takes the hue of a changed After line's edges where they cross it",
  },
]

/**
 * The checks at `deviceScaleFactor`, for a spec file that runs its pages at that density (`atDensity`): one file per
 * density, as each launches Chromium at its own.
 */
export function junctionTests(deviceScaleFactor: number) {
  test.describe(`at ${deviceScaleFactor}x`, () => {
    for (const {scenario, what} of targeted) {
      for (const colorMode of ['light', 'dark'] as const) {
        test(`${scenario} (${colorMode}): ${what}`, async ({page}, info) => {
          test.skip(!info.project.name.endsWith('-desktop'), 'The desktop projects cover both engines at both scales.')
          const {checked, wrong} = await wrongJunctions(page, scenario, colorMode)
          expect(wrong).toEqual([])
          expect(checked).toBeGreaterThan(0)
        })
      }
    }

    for (const {key} of scenarios) {
      test(`${key}: a run's edge takes the junctions where its own side goes on`, async ({page}, info) => {
        test.skip(info.project.name !== 'chromium-desktop', 'The targeted tests cover WebKit; one engine sweeps every scenario.')
        expect((await wrongJunctions(page, key)).wrong).toEqual([])
      })
    }
  })
}
