// The reader a TypeScript project's analysis reads the examined revision's own files through, and the compiler host
// built over it reads them through too: the request's own, as every SDK reads a revision.
import type {ExtractorContext, RevisionReader} from '@githubnext/projections-typescript-support/api'
import {Request} from '../extractor/request.ts'

/** The folders holding `files`, `/`-separated, the project's own (`""`) included. */
function foldersOf(files: readonly string[]): Set<string> {
  const folders = new Set([''])
  for (const file of files) {
    for (let slash = file.indexOf('/'); slash >= 0; slash = file.indexOf('/', slash + 1)) folders.add(file.slice(0, slash))
  }
  return folders
}

/**
 * The revision reader for `context`: the request's (`Request.readText`, `exists`, `isDir` and `files`), as the runner
 * sent it when the helper kept it (`context.request`): one of the revision's own files or a declared build output,
 * within the declared scope, never through a link, and from the runner's link-free copy when the definition declares
 * one. A context built by hand has no such request, and its `input` may list nothing, so only the files it lists
 * (`context.files`) are the revision's, each still read as the request reads it.
 */
export function revisionReader(context: Pick<ExtractorContext, 'input' | 'request' | 'files'>): RevisionReader {
  if (context.request) return new Request(context.request)
  const request = new Request(context.input)
  const listed = new Set(context.files)
  const folders = foldersOf(context.files)
  return {
    files: () => [...listed],
    exists: relative => request.exists(relative) && (listed.has(relative) || folders.has(relative)),
    isDir: relative => request.isDir(relative) && folders.has(relative),
    readText: relative => {
      if (!listed.has(relative)) throw new Error(`${relative} is not one of the files the context lists`)
      return request.readText(relative)
    },
  }
}
