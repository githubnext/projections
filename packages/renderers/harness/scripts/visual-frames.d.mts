import type {ComparisonMode} from '@githubnext/projections-renderer-sdk/protocol'

export interface VisualFrame {
  name: string
  load: {progress: number; highlighting?: number; comparisonMode?: ComparisonMode; pane?: 'before' | 'after'}
  seek?: number
}
export declare const visualWidths: number[]
export declare const visualThemes: ('light' | 'dark')[]
export declare function visualFrames(subject: 'extraction' | 'comparison', modes: readonly ComparisonMode[]): VisualFrame[]
