#!/usr/bin/env node
// The default branch's Actions caches that a newer generation has replaced, for pull-request-caches.yml to delete.
//
//   gh api --paginate 'repos/OWNER/REPO/actions/caches?ref=refs/heads/main&per_page=100' --jq '.actions_caches[]' \
//     | node tools/scripts/cache-families.mjs     print the ids of the superseded caches, one a line
//
// Each save on main writes a new key: rust-cache a new one per build (about 2 GB each), setup-node and setup-dotnet one
// per lockfile, CodeQL one per commit. Only the newest of each family is restored, and the rest count against the
// repository's 10 GB until eviction, which removes the least recently used first, main's newest Rust caches among
// them. A family is a key without its trailing hashes, for the key shapes below alone: a key of any other shape is in
// no family, so it is never deleted as superseded.
import {fileURLToPath} from 'node:url'

/** The key shapes of the caches main saves, each with how to name its family. */
const FAMILIES = [
  // Swatinem/rust-cache: v0-rust-<shared key>-<OS>-<arch>-<environment hash>-<lockfile hash>.
  [/^(v0-rust-.+-(?:Linux|macOS|Darwin|Windows_NT)-(?:x64|arm64))-[0-9a-f]{8}-[0-9a-f]{8}$/u, match => match[1]],
  // CodeQL's overlay base database: codeql-overlay-base-database-<version>-<hash>-<language>-<CLI version>-<commit>….
  [/^codeql-overlay-base-database-\d+-[0-9a-f]{16}-([a-z+-]+?)-\d+\.\d+\.\d+-[0-9a-f]{40}/u, match => `codeql-overlay-${match[1]}`],
  // CodeQL's dependency caches: codeql-dependencies-<version>-<OS>-<language>-<hash>.
  [/^(codeql-dependencies-\d+-\w+-[a-z+-]+?)-[0-9a-f]{64}$/u, match => match[1]],
  // setup-node: node-cache-<OS>-<arch>-npm-<lockfile hash>.
  [/^(node-cache-\w+-\w+-npm)-[0-9a-f]{64}$/u, match => match[1]],
  // setup-dotnet: dotnet-cache-<OS>-<lock files' hash>.
  [/^(dotnet-cache-\w+)-[0-9a-f]{64}$/u, match => match[1]],
]

/** The family `key` belongs to, or undefined for a key of another shape. */
export function family(key) {
  for (const [pattern, name] of FAMILIES) {
    const match = pattern.exec(key)
    if (match) return name(match)
  }
  return undefined
}

/**
 * The caches among `caches` (`{id, key, ref, created_at}`, as the caches API lists them) that are on the default branch
 * (`ref`) and in a family with a newer one: every one of a family but its newest, oldest first.
 */
export function superseded(caches, ref = 'refs/heads/main') {
  const families = new Map()
  for (const cache of caches) {
    const name = cache.ref === ref ? family(cache.key) : undefined
    if (name) families.set(name, [...(families.get(name) ?? []), cache])
  }
  return [...families.values()]
    .flatMap(members => members.toSorted((a, b) => b.created_at.localeCompare(a.created_at)).slice(1))
    .toSorted((a, b) => a.created_at.localeCompare(b.created_at))
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const chunks = []
  for await (const chunk of process.stdin) chunks.push(chunk)
  // One JSON object a line, as `gh api --jq '.actions_caches[]'` prints them.
  const caches = Buffer.concat(chunks)
    .toString('utf8')
    .split('\n')
    .filter(line => line.trim())
    .map(line => JSON.parse(line))
  for (const cache of superseded(caches)) console.log(cache.id)
}
