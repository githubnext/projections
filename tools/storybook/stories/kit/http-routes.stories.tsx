import type {Meta, StoryObj} from '@storybook/react-vite'
import {EntityCard, Field, Fields, HttpRoute, Stack, ValueList, type ValueItem} from '@githubnext/projections-renderer-kit/react'
import {KitPanels, type KitView} from '../../src/kit-panels.js'

/**
 * A route as the request it answers (`HttpRoute`): its method in a pill, then its path. Every method, a path with
 * parameters and one too long for its room, in a card's list and as a card's name; an added route, a removed one and
 * one whose method changed; neutral and tinted, in the diff and each held pane, light and dark.
 */
const meta = {
  title: 'Renderer kit/HTTP routes',
} satisfies Meta

export default meta
type Story = StoryObj<typeof meta>

const noop = () => undefined

interface Route {
  method: string
  path: string
  was?: string
}

const longPath = '/api/v2/organizations/{organizationId}/projects/{projectId}/environments/{environmentId}/deployments'

const methods: readonly Route[] = [
  {method: 'GET', path: '/api/orders/{id}'},
  {method: 'POST', path: '/api/orders'},
  {method: 'PUT', path: '/api/orders/{id}/address'},
  {method: 'PATCH', path: '/api/carts/{cartId}/items/{itemId}'},
  {method: 'DELETE', path: '/api/sessions/{id}'},
  {method: 'HEAD', path: '/healthz'},
  {method: 'OPTIONS', path: '/api/orders'},
  {method: 'GET', path: longPath},
]

function RouteLabel({route, tint}: {route: Route; tint: boolean}) {
  return <HttpRoute method={route.method} path={route.path} was={route.was} tint={tint} />
}

const item = (key: string, route: Route, tint: boolean, change?: ValueItem['change']): ValueItem => ({
  key,
  label: <RouteLabel route={route} tint={tint} />,
  ...(change === undefined ? {} : {change}),
})

/** A function card listing the routes it runs in, every method once. */
function MethodsCard({tint}: {tint: boolean}) {
  return (
    <EntityCard id="fn:orders" label="orders.Store.Get" titleFont="code" kind="Function" selected={false} onSelect={noop}>
      <Fields>
        <Field name="Runs in">
          <ValueList label="Runs in" layout="stack" font="code" items={methods.map((route, index) => item(`m${index}`, route, tint))} />
        </Field>
      </Fields>
    </EntityCard>
  )
}

/** A changed function card: a route added, one removed, one whose method changed, one unchanged. */
function ChangesCard({tint}: {tint: boolean}) {
  const items = [
    item('added', {method: 'POST', path: '/api/exports'}, tint, 'added'),
    item('removed', {method: 'DELETE', path: '/api/carts/{id}'}, tint, 'removed'),
    item('method', {method: 'PATCH', was: 'PUT', path: '/api/orders/{id}'}, tint, 'modified'),
    item('same', {method: 'GET', path: '/api/orders/{id}'}, tint),
  ]
  return (
    <EntityCard
      id="fn:payments"
      label="payments.Client.Charge"
      titleFont="code"
      kind="Function"
      selected={false}
      onSelect={noop}
      change={{status: 'modified'}}
      mark="modified"
      emphasis={1}
    >
      <Fields>
        <Field name="Runs in">
          <ValueList label="Runs in" layout="stack" font="code" items={items} />
        </Field>
      </Fields>
    </EntityCard>
  )
}

/** A route's own card, its route the name. */
function RouteCard({route, tint, status}: {route: Route; tint: boolean; status?: 'added' | 'removed' | 'modified'}) {
  return (
    <EntityCard
      id={`route:${route.method} ${route.path}`}
      label={<RouteLabel route={route} tint={tint} />}
      titleFont="code"
      kind="Route"
      icon="route"
      subtitle="orders.Handler.Get"
      subtitleFont="code"
      selected={false}
      onSelect={noop}
      {...(status === undefined ? {} : {change: {status}, mark: status, emphasis: 1})}
    />
  )
}

function Routes({tint}: {tint: boolean}) {
  return (
    <Stack gap={3}>
      <MethodsCard tint={tint} />
      <ChangesCard tint={tint} />
      <RouteCard tint={tint} route={{method: 'POST', path: '/api/exports'}} status="added" />
      <RouteCard tint={tint} route={{method: 'DELETE', path: '/api/carts/{id}'}} status="removed" />
      <RouteCard tint={tint} route={{method: 'PATCH', was: 'PUT', path: '/api/orders/{id}'}} status="modified" />
      <RouteCard tint={tint} route={{method: 'GET', path: longPath}} />
    </Stack>
  )
}

const views: readonly KitView[] = ['diff', 'before', 'after']

export const Neutral: Story = {
  name: 'Neutral',
  render: () => <KitPanels views={views} render={() => <Routes tint={false} />} />,
}

export const Tinted: Story = {
  name: 'Tinted by what the request does',
  render: () => <KitPanels views={views} render={() => <Routes tint />} />,
}
