import type {ColorMode} from '@githubnext/projections-renderer-sdk/protocol'

/** The color mode a story renders in: the toolbar's (`globals.colorMode`, declared in `.storybook/preview.tsx`). */
export const colorModeOf = (globals: Record<string, unknown>): ColorMode => (globals.colorMode === 'dark' ? 'dark' : 'light')
