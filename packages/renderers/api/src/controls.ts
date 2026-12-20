import type {RendererControl} from '@githubnext/projections-renderer-sdk/protocol'

/** Offered when the comparison is classified: list only its breaking changes. */
export const apiControls = [
  {
    id: 'breakingOnly',
    label: 'Breaking only',
    description: 'Show only declarations whose change breaks consumers',
    type: 'toggle',
    default: false,
  },
] as const satisfies RendererControl[]
