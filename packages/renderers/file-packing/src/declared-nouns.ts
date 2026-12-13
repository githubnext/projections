import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/** The file-packing renderer's words for every kind repository-map emits: directories, files and symlinks. */
export const declaredNouns = {
  file: {singular: 'file', plural: 'files'},
  directory: {singular: 'directory', plural: 'directories'},
  symlink: {singular: 'symlink', plural: 'symlinks'},
  contains: false,
} as const satisfies DeclaredNouns
