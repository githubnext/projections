import {expect, test} from '@playwright/test'
import {openStage, type EntitySample} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * Shared scales and orders (`sharedScale`, `sharedOrder`): the probe records a scaled mark's size by its scale, so the
 * endpoint checks can allow one factor per scale, and reads a list in the union's order canonically, so the same items
 * in another order read the same.
 */
test('the probe reads an ordered list in a canonical order and a scaled mark by its scale', async ({page}, testInfo) => {
  test.skip(testInfo.project.name !== 'chromium-desktop', 'The probe reads computed styles, the same in every engine.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'graph/npm-react-update', progress: 1, comparisonMode: 'diff'})
  await stage.frame.locator('.pk').evaluate(root => {
    const list = (order: string[], marked: boolean) =>
      `<ul ${marked ? 'data-projections-order' : ''}>${order
        .map(
          (name, index) =>
            `<li>${name}<span data-projections-scale="calls" style="display: block; width: ${(index + 1) * 40}px; height: 8px; background: linear-gradient(var(--projections-chart-1) ${(index + 1) * 20}%, transparent 0)"></span></li>`,
        )
        .join('')}</ul>`
    const probe = document.createElement('div')
    probe.innerHTML = `
      <div data-entity-id="probe:one">${list(['bash', 'grep'], true)}</div>
      <div data-entity-id="probe:two">${list(['grep', 'bash'], true)}</div>
      <div data-entity-id="probe:three">${list(['grep', 'bash'], false)}</div>`
    root.append(probe)
  })
  const samples = new Map((await stage.measure<EntitySample[]>('samples')).map(sample => [sample.id, sample]))
  const sample = (id: string) => {
    const found = samples.get(id)
    if (!found) throw new Error(`No sample of ${id}`)
    return found
  }
  const one = sample('probe:one')
  const two = sample('probe:two')
  const three = sample('probe:three')
  const across = (read: EntitySample) => {
    if (!read.across) throw new Error(`${read.id} reads no differently across revisions`)
    return read.across
  }
  // Across revisions the same items in either order read the same in an ordered list, and in their own order in another;
  // as drawn (for checks within one revision, such as step holds) each reads in its own order.
  expect(across(two).text).toBe(across(one).text)
  expect(across(two).paint).toBe(across(one).paint)
  expect(three.across?.text).not.toBe(across(one).text)
  expect(one.text).toBe('bash grep')
  expect(two.text).toBe('grep bash')
  // A scaled mark's gradient keeps its colours but not its lengths, which are recorded by scale with its box, in the
  // list's canonical order; as drawn, the gradient is whole.
  expect(across(one).paint).toContain('linear-gradient')
  expect(across(one).paint).toContain('#')
  expect(one.paint).toMatch(/linear-gradient\([^|]*20%/u)
  const sized = (read: EntitySample) => across(read).scaled.map(mark => [mark.scale, mark.size, mark.lengths[0]])
  expect(sized(one)).toEqual([
    ['calls', [40, 8], 20],
    ['calls', [80, 8], 40],
  ])
  expect(sized(two)).toEqual([
    ['calls', [80, 8], 40],
    ['calls', [40, 8], 20],
  ])
})
