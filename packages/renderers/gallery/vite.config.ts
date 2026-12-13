import {defineConfig} from 'vite'
import {rendererConfig} from '@githubnext/projections-renderer-sdk/vite'
import {accepts} from './src/accepts.js'
import {declaredNouns} from './src/declared-nouns.js'

export default defineConfig({
  ...rendererConfig({
    entry: 'src/main.tsx',
    name: 'gallery',
    accepts,
    title: 'Gallery',
    nouns: declaredNouns,
    handles: ['gallery'],
    comparisonModes: ['diff', 'side-by-side', 'animated'],
  }),
  esbuild: {jsx: 'automatic'},
})
