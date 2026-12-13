// Repository paths for the decomposable built-ins check.

// A repository is `{read(path), list(directory)}`: a file's text, or undefined; a directory's file
// names (not subdirectories), or undefined. Paths are repository-relative and '/'-separated.

export const parent = path => (path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '')

/** `path` with `.` and `..` segments resolved. */
export function normalize(path) {
  const parts = []
  for (const part of path.split('/')) {
    if (part === '..') parts.pop()
    else if (part && part !== '.') parts.push(part)
  }
  return parts.join('/')
}
