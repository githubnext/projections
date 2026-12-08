// The names and tables the helper reads package manifests with, from `src/manifest/rules.json`: the one statement of
// them, which the Rust statement of the manifest rules (`src/manifest`) reads too. `rules.schema.json` documents each.
export {default as rules} from '../manifest/rules.json' with {type: 'json'}

/** Whether `path` ends with one of `suffixes`. */
export const endsWithAny = (path: string, suffixes: readonly string[]): boolean => suffixes.some(suffix => path.endsWith(suffix))
