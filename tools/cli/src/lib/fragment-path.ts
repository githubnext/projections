// Which files in changelog.d/ are changelog fragments, by path alone, with no dependencies, so CI's planner
// (ci-release.ts) can tell them from the directory's other files as changelog.ts does.

/** The files in changelog.d/ that aren't fragments: its guide and the credit lists the fold reads. */
export const notFragments = new Set(['README.md', 'credit.json', 'credit.schema.json'])

/** Whether a repository path is a fragment: a file directly in changelog.d/ that isn't one of its other files. */
export function isFragmentPath(path: string): boolean {
  const [directory, name, ...deeper] = path.split('/')
  return directory === 'changelog.d' && name !== undefined && deeper.length === 0 && !notFragments.has(name) && !name.startsWith('.')
}
