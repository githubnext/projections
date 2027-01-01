// The pull request comment's record of the comparison that wrote it, so the images step (pull-request-images.yml) adds
// images only to the comment its own comparison wrote, with the links that comment showed. No dependencies.

/**
 * The links a comment shows besides the comparison's own: its artifact, its viewers' artifact, and each projection's pull
 * request artifact by ID, and why each projection's pull request artifact that wasn't published this time wasn't
 * (`prArtifactsUnpublished`, by ID). The comment records them (comparisonIdentity), so the images step can show the comment again,
 * with its images, without them.
 * @typedef {{artifactUrl?: string, htmlArtifactUrl?: string, prArtifacts?: Record<string, string>, prArtifactsUnpublished?: Record<string, string>}} CommentLinks
 */

/**
 * The comment's record of the comparison that wrote it, on the line after its state: the workflow run that commented
 * (`run`), the pull request run it compared (`compared`) and its links, as base64url JSON. The images step adds images
 * only to the comment its own comparison wrote, so it never puts an older comparison's images on a newer one's comment.
 * @param {{run: string | number, compared: string | number, links?: CommentLinks}} identity
 */
export function comparisonIdentity({run, compared, links = {}}) {
  const encoded = Buffer.from(JSON.stringify(links)).toString('base64url')
  return `<!-- projections:comparison run=${run} compared=${compared} links=${encoded} -->`
}

/** What an earlier comment recorded of the comparison that wrote it (comparisonIdentity), or undefined. */
export function shownIdentity(body) {
  const [, run, compared, encoded] =
    /^<!-- projections:comparison run=(\d{1,20}) compared=(\d{1,20}) links=([\w-]*) -->$/mu.exec(String(body ?? '')) ?? []
  if (!run) return undefined
  try {
    const links = JSON.parse(Buffer.from(encoded, 'base64url').toString('utf8'))
    return {run, compared, links: links && typeof links === 'object' && !Array.isArray(links) ? links : {}}
  } catch {
    return {run, compared, links: {}}
  }
}
