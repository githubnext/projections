import type {Meta, StoryObj} from '@storybook/react-vite'
import {ChangeArrow, EntityCard, Field, Fields, Stack, ValueChange} from '@githubnext/projections-renderer-kit/react'
import {KitPanels} from '../../src/kit-panels.js'

/**
 * A change's arrow (`ChangeArrow`) and the replacements laid out with it (`Replacement`, as `ValueChange` and
 * `ValueText` draw a change on a line): `old → new` where both values fit, else the new value under the old after the
 * arrow turned down (↳), its stem where the old pill's bottom edge turns straight. Cards of two widths show both, as
 * pills and as text, in light and dark.
 */
const meta = {
  title: 'Renderer kit/Change arrows',
} satisfies Meta

export default meta
type Story = StoryObj<typeof meta>

const noop = () => undefined

const changes = [
  {name: 'version', before: '1.2.0', after: '1.3.0'},
  {name: 'handler', before: 'GetTodoItemsWithPaginationQuery', after: 'ListTodoItemsWithPaginationQuery'},
]

/** A card of `width` holding each change as pills and as text. */
function Changes({width}: {width: number}) {
  return (
    <div style={{width}}>
      <EntityCard
        id={`card:${width}`}
        label={`${width}px card`}
        selected={false}
        onSelect={noop}
        change={{status: 'modified'}}
        emphasis={1}
        mark="modified"
      >
        <Fields>
          {changes.flatMap(change =>
            (['pills', 'text'] as const).map(variant => (
              <Field key={`${change.name}-${variant}`} name={`${change.name} (${variant})`} font="code">
                <ValueChange layout="inline" font="code" variant={variant} before={change.before} after={change.after} />
              </Field>
            )),
          )}
        </Fields>
      </EntityCard>
    </div>
  )
}

export const Replacements: Story = {
  name: 'Replacements',
  render: () => (
    <KitPanels
      views={['diff']}
      render={() => (
        <Stack gap={3}>
          <Changes width={520} />
          <Changes width={260} />
        </Stack>
      )}
    />
  ),
}

/** `ChangeArrow` on its own, in each layout, beside the pill it points at. */
export const Arrows: Story = {
  name: 'ChangeArrow layouts',
  render: () => (
    <KitPanels
      views={['diff']}
      render={() => (
        <Stack gap={2}>
          {(['across', 'down'] as const).map(layout => (
            <div key={layout} style={{display: 'flex', alignItems: 'baseline', gap: 'var(--projections-space-1)'}}>
              <code>{layout}</code>
              {/* The arrow held in a box with the pill it points at, so it centres on that pill. */}
              <span style={{display: 'inline-flex', alignItems: 'baseline', gap: 'var(--projections-space-1)'}}>
                <ChangeArrow layout={layout} />
                <ins className="pk-change-pill" data-change="added">
                  <span className="pk-label">1.3.0</span>
                </ins>
              </span>
            </div>
          ))}
        </Stack>
      )}
    />
  ),
}
