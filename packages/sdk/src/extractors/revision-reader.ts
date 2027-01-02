// The reader a TypeScript project's analysis reads the examined revision's own files through, and the compiler host
// built over it reads them through too: the request's own, as every SDK reads a revision.
import {mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import path from 'node:path'
import type {ExtractorContext, RevisionReader} from '@githubnext/projections-typescript-support/api'
import {Request} from '../extractor/request.ts'

/** The private directory listings are written to, made the first time one is, and removed as the process exits. */
let listings: string | undefined

/** A file holding `files`, repository-relative, as the runner lists a revision's (`repository.files.file`). */
function listingOf(files: readonly string[]): string {
  if (listings === undefined) {
    const directory = mkdtempSync(path.join(tmpdir(), 'projections-listing-'))
    listings = directory
    process.once('exit', () => {
      rmSync(directory, {recursive: true, force: true})
    })
  }
  const file = path.join(mkdtempSync(path.join(listings, 'revision-')), 'files.json')
  writeFileSync(file, JSON.stringify(files))
  return file
}

/**
 * The revision reader for `context`: the request's (`Request.readText`, `exists`, `isDir` and `files`), as the runner
 * sent it when the helper kept it (`context.request`), or as `context.input` gives it: one of the revision's own files
 * or a declared build output, within the declared scope, never through a link, and from the runner's link-free copy
 * when the definition declares one. Without the runner's listing (`repository.files`), as when the helper runs on a
 * checkout itself or a context is built by hand, the files the context lists (`context.files`, the helper's listing:
 * Git's for a checkout, or the copy's) are the revision's own, so the reader and the helper agree on them.
 */
export function revisionReader(context: Pick<ExtractorContext, 'input' | 'request' | 'files'>): RevisionReader {
  const given = context.request ?? context.input
  const {repository} = given
  if (repository.files !== undefined || repository.mode === 'git-objects') return new Request(given)
  const project = repository.project ?? ''
  const names = context.files.map(file => (project ? `${project}/${file}` : file))
  return new Request({...given, repository: {...repository, files: {file: listingOf(names)}}})
}
