import type {DeclaredNouns} from '@githubnext/projections-sdk/renderer'

/** The kinds this renderer draws: the project's totals (a card, not counted) and its areas. */
export const declaredNouns: DeclaredNouns = {
  area: {singular: 'area', plural: 'areas'},
  project: {singular: 'project total', plural: 'project totals', summary: false},
}
