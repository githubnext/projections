---
description: A Phoenix router as its route table (api/v0)
---

# Phoenix routes — `api/v0`

`phoenix-routes` describes the route table a Phoenix application's router
declares: one `route` entity per route, a `forward` per forwarded plug, a
`pipeline` per pipeline and a `live_session` per live session, and an
`unresolved` entity for each declaration it can't expand without compiling the
application. The [`api`](../../renderers/api/README.md) renderer lists them by
path, each with its signature: the controller or LiveView and its action, and
the helper name, pipelines, live session, host, options and conditions it has.

```json
{
  "id": "routes",
  "extractor": "phoenix-routes",
  "inputs": {"router": "apps/shop_web/lib/shop_web/router.ex"}
}
```

- `inputs.router`: a router file, or a list of them.
- Without it, every application's `lib/<app>_web/router.ex` at any depth, except
  under `deps/`, `_build/`, `test/` and the like. Each route's ID names its
  application's directory, so an umbrella's web applications can be listed
  together. A file's routers are the modules in it that use `Phoenix.Router` (or
  `use MyAppWeb, :router`); a file with none is an error.

## How routes are read

Projections evaluates the router's macros itself, with
[`elixir-support`](../elixir-support/README.md)'s reader, the way
`Phoenix.Router` evaluates them: no Elixir, Mix, dependencies or compile, and no
trust, so it is quick and works on every revision. `mix phx.routes` needs the
revision's dependencies fetched and the application compiled, which history
comparisons can't afford.

- The verb macros (`get`, `post`, `put`, `patch`, `delete`, `options`, `head`,
  `connect`, `trace`) and `match` (`:*` for every verb), with `as:`,
  `alias: false` and their other options (`private:`, `assigns:`, `log:`,
  `metadata:`), given as keywords or a list.
- `scope` with a path, an alias, options or all three (`path:`, `alias:`, `as:`,
  `host:`, and others kept as options): paths, aliases and helper prefixes join
  as `Phoenix.Router.Scope` joins them, `alias: false` and `as: false` reset
  them, and `host:` replaces the enclosing scope's hosts.
- `pipe_through`, appending pipelines or plug modules to the scope's, in order,
  and `pipeline` blocks, whose plugs (and the conditions they are under) are
  recorded once, on the pipeline.
- `resources` with `only:`, `except:`, `param:`, `name:`, `as:`, `alias:` and
  `singleton: true`: each action's routes in `Phoenix.Router.Resource`'s order
  (index, edit, new, show, create, update as PATCH and PUT, delete), and nested
  routes in a scope at the member path, named after the controller
  (`/customers/:customer_id/notes`).
- `live` (with or without an action) and `live_session` (its options recorded
  once, on it), and `forward` (its plug's options recorded as written).
- `if` and `unless` blocks, whose routes carry the condition as written (an
  `else` branch the negated one), and other macros' blocks, whose routes carry
  `within <macro>`.
- `for` over a literal list with no filters, expanded once per value: the
  variable can be a scope's path or interpolated in a route's path.

## What it can't see

- Other libraries' route macros (`live_dashboard`, `oban_dashboard`) are
  `unresolved` entities: the routes they add aren't expanded.
- Routes whose path, plug or options are computed (a module attribute, a
  function's result, a variable no literal loop binds) are `unresolved`, with
  the reason.
- A forwarded plug's own routes: the forward is one entity at its path.
- Plugs outside pipelines, and other Elixir in the router module, are
  `unresolved`; `use`, `import`, `alias`, `require` and function definitions are
  ignored.

## What the extraction contains

- `route`: identified by application, path and verb, `route:/orders/:id GET`
  (`route:apps/shop_web:/orders/:id GET` for an umbrella's application), so IDs
  order routes by path; a second route at the same verb and path is
  `route:/orders/:id GET #2`. Its label is `GET /orders/:id`. Data: `signature`,
  `verbs`, `path`, `target` (`controller`, `live` or `forward`), `module`,
  `action`, `name` (its helper, from `as:`), `pipelines`, `liveSession`,
  `hosts`, `options`, `conditions` and `router` (the router module).
- `forward`: identified by application and path (`forward:/mailbox`); its label
  is the path. Data as a route's, with the plug's options in `action`.
- `pipeline`: identified by application and name (`pipeline:browser`). Data:
  `signature` (its plugs joined with `→`), `plugs`, `conditions`, `router`.
- `live_session`: identified by application and name (`live_session:default`).
  Data: `signature` (its options), `options`, `conditions`, `router`.
- `unresolved`: identified by application, file and first line of source. Data:
  `signature` (the reason and conditions), `text`, `reason`, `conditions`,
  `router`.

Each item's evidence names its router file and line. Metadata records the
routers read, the number unresolved and the extraction's limitations.

## Tests

```sh
cargo test -p projections-extractor-phoenix-routes
```

The tests check the storefront fixture's route table against `Phoenix.Router`'s
own expansion rules, and keep the `api` renderer's Phoenix scenario
(`packages/renderers/api/fixtures/phoenix-{before,after}.json`) equal to this
extractor's output; `PROJECTIONS_UPDATE_GOLDEN=1` regenerates the golden files.
