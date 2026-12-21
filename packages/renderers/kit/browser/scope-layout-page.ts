// The scope layout page's script (scope-layout.spec.ts bundles it): a picture laid out for each scope in the background
// (`useLaidOutScope`), its layout made afresh in every render, as a renderer that lays out inline would.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {useLaidOutScope} from '../src/react/scope-layout.js'

/** What the test draws: the scope asked for, and the label of its layout once laid out. */
interface Drawn {
  scope: string
  label: string | undefined
}

declare global {
  var scopeLayout: {render: (drawn: Drawn) => void}
}

function View({scope, label}: Drawn) {
  const {layout, switching} = useLaidOutScope(scope, label === undefined ? undefined : {label})
  return h('div', {id: 'drawn', 'data-switching': String(switching)}, layout?.label ?? '')
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
flushSync(() => root.render(h(View, {scope: 'all', label: 'first'})))
globalThis.scopeLayout = {render: drawn => flushSync(() => root.render(h(View, drawn)))}
