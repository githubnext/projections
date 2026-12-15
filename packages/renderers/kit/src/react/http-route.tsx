// A route as the request it answers: its method in a pill, then its path (`HttpRoute`), `[GET] /api/orders/{id}`.
import {Fragment, type ReactNode} from 'react'
import {identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'
import {statusLabels} from '../emphasis.js'
import {useHeldPane} from './shell/frame.js'
import {Replacement} from './replacement.js'
import {markTags} from './value-mark.js'
import {httpMethodSeparator, httpMethodsOf} from '../http-routes.js'

/**
 * The methods a tinted pill colors, by what the request does: writes (POST, PUT, PATCH) and deletes. Reads (GET, HEAD,
 * OPTIONS, TRACE), CONNECT, ANY and any other method stay neutral.
 */
const tintedMethods: ReadonlySet<string> = new Set(['POST', 'PUT', 'PATCH', 'DELETE'])

/** The marks of a pill that `tint` colors: its tint, and a categorical color for the renderer checks. */
function tintAttributes(method: string, tint: boolean): Record<string, string> {
  return tint && tintedMethods.has(method) ? {'data-tint': '', 'data-projections-category': ''} : {}
}

/** One method's pill. A changed method is a change pill in its hue (struck through when it leaves), never tinted. */
function Verb({method, change, tint}: {method: string; change?: 'added' | 'removed'; tint: boolean}) {
  const Tag = (change && markTags[change]) ?? 'span'
  return (
    <Tag className="pk-http-verb" data-method={method} {...(change ? {'data-change': change} : tintAttributes(method, tint))}>
      <span className="pk-http-verb-text">{method}</span>
    </Tag>
  )
}

/**
 * A method's pills: one, or one for each method of a route several share (`POST|PUT`), side by side, their separator
 * said to assistive technology and kept in the text.
 */
function Verbs({method, change, tint}: {method: string; change?: 'added' | 'removed'; tint: boolean}) {
  const methods = httpMethodsOf(method)
  if (methods.length === 1) return <Verb method={method} tint={tint} {...(change ? {change} : {})} />
  return (
    <span className="pk-http-verbs">
      {methods.map((each, index) => (
        <Fragment key={each}>
          {index > 0 && <span className="sr-only">{httpMethodSeparator}</span>}
          <Verb method={each} tint={tint} {...(change ? {change} : {})} />
        </Fragment>
      ))}
    </span>
  )
}

/** Props of `HttpMethod`. */
export interface HttpMethodProps {
  /** The request method, as extracted (`GET`), or the methods a route shares (`POST|PUT`), a pill each. */
  method: string
  /** The method before, when it changed: drawn as the old pill struck through, an arrow, then the new one. */
  was?: string | undefined
  /**
   * Colors the pill by what the request does: writes (POST, PUT, PATCH) indigo and deletes pink, from the categorical
   * palette, which avoids the change hues; reads stay neutral. Off (the default), every method is one neutral pill.
   */
  tint?: boolean
}

/**
 * A request method in a pill, as a route leads with it (`HttpRoute` composes it with the path): a neutral fill, or with
 * `tint` a soft one in the hue of what the request does. It never takes its item's change hue. In an added item it
 * stays as it is; in a removed one (struck text, `pk-diff-text`, or a removed `ValueMark`) it follows the text around
 * it, its method struck through and muted on a faint neutral veil, its tint set aside. A method that changed (`was`) is
 * its old pill struck through, the kit's change arrow and its new pill (`Replacement`), each a change pill, said in
 * words; a held pane shows its own side's method alone.
 */
export function HttpMethod({method, was, tint = false}: HttpMethodProps): ReactNode {
  const pane = useHeldPane()
  if (was === undefined || was === method) return <Verbs method={method} tint={tint} />
  if (pane === 'before') return <Verbs method={was} tint={tint} />
  if (pane === 'after') return <Verbs method={method} tint={tint} />
  return (
    <>
      <span className="sr-only">
        {statusLabels.modified}: method {was} to {method},{' '}
      </span>
      <Replacement was={<Verbs method={was} change="removed" tint={tint} />} now={<Verbs method={method} change="added" tint={tint} />} />
    </>
  )
}

/** Props of `HttpRoute`. */
export interface HttpRouteProps extends HttpMethodProps {
  /** The path the route answers, as extracted (`/api/orders/{id}`). */
  path: string
}

/**
 * A route as the request it answers: its method in a pill (`HttpMethod`), then its path in the code font on one line,
 * cut short with an ellipsis where it is wider than its room, the whole route in its tooltip (in a held pane, as that
 * side has it). Its own change (added,
 * removed) is its container's (a `ValueList` item's, an `EntityCard`'s mark): the path takes it as the text around it
 * does, struck through when removed, and the pill keeps clear of its hue. Parse a route's label with
 * `parseHttpRoute`.
 */
export function HttpRoute({method, path, was, tint = false}: HttpRouteProps) {
  const shown = useHeldPane() === 'before' && was !== undefined ? was : method
  return (
    <span className="pk-http-route" title={`${shown} ${path}`}>
      <HttpMethod method={method} was={was} tint={tint} />
      <span className="pk-http-path pk-truncate" {...identifierAttributes}>
        {path}
      </span>
    </span>
  )
}
