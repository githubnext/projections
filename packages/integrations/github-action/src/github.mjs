// A minimal client for the GitHub REST API, for the Action's scripts: JSON requests that throw with the response's
// status, and bounded downloads that never send the token past a redirect. No dependencies; Node 20 or later.

/** The REST API version requests ask for unless a client names another (`version`). */
const apiVersion = '2022-11-28'
/** The most redirects a download follows (artifact downloads redirect once, to blob storage). */
const maxRedirects = 3
/** The items a list reads per page: GitHub's most. */
export const pageSize = 100
/** The most characters of a failed request's answer an error quotes: GitHub's message and errors, never a whole page. */
export const maxErrorAnswer = 500
/** The most bytes of a failed request's answer read: maxErrorAnswer characters of UTF-8 at their longest. */
const maxErrorAnswerBytes = 4 * maxErrorAnswer
/** The longest a failed request's answer is read for: one that stalls never holds up the error. */
export const maxErrorAnswerMs = 2000

/** An error carrying the HTTP status GitHub answered with, and its answer (`answer`, shortened), which says why. */
export class GitHubError extends Error {
  /** @param {string} message @param {number} status @param {string} [answer] */
  constructor(message, status, answer = '') {
    super(answer ? `${message}: ${answer}` : message)
    this.status = status
    this.answer = answer
  }
}

/**
 * A failed response's body on one line, at most maxErrorAnswer characters of it, read no further than
 * maxErrorAnswerBytes and for no longer than maxErrorAnswerMs (the rest is cancelled, however long or slow it is);
 * empty when it can't be read. It ends with `…` when it is cut short.
 */
async function answerOf(response) {
  // A response without a body reads as an empty one.
  const reader = (response.body ?? new Blob().stream()).getReader()
  const chunks = []
  let size = 0
  let ended = false
  let late = false
  const stop = async () => {
    try {
      await reader.cancel()
    } catch {
      // A stream that can't be cancelled has nothing more to read.
    }
  }
  const timer = setTimeout(() => {
    late = true
    stop()
  }, maxErrorAnswerMs)
  try {
    while (size < maxErrorAnswerBytes) {
      const {done, value} = await reader.read()
      if (done) {
        ended = !late
        break
      }
      chunks.push(value)
      size += value.length
    }
  } catch {
    // An answer that can't be read says no more than its status.
  } finally {
    clearTimeout(timer)
    stop()
  }
  const text = Buffer.concat(chunks).subarray(0, maxErrorAnswerBytes).toString('utf8').replaceAll(/\s+/gu, ' ').trim()
  const cut = text !== '' && (!ended || text.length > maxErrorAnswer)
  return cut ? `${text.slice(0, maxErrorAnswer)}…` : text
}

/**
 * A client for one repository's API (`GITHUB_API_URL` and `GITHUB_REPOSITORY`) with `token`. Routes are relative to
 * the repository (`/pulls/1`); a full URL is requested as it is. `version` is the REST API version it asks for, for
 * endpoints only a newer one has (pull request artifacts).
 * @param {{api?: string, repository: string, token?: string, version?: string}} options
 */
export function gitHub({api = 'https://api.github.com', repository, token, version = apiVersion}) {
  if (!/^[\w.-]+\/[\w.-]+$/u.test(repository ?? '')) throw new Error(`Not a repository: ${repository}`)
  const base = `${api.replace(/\/+$/u, '')}/repos/${repository}`
  const headers = {
    ...(token ? {authorization: `Bearer ${token}`} : {}),
    accept: 'application/vnd.github+json',
    'x-github-api-version': version,
    'content-type': 'application/json',
  }
  const url = route => (/^https?:/u.test(route) ? route : `${base}${route}`)
  const describe = (init, route) => `${init.method ?? 'GET'} ${new URL(url(route)).pathname}`

  /** The JSON GitHub answers `route` with; undefined for 204 No Content. */
  async function request(route, init = {}) {
    const response = await fetch(url(route), {...init, headers})
    if (!response.ok) {
      throw new GitHubError(`GitHub returned ${response.status} for ${describe(init, route)}`, response.status, await answerOf(response))
    }
    return response.status === 204 ? undefined : response.json()
  }

  /** Every item of a paginated list, up to `limit` pages of pageSize; `key` names the array in an object response. */
  async function list(route, {key, limit = 10} = {}) {
    const items = []
    for (let page = 1; page <= limit; page++) {
      const separator = route.includes('?') ? '&' : '?'
      const value = await request(`${route}${separator}per_page=${pageSize}&page=${page}`)
      const batch = key ? value?.[key] : value
      if (!Array.isArray(batch)) throw new TypeError(`GitHub's answer to ${route} has no list`)
      items.push(...batch)
      if (batch.length < pageSize) break
    }
    return items
  }

  /**
   * The bytes at `route`, at most `limit` of them, asking for the media type `accept` (a file's raw contents, say). The
   * token goes only to the API: a redirect (to blob storage, say) is followed without it.
   */
  async function download(route, limit, {accept} = {}) {
    let target = url(route)
    let init = {headers: accept ? {...headers, accept} : headers, redirect: /** @type {const} */ ('manual')}
    for (let redirects = 0; ; redirects++) {
      const response = await fetch(target, init)
      if (response.status >= 300 && response.status < 400 && response.headers.get('location') && redirects < maxRedirects) {
        target = new URL(response.headers.get('location'), target).href
        init = {headers: {}, redirect: 'manual'}
        continue
      }
      if (!response.ok) {
        const where = new URL(url(route)).pathname
        throw new GitHubError(`GitHub returned ${response.status} for a download from ${where}`, response.status, await answerOf(response))
      }
      if (Number(response.headers.get('content-length') ?? 0) > limit) throw new Error(`The download from ${route} exceeds ${limit} bytes`)
      const chunks = []
      let size = 0
      for await (const chunk of response.body) {
        size += chunk.length
        if (size > limit) throw new Error(`The download from ${route} exceeds ${limit} bytes`)
        chunks.push(chunk)
      }
      return Buffer.concat(chunks)
    }
  }

  return {repository, request, list, download}
}
