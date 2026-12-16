// An in-memory stand-in for the parts of GitHub's Git database API that publish.mjs uses, for its tests and the
// Action's end-to-end check (test/e2e/), which runs it as a server: `node test/fake-github.mjs STATE_FILE` listens on a
// free port, prints its URL and writes what it holds to STATE_FILE as it answers each request, before the response.
import {createServer} from 'node:http'
import {fileURLToPath} from 'node:url'
import {gitBlobSha} from '../src/lib.mjs'
import {writeState} from './state-file.mjs'

/**
 * An in-memory stand-in for the parts of GitHub's Git database API that publish.mjs uses. `onRequest(response)` runs
 * once a request is handled and before its response is sent, so a client that has the response finds what the
 * request changed.
 */
export async function fakeGitHub({branches = {}, fail, repository = 'octo-org/delivery', pulls = {}, runs = {}, onRequest} = {}) {
  const blobs = new Map()
  const trees = new Map([['tree-0', new Map()]])
  const commits = new Map()
  const refs = new Map()
  for (const [branch, commit] of Object.entries(branches)) {
    commits.set(commit, {tree: 'tree-0', parents: []})
    refs.set(branch, commit)
  }
  let next = 1
  const requests = []
  const server = createServer(async (request, response) => {
    const chunks = []
    for await (const chunk of request) chunks.push(chunk)
    const body = chunks.length ? JSON.parse(Buffer.concat(chunks)) : undefined
    const url = new URL(request.url, 'http://localhost')
    const route = url.pathname.replace(`/repos/${repository}`, '')
    requests.push({method: request.method, route, body, authorization: request.headers.authorization})
    const reply = (status, value) => {
      onRequest?.(response)
      response.writeHead(status, {'content-type': 'application/json'})
      response.end(JSON.stringify(value ?? {}))
    }
    if (fail) return reply(fail)
    let match
    if (request.method === 'GET' && (match = /^\/actions\/runs\/(\d+)$/u.exec(route))) {
      return runs[match[1]] ? reply(200, runs[match[1]]) : reply(404)
    }
    if (request.method === 'GET' && route === '/pulls') {
      const head = url.searchParams.get('head')
      return reply(
        200,
        Object.values(pulls).filter(pull => `${pull.head?.repo?.owner?.login}:${pull.head?.ref}` === head),
      )
    }
    if (request.method === 'GET' && (match = /^\/pulls\/(\d+)$/u.exec(route))) {
      return pulls[match[1]] ? reply(200, pulls[match[1]]) : reply(404)
    }
    if (request.method === 'GET' && (match = /^\/git\/ref\/heads\/(.+)$/u.exec(route))) {
      const sha = refs.get(decodeURIComponent(match[1]))
      return sha ? reply(200, {object: {sha}}) : reply(404)
    }
    if (request.method === 'GET' && (match = /^\/contents\/(.+)$/u.exec(route))) {
      const tree = trees.get(commits.get(url.searchParams.get('ref'))?.tree)
      const blob = tree?.get(match[1].split('/').map(decodeURIComponent).join('/'))
      return blob ? reply(200, {sha: blob}) : reply(404)
    }
    if (request.method === 'GET' && (match = /^\/git\/commits\/(.+)$/u.exec(route))) {
      return reply(200, {tree: {sha: commits.get(match[1]).tree}})
    }
    if (request.method === 'POST' && route === '/git/blobs') {
      const bytes = Buffer.from(body.content, 'base64')
      const sha = gitBlobSha(bytes)
      blobs.set(sha, bytes)
      return reply(201, {sha})
    }
    if (request.method === 'POST' && route === '/git/trees') {
      const tree = new Map(body.base_tree ? trees.get(body.base_tree) : [])
      for (const entry of body.tree) tree.set(entry.path, entry.sha)
      const sha = `tree-${next++}`
      trees.set(sha, tree)
      return reply(201, {sha})
    }
    if (request.method === 'POST' && route === '/git/commits') {
      const sha = String(next++).padStart(40, '0')
      commits.set(sha, {tree: body.tree, parents: body.parents, message: body.message})
      return reply(201, {sha})
    }
    if (request.method === 'PATCH' && (match = /^\/git\/refs\/heads\/(.+)$/u.exec(route))) {
      refs.set(decodeURIComponent(match[1]), body.sha)
      return reply(200, {object: {sha: body.sha}})
    }
    if (request.method === 'POST' && route === '/git/refs') {
      refs.set(body.ref.replace(/^refs\/heads\//u, ''), body.sha)
      return reply(201, {object: {sha: body.sha}})
    }
    reply(404)
  })
  await new Promise(resolve => {
    server.listen(0, '127.0.0.1', resolve)
  })
  return {url: `http://127.0.0.1:${server.address().port}`, refs, commits, trees, blobs, requests, close: () => server.close()}
}

/** What a stand-in holds, as JSON: each branch's commit, and each commit's message, parents and files' blob IDs. */
export function fakeState(api) {
  return {
    refs: Object.fromEntries(api.refs),
    commits: Object.fromEntries(
      [...api.commits].map(([sha, commit]) => [sha, {...commit, files: Object.fromEntries(api.trees.get(commit.tree) ?? [])}]),
    ),
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [state, repository, branches] = process.argv.slice(2)
  if (!state || !repository) throw new Error('Usage: fake-github.mjs STATE_FILE OWNER/NAME [BRANCHES_JSON]')
  const api = await fakeGitHub({
    repository,
    branches: branches ? JSON.parse(branches) : {},
    onRequest: () => writeState(state, fakeState(api)),
  })
  writeState(state, fakeState(api))
  console.log(api.url)
}
