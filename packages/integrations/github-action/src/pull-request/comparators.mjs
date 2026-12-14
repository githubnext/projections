// How render.mjs compares a projection with a custom comparator: with the comparator file as the base commit has it,
// which resolve.mjs read from the repository (never from an artifact) and copied into the inputs. No dependencies.
import {readFileSync} from 'node:fs'
import path from 'node:path'
import {sha256} from '../lib.mjs'
import {comparatorFile, comparatorsDirectory, sameDefinition} from './lib.mjs'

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
export function comparatorJudge(plan, inputs) {
  const comparators = new Map((plan.comparators ?? []).map(entry => [entry.file, entry]))
  return sides => {
    if (!sides.some(document => comparatorFile(document) !== undefined)) return {arguments: []}
    if (!sameDefinition(...sides)) return {arguments: [], redefines: true}
    // One definition, so the base's comparator file is the head's too: its definition digest covers the file's bytes.
    const file = comparatorFile(sides[0])
    const entry = comparators.get(file)
    if (!entry) return {arguments: [], problem: `its comparator file ${file} wasn't read at the base commit`}
    if (entry.problem) return {arguments: [], problem: String(entry.problem)}
    if (!copyPath.test(entry.path ?? '')) throw new Error(`The plan lists ${file}'s copy at ${entry.path}`)
    const copy = path.join(inputs, ...entry.path.split('/'))
    if (sha256(readFileSync(copy)) !== entry.sha256) throw new Error(`The copy of ${file} doesn't match the plan`)
    return {arguments: ['--comparator', copy]}
  }
}
