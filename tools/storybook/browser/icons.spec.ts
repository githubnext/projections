import {test as base, expect, type Page} from '@playwright/test'
import {badgeIconNames, iconNames, iconVariants, variantIconNames, type IconName} from '@githubnext/projections-renderer-sdk/protocol'
import {categories, findingLabels} from '../../../packages/renderers/runtime-policy/src/model.js'
import type {ColorMode} from './smoke.spec.js'

const test = base.extend<{colorMode: ColorMode}>({colorMode: ['light', {option: true}]})

const outlineIconNames = iconNames.filter(name => !badgeIconNames.includes(name))
/** Each story, and the icons each of its panels shows: every SDK icon, or the icons of each renderer group. */
const stories = ['default-ui', 'vs-code-ui'].flatMap(ui => [
  {id: `${ui}-icons--badges`, names: badgeIconNames},
  {id: `${ui}-icons--other-icons`, names: outlineIconNames},
  {
    id: `${ui}-icons--in-renderers`,
    groups: {
      'Subjects (runtime policy renderer)': categories.map(category => category.icon),
      'Findings (runtime policy renderer)': findingLabels.map(finding => finding.icon),
    },
  },
])

interface Drawn {
  name: string
  /** Where the icon is drawn: a size cell, the card footer, the SVG card or the summary bar. */
  where: string
  /** The image layers it is masked with: the glyph, and a badge's disc. */
  layers: number
  /** Whether the kit draws it in its status color (the text color for `unchanged`); the summary bar has its own tones. */
  colored: boolean
}

/**
 * The icon stories show every icon the SDK defines in every panel, each drawn from its theme token: by the kit's `Icon`
 * (a CSS mask) at each size and in a card footer, by its `SvgIcon` (an SVG mask) on an SVG card, and by the host's
 * summary bar. A badge is its disc with the glyph cut out (two mask layers), any other icon its glyph alone, and the
 * kit draws each in its status color from the panel's tokens. The summary bar draws a badge's glyph bare, alone.
 */
for (const story of stories) {
  test(`${story.id} draws each icon from its token in every color mode`, async ({page, colorMode}) => {
    await page.goto(
      new URL(`iframe.html?id=${story.id}&viewMode=story&globals=colorMode:${colorMode}`, process.env.PROJECTIONS_STORYBOOK_URL).href,
    )
    const panels = page.locator('[data-icon-panel]')
    await expect(panels.first()).toBeVisible()
    expect(await panels.count()).toBeGreaterThanOrEqual(2)
    for (const panel of await panels.all()) {
      const shown = (scope: string) =>
        panel.locator(`${scope} [data-gallery-icon]`).evaluateAll(rows => rows.map(row => row.getAttribute('data-gallery-icon') ?? ''))
      if (story.names) expect((await shown('')).toSorted()).toEqual([...story.names].toSorted())
      for (const [group, names] of Object.entries(story.groups ?? {})) expect(await shown(`[data-gallery-group="${group}"]`)).toEqual(names)
    }
    // SvgIcon resolves its layers after mounting.
    await expect(page.locator('.pk-svg-icon:not(:has(rect))')).toHaveCount(0)
    const drawn = await page.locator('[data-gallery-icon]').evaluateAll((rows): Drawn[] => {
      const urls = (value: string) => value.match(/url\(/gu)?.length ?? 0
      const probe = document.createElement('span')
      // Each panel's color for each token, resolved once: a probe per row forces a style recalculation each time, which
      // grows with the page until a story of every icon in every color mode outlasts the test.
      const colors = new Map<string, string>()
      const resolved = (row: Element, value: string) => {
        const key = `${row.closest('[data-icon-panel]')?.getAttribute('data-icon-panel') ?? ''} ${value}`
        let color = colors.get(key)
        if (color === undefined) {
          row.querySelector('th')!.append(probe)
          probe.style.color = value
          color = getComputedStyle(probe).color
          probe.remove()
          colors.set(key, color)
        }
        return color
      }
      // Every color first, then every icon's style, so reading styles never waits on a probe's change.
      // A status draws in its own token, but unchanged in the foreground and renamed as moved.
      const statusTokens = new Map([
        ['unchanged', 'fg'],
        ['renamed', 'moved'],
      ])
      const expectedColors = rows.map(row => {
        const name = row.getAttribute('data-gallery-icon')!
        const status = row.getAttribute('data-gallery-status')!
        // The kit draws replace neutral, gray beside any status word (its diff.css).
        const token = name === 'replace' ? 'fg-muted' : (statusTokens.get(status) ?? status)
        return resolved(row, `var(--projections-color-${token})`)
      })
      return rows.flatMap((row, index) => {
        const name = row.getAttribute('data-gallery-icon') ?? ''
        const expected = expectedColors[index]
        // The summary bar draws each figure twice, once unseen for measuring, and a fact in its own tone. SvgIcon is below.
        const css = [...row.querySelectorAll('[data-icon]')]
          .filter(element => !element.closest('[data-summary-measure]') && !element.matches('.pk-svg-icon'))
          .map(element => {
            const style = getComputedStyle(element)
            const size = element.closest('[data-gallery-size]')?.getAttribute('data-gallery-size')
            const sizedWhere = size ? `${size}px` : 'card footer'
            const where = element.closest('[data-summary-figure]') ? 'summary bar' : sizedWhere
            const colored = where === 'summary bar' || style.backgroundColor === expected
            return {name, where, layers: urls(style.maskImage || style.getPropertyValue('-webkit-mask-image')), colored}
          })
        const svg = [...row.querySelectorAll('.pk-svg-icon')].map(group => ({
          name,
          where: 'SVG card',
          layers: group.querySelectorAll('mask image').length,
          colored: getComputedStyle(group.querySelector('rect')!).fill === expected,
        }))
        return [...css, ...svg]
      })
    })
    // Four sizes, the card footer, the SVG card and the summary bar, for every row of every panel.
    expect(drawn.length).toBe((await page.locator('[data-gallery-icon]').count()) * 7)
    const layersOf = (icon: Drawn) => (icon.where !== 'summary bar' && badgeIconNames.includes(icon.name as IconName) ? 2 : 1)
    expect(drawn.filter(icon => icon.layers !== layersOf(icon))).toEqual([])
    expect(drawn.filter(icon => !icon.colored)).toEqual([])
  })
}

interface VariantCell {
  name: string
  variant: string
  size: string
  /** The image layers it is masked with, and how they combine. */
  layers: number
  composite: string
  /** Its drawn box, CSS px. */
  width: number
}

/** How each variant masks: the disc with the glyph cut out, the glyph added to the ring, or the glyph alone. */
const variantMasks: Record<string, {layers: number; composite: string}> = {
  filled: {layers: 2, composite: 'exclude'},
  outline: {layers: 2, composite: 'add'},
  bare: {layers: 1, composite: 'add'},
}

/**
 * The variants story draws every icon the SDK draws in variants in each variant, at each size by the kit's `Icon`
 * and once by its `SvgIcon`, in every panel; an icon the SDK adds without all three fails here.
 */
for (const ui of ['default-ui', 'vs-code-ui']) {
  test(`${ui}-icons--variants draws every drawn icon in every variant in every color mode`, async ({page, colorMode}) => {
    await page.goto(
      new URL(`iframe.html?id=${ui}-icons--variants&viewMode=story&globals=colorMode:${colorMode}`, process.env.PROJECTIONS_STORYBOOK_URL)
        .href,
    )
    const panels = page.locator('[data-icon-panel]')
    await expect(panels.first()).toBeVisible()
    for (const panel of await panels.all()) {
      expect(
        await panel.locator('[data-gallery-icon]').evaluateAll(rows => rows.map(row => row.getAttribute('data-gallery-icon'))),
      ).toEqual([...variantIconNames])
    }
    await expect(page.locator('.pk-svg-icon:not(:has(rect))')).toHaveCount(0)
    const cells = await page.locator('[data-gallery-variant]').evaluateAll((elements): VariantCell[] =>
      elements.map(cell => {
        const name = cell.closest('[data-gallery-icon]')?.getAttribute('data-gallery-icon') ?? ''
        const asked = cell.getAttribute('data-gallery-variant') ?? ''
        const size = cell.getAttribute('data-gallery-size') ?? ''
        const svg = cell.querySelector('.pk-svg-icon')
        if (svg) {
          // White where the icon paints; a black layer cuts the glyph out of the one under it.
          const images = svg.querySelectorAll('mask image').length
          const white = svg.querySelectorAll('mask image[filter]').length
          const composite = white < images ? 'exclude' : 'add'
          const width = svg.querySelector('rect')?.getBoundingClientRect().width ?? 0
          const drawn = svg.getAttribute('data-icon-variant') ?? ''
          return {name, variant: drawn === asked ? drawn : `${asked} drawn ${drawn}`, size, layers: images, composite, width}
        }
        const icon = cell.querySelector('[data-icon]')
        if (!icon) return {name, variant: asked, size, layers: 0, composite: '', width: 0}
        const style = getComputedStyle(icon)
        const drawn = icon.getAttribute('data-icon-variant') ?? ''
        return {
          name,
          variant: drawn === asked ? drawn : `${asked} drawn ${drawn}`,
          size,
          layers: style.maskImage.split('url(').length - 1,
          composite: [...new Set(style.maskComposite.split(/,\s*/u))].join(','),
          width: icon.getBoundingClientRect().width,
        }
      }),
    )
    // Each panel, each icon, each variant: its sizes and the SVG icon, every one drawn.
    const perVariant = await page
      .locator('[data-icon-panel]')
      .first()
      .locator('tbody tr')
      .first()
      .locator('[data-gallery-variant="bare"]')
      .count()
    expect(perVariant).toBeGreaterThan(1)
    expect(cells.length).toBe((await panels.count()) * variantIconNames.length * iconVariants.length * perVariant)
    expect(
      cells.filter(cell => cell.layers !== variantMasks[cell.variant]?.layers || cell.composite !== variantMasks[cell.variant]?.composite),
    ).toEqual([])
    expect(cells.filter(cell => cell.width === 0)).toEqual([])
    for (const name of variantIconNames) {
      expect(new Set(cells.filter(cell => cell.name === name).map(cell => cell.variant)), name).toEqual(new Set(iconVariants))
    }
  })
}

/**
 * A host may set a drawn icon's outline glyph (`--projections-icon-<name>-outline`) to `none`. Its outline `SvgIcon`
 * then draws only the ring, at full size as icons.css does, never the ring taken for the glyph.
 */
test('an outline SvgIcon whose outline glyph is none draws its ring at full size', async ({page, colorMode}) => {
  await page.addInitScript(() =>
    document.addEventListener('DOMContentLoaded', () => {
      const style = document.createElement('style')
      style.textContent = ':root { --projections-icon-added-outline: none !important; }'
      document.head.append(style)
    }),
  )
  await page.goto(
    new URL(
      `iframe.html?id=default-ui-icons--variants&viewMode=story&globals=colorMode:${colorMode}`,
      process.env.PROJECTIONS_STORYBOOK_URL,
    ).href,
  )
  const icon = page.locator('[data-gallery-icon="added"] [data-gallery-variant="outline"][data-gallery-size="svg"] .pk-svg-icon').first()
  await expect(icon.locator('mask image')).toHaveCount(1)
  expect(await icon.locator('mask image').getAttribute('width')).toBe('1')
})

/** Every computed style of the story's page: the document, the body and each element the story rendered. */
const pageStyles = (page: Page) =>
  page.evaluate(() =>
    [document.documentElement, document.body, ...document.querySelectorAll('#storybook-root *')].map(element => {
      const style = getComputedStyle(element)
      return `${element.tagName} ${[...style].map(name => `${name}:${style.getPropertyValue(name)}`).join(';')}`
    }),
  )

/** The document's style rules, in order. */
const pageRules = (page: Page) =>
  page.evaluate(() =>
    [...document.styleSheets].flatMap(sheet => {
      try {
        return [...sheet.cssRules].map(rule => rule.cssText)
      } catch {
        return [`${sheet.href ?? 'inline'} (unreadable)`]
      }
    }),
  )

/** Switches the preview to another story without reloading it, as the Storybook manager does. */
async function showStory(page: Page, storyId: string, rendered: string) {
  await page.evaluate(
    id =>
      (
        globalThis as unknown as {__STORYBOOK_PREVIEW__: {onSetCurrentStory: (selection: object) => Promise<void>}}
      ).__STORYBOOK_PREVIEW__.onSetCurrentStory({storyId: id, viewMode: 'story'}),
    storyId,
  )
  await expect(page.locator(`#storybook-root ${rendered}`).first()).toBeVisible()
}

/**
 * The icon stories' styles (the kit's stylesheet among them) apply only while an icon story is shown: a story shown
 * after one in the same preview, as when browsing Storybook, has the same style rules and renders exactly as it did.
 */
const neighbours = [
  {id: 'default-ui-components--buttons', rendered: 'button', icons: 'default-ui-icons--badges'},
  {id: 'vs-code-ui-building-blocks--menus-and-range', rendered: 'input[type="range"]', icons: 'vs-code-ui-icons--in-renderers'},
]
for (const neighbour of neighbours) {
  test(`${neighbour.id} renders the same after ${neighbour.icons} in the same preview`, async ({page, colorMode}) => {
    await page.goto(
      new URL(`iframe.html?id=${neighbour.id}&viewMode=story&globals=colorMode:${colorMode}`, process.env.PROJECTIONS_STORYBOOK_URL).href,
    )
    await expect(page.locator(`#storybook-root ${neighbour.rendered}`).first()).toBeVisible()
    const [rules, before] = [await pageRules(page), await pageStyles(page)]
    await showStory(page, neighbour.icons, '[data-icon-panel]')
    await expect(page.locator('#storybook-root .pk-change-footer').first()).toHaveCSS('display', 'flex')
    await showStory(page, neighbour.id, neighbour.rendered)
    const after = await pageStyles(page)
    expect((await pageRules(page)).filter(rule => !rules.includes(rule))).toEqual([])
    expect(after.length).toBe(before.length)
    expect(after.filter((style, index) => style !== before[index])).toEqual([])
  })
}
