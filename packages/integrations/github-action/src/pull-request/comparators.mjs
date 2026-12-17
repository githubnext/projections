// How render.mjs compares a projection with a custom comparator: with the comparator file as the base commit has it,
// verified in the base artifact (or read from the repository for legacy runs). No dependencies.
import {readFileSync} from 'node:fs'
import path from 'node:path'
import {sha256} from '../lib.mjs'
import {comparatorCopy, comparatorLayout, writerProfile} from '../artifact.mjs'
import {comparatorFile, comparatorPath, comparatorsDirectory, sameDefinition, savedDocumentPath} from './lib.mjs'

/** render.mjs reports missing, damaged or unreadable saved documents. */
export function baseFile(inputs, entry) {
  if (entry?.status !== 'extracted' || typeof entry.path !== 'string' || !savedDocumentPath.test(entry.path)) return undefined
  try {
    const bytes = readFileSync(path.join(inputs, 'base', ...entry.path.split('/')))
    if (sha256(bytes) === entry.sha256) return comparatorFile(JSON.parse(bytes.toString('utf8')))
  } catch {
    // A failed document never selects a comparator.
    return undefined
  }
  return undefined
}

/** Check both archives independently. A repository path is a lookup key, never an archive filename. */
export function checkComparators(manifest, files) {
  const listed = new Map()
  const copies = new Set()
  if (manifest.version >= comparatorLayout.since) {
    if (
      !Array.isArray(manifest.projections) ||
      manifest.projections.length > writerProfile.projections ||
      files.size > writerProfile.files
    ) {
      throw new Error('Artifact exceeds the projection or file limit')
    }
    if (!Array.isArray(manifest.comparators) || manifest.comparators.length > writerProfile.projections) {
      throw new Error('Invalid comparator list')
    }
    for (const entry of manifest.comparators) {
      if (
        typeof entry?.path !== 'string' ||
        comparatorPath(entry.path) !== entry.path ||
        listed.has(entry.path) ||
        typeof entry.sha256 !== 'string' ||
        !/^[0-9a-f]{64}$/u.test(entry.sha256)
      ) {
        throw new Error('Invalid comparator entry')
      }
      const copy = comparatorCopy(entry.sha256)
      const bytes = files.get(copy)
      if (!bytes || bytes.length !== entry.bytes || bytes.length > comparatorLayout.maxBytes || sha256(bytes) !== entry.sha256) {
        throw new Error(`Comparator ${entry.path} doesn't match its manifest`)
      }
      copies.add(copy)
      listed.set(entry.path, entry)
    }
    for (const entry of manifest.projections ?? []) {
      if (entry.status !== 'extracted') continue
      if (entry.path !== `projections/${entry.id}.json` || !savedDocumentPath.test(entry.path)) throw new Error('Invalid extraction path')
      const bytes = files.get(entry.path)
      if (!bytes || sha256(bytes) !== entry.sha256) throw new Error(`Invalid extraction for ${entry.id}`)
      let custom
      try {
        custom = comparatorFile(JSON.parse(bytes.toString('utf8'))) !== undefined
      } catch {
        // render.mjs diagnoses unreadable documents without losing the other projections.
        continue
      }
      if (custom ? !listed.has(entry.comparator) : entry.comparator !== undefined) {
        throw new Error(`Invalid comparator reference for ${entry.id}`)
      }
    }
  }
  for (const name of files.keys()) {
    if (name.toLowerCase().startsWith(comparatorLayout.prefix) && !copies.has(name)) throw new Error(`Unlisted comparator ${name}`)
  }
}

/** Where resolve.mjs puts a comparator file's copy: named by its SHA-256. */
const copyPath = new RegExp(`^${comparatorsDirectory}/[0-9a-f]{64}\\.yaml$`, 'u')

/**
 * What decides how a projection's two saved documents (`sides`, base first) compare, given the comparator files
 * resolve.mjs read at the base commit (`plan.comparators`, copied under `inputs`): the `arguments` that give
 * `projections compare` its comparator file (none for the default or a built-in comparator), `redefines` when a custom
 * comparator's projection has another definition at the head, which is then shown alone, or the `problem` that left
 * its file unread. Either of those leaves `arguments` empty.
 * @returns {(sides: any[]) => {arguments: string[], redefines?: true, problem?: string}}
 */
export function comparatorJudge(plan, inputs, headManifest) {
  const comparators = new Map((plan.comparators ?? []).map(entry => [entry.file, entry]))
  const headCopies = new Map((headManifest?.comparators ?? []).map(entry => [entry.path, entry.sha256]))
  const heads = new Map((headManifest?.projections ?? []).map(entry => [entry.id, headCopies.get(entry.comparator)]))
  return sides => {
    if (!sides.some(document => comparatorFile(document) !== undefined)) return {arguments: []}
    if (!sameDefinition(...sides)) return {arguments: [], redefines: true}
    // One definition, so the base's comparator file is the head's too: its definition digest covers the file's bytes.
    const file = comparatorFile(sides[0])
    const entry = comparators.get(file)
    if (!entry) return {arguments: [], problem: `its comparator file ${file} wasn't read at the base commit`}
    if (entry.problem) return {arguments: [], problem: String(entry.problem)}
    const head = heads.get(sides[1]?.projection?.id)
    if (head && head !== entry.sha256) return {arguments: [], redefines: true}
    if (!copyPath.test(entry.path ?? '')) throw new Error(`The plan lists ${file}'s copy at ${entry.path}`)
    const copy = path.join(inputs, ...entry.path.split('/'))
    if (sha256(readFileSync(copy)) !== entry.sha256) throw new Error(`The copy of ${file} doesn't match the plan`)
    return {arguments: ['--comparator', copy]}
  }
}
