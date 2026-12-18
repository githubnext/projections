import type {Meta, StoryObj} from '@storybook/react-vite'
import {EntityCard, Field, Fields, HttpRoute, Stack, ValueList, type ValueItem} from '@githubnext/projections-renderer-kit/react'
import {KitPanels, type KitView} from '../../src/kit-panels.js'

/**
 * A route as the request it answers (`HttpRoute`): its method in a pill, then its path. Every method, a path with
 * parameters and one too long for its room, in a card's list and as a card's name; an added route, a removed one and
 * one whose method changed, in the diff and each held pane, light and dark.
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

function RouteLabel({route}: {route: Route}) {
  return <HttpRoute method={route.method} path={route.path} was={route.was} />
}

const item = (key: string, route: Route, change?: ValueItem['change']): ValueItem => ({
  key,
  label: <RouteLabel route={route} />,
  ...(change === undefined ? {} : {change}),
})

/** A function card listing the routes it runs in, every method once. */
function MethodsCard() {
  return (
    <EntityCard id="fn:orders" label="orders.Store.Get" titleFont="code" kind="Function" selected={false} onSelect={noop}>
      <Fields>
        <Field name="Runs in">
          <ValueList label="Runs in" layout="stack" font="code" items={methods.map((route, index) => item(`m${index}`, route))} />
        </Field>
      </Fields>
    </EntityCard>
  )
}

/** A changed function card: a route added, one removed, one whose method changed, one unchanged. */
function ChangesCard() {
  const items = [
    item('added', {method: 'POST', path: '/api/exports'}, 'added'),
    item('removed', {method: 'DELETE', path: '/api/carts/{id}'}, 'removed'),
    item('method', {method: 'PATCH', was: 'PUT', path: '/api/orders/{id}'}, 'modified'),
    item('same', {method: 'GET', path: '/api/orders/{id}'}),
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
function RouteCard({route, status}: {route: Route; status?: 'added' | 'removed' | 'modified'}) {
  return (
    <EntityCard
      id={`route:${route.method} ${route.path}`}
      label={<RouteLabel route={route} />}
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

function Routes() {
  return (
    <Stack gap={3}>
      <MethodsCard />
      <ChangesCard />
      <RouteCard route={{method: 'POST', path: '/api/exports'}} status="added" />
      <RouteCard route={{method: 'DELETE', path: '/api/carts/{id}'}} status="removed" />
      <RouteCard route={{method: 'PATCH', was: 'PUT', path: '/api/orders/{id}'}} status="modified" />
      <RouteCard route={{method: 'GET', path: longPath}} />
    </Stack>
  )
}

const views: readonly KitView[] = ['diff', 'before', 'after']

export const Neutral: Story = {
  name: 'Neutral',
  render: () => <KitPanels views={views} render={() => <Routes />} />,
}
