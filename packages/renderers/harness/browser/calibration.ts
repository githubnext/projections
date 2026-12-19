import type {Page} from '@playwright/test'

/**
 * How fast this runner is, for the timed checks' budgets (check-performance.spec.ts): a fixed piece of browser work,
 * independent of Projections' code, timed in the same browser the checks run in. Hosted CI runners vary by about 1.5
 * times in speed from run to run, and the three timed checks varied together (a correlation of 0.99 over main's runs
 * of December 2026), so a budget in seconds failed on slow runners and was loose on fast ones. A reference built from
 * Projections' own renderers or checks would slow down with a regression and hide it, so this is synthetic: the mix
 * the checks spend their time on, cards and labels drawn in SVG and a grid of HTML text laid out, painted, measured box
 * by box (getBBox, getBoundingClientRect) and compared in script, a few times over.
 */
export async function referenceMs(page: Page): Promise<number> {
  await page.setContent('<!doctype html><html><body style="margin:0;font:13px sans-serif"></body></html>')
  const {ms} = await page.evaluate(
    async ({rounds, cards, cells}) => {
      const frame = () =>
        new Promise<void>(resolve => {
          requestAnimationFrame(() => resolve())
        })
      const svgNs = 'http://www.w3.org/2000/svg'
      const svg = document.createElementNS(svgNs, 'svg')
      svg.setAttribute('width', '1600')
      svg.setAttribute('height', '1200')
      const grid = document.createElement('div')
      grid.style.cssText = 'display:grid;grid-template-columns:repeat(8,auto);gap:2px 8px'
      document.body.append(svg, grid)
      let checksum = 0
      const started = performance.now()
      for (let round = 0; round < rounds; round++) {
        svg.replaceChildren()
        grid.replaceChildren()
        for (let card = 0; card < cards; card++) {
          const group = document.createElementNS(svgNs, 'g')
          group.setAttribute('transform', `translate(${(card % 20) * 78 + round},${Math.floor(card / 20) * 46})`)
          const box = document.createElementNS(svgNs, 'rect')
          box.setAttribute('width', '72')
          box.setAttribute('height', '40')
          box.setAttribute('rx', '6')
          box.setAttribute('fill', `hsl(${(card * 37 + round * 11) % 360} 60% 85%)`)
          box.setAttribute('stroke', '#555')
          const label = document.createElementNS(svgNs, 'text')
          label.setAttribute('x', '6')
          label.setAttribute('y', '24')
          label.textContent = `card ${card}.${round}`
          const link = document.createElementNS(svgNs, 'path')
          link.setAttribute('d', `M72 20 C 80 20, 70 ${46 + (card % 7)}, 78 46`)
          link.setAttribute('stroke', '#888')
          link.setAttribute('fill', 'none')
          group.append(box, label, link)
          svg.append(group)
        }
        for (let cell = 0; cell < cells; cell++) {
          const text = document.createElement('span')
          text.textContent = `row ${cell} ${'value '.repeat(1 + ((cell + round) % 5))}`
          grid.append(text)
        }
        await frame()
        await frame()
        const boxes = [...grid.children].map(element => element.getBoundingClientRect())
        for (const label of svg.querySelectorAll('text')) checksum += label.getBBox().width
        boxes.sort((a, b) => a.top - b.top || a.left - b.left)
        for (let index = 1; index < boxes.length; index++) {
          const [previous, box] = [boxes[index - 1], boxes[index]]
          if (previous && box && previous.right > box.left && previous.bottom > box.top) checksum++
        }
      }
      // The checksum is returned so no measurement can be skipped as unused; its value doesn't matter.
      return {ms: performance.now() - started, checksum}
    },
    {rounds: 24, cards: 600, cells: 1200},
  )
  return ms
}

/**
 * The reference's time on a typical CI runner, the speed today's CI budgets were set at: on CI's performance jobs, the
 * reference's time against how long the timed checks took there, as a share of their typical times (main's medians of
 * December 2026: 221 s, 80 s and 90 s). Six performance jobs on different runners (December 2026, runner speeds 0.72
 * to 1.10 of typical) put it at 1,111 to 1,190 ms; this is their median.
 */
export const typicalReferenceMs = 1_130

/**
 * The factor a runner's speed scales CI's budgets by, held between these: a fast runner tightens them so far at most, and
 * a runner slower than the cap still gets only the cap, so its checks fail, saying so, rather than any allowance at all.
 */
export const factorRange = {least: 0.7, most: 1.25}

/** A runner's calibration: its reference time (the median of `runs`), its raw factor and the factor applied. */
export interface Calibration {
  referenceMs: number
  raw: number
  factor: number
  capped: boolean
}

/**
 * The calibration of a runner whose reference took `times`: their median against `typical`, as the raw factor, held
 * within `factorRange`; `capped` when the runner is slower than the cap allows for.
 */
export function calibrationOf(times: readonly number[], typical = typicalReferenceMs): Calibration {
  const median = times.toSorted((a, b) => a - b)[Math.floor(times.length / 2)] ?? Number.NaN
  const raw = median / typical
  const factor = Math.min(factorRange.most, Math.max(factorRange.least, raw))
  return {referenceMs: median, raw, factor, capped: raw > factorRange.most}
}

/** Times the reference `runs` times and calibrates by the median, against `typical`. */
export async function calibrate(page: Page, runs = 5, typical = typicalReferenceMs): Promise<Calibration> {
  const times: number[] = []
  for (let run = 0; run < runs; run++) times.push(await referenceMs(page))
  return calibrationOf(times, typical)
}
