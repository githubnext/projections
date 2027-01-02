// `feedback`: drafts a GitHub issue about friction with this repository's tooling, and files it only with --submit.
import {spawnSync} from 'node:child_process'
import {homedir} from 'node:os'
import {TOOLS} from '../lib/gates.ts'
import {buildDraft, currentOs, FEEDBACK_LABEL, repositorySlug, similarity, type FeedbackInput} from '../lib/feedback.ts'
import {git, onPath, probe, readJson} from '../lib/repo.ts'
import {UsageError} from './work/change-set.ts'
import {duplicateSimilarity, ghTimeoutMs, similarIssuesShown, twoDecimalPlaces} from '../constants.ts'
import {arrayOf, either, isNumber, isString, optional, parseJson, shape} from '../lib/guards.ts'

/** `gh issue list --json number,title,url`. */
const isIssueList = arrayOf(shape({number: isNumber, title: isString, url: isString}))
const isLabelList = arrayOf(shape({name: isString}))

/** The package.json fields feedback reads: the version and where the repository is. */
const isManifest = shape({version: optional(isString), repository: optional(either(isString, shape({url: optional(isString)})))})

/** The repository issues go to: tools' package.json `repository`, the root's, then the git remote. */
export function feedbackRepository(root: string): string {
  const slug =
    repositorySlug(readJson(root, 'tools/cli/package.json', isManifest)?.repository) ??
    repositorySlug(readJson(root, 'package.json', isManifest)?.repository) ??
    repositorySlug(git(root, ['remote', 'get-url', 'origin']))
  if (!slug) throw new UsageError('No GitHub repository found', 'Set `repository` in package.json or add an origin remote')
  return slug
}

function gh(root: string, args: string[]): {ok: boolean; stdout: string; stderr: string} {
  const result = spawnSync('gh', args, {cwd: root, encoding: 'utf8', timeout: ghTimeoutMs})
  return {ok: result.status === 0, stdout: text(result.stdout), stderr: text(result.stderr)}
}

export type FeedbackOptions = FeedbackInput & {submit?: boolean | undefined; comment?: number | undefined}

export function feedbackReport(root: string, options: FeedbackOptions) {
  if (!options.summary.trim()) {
    throw new UsageError('Describe the friction in one line', `${TOOLS} feedback "tools check --affected skipped the docs gate silently"`)
  }
  const repository = feedbackRepository(root)
  const branch = git(root, ['rev-parse', '--abbrev-ref', 'HEAD'])
  const commit = git(root, ['rev-parse', '--short', 'HEAD'])
  const draft = buildDraft(
    options,
    {
      tools: readJson(root, 'tools/cli/package.json', isManifest)?.version ?? 'unknown',
      os: currentOs(),
      node: process.version,
      rust: probe(root, ['rustc', '--version']),
      ref: commit ? `${branch ?? 'detached'} @ ${commit}` : undefined,
    },
    {repository, root, home: homedir()},
  )
  const preview = {title: draft.title, labels: draft.labels, body: draft.body}
  if (!options.submit) {
    return {
      status: 'draft' as const,
      repository,
      draft: preview,
      url: draft.url,
      next: [
        `${TOOLS} feedback ${JSON.stringify(options.summary)} --submit  — files it (asks gh, or prints the URL)`,
        'Open the URL to file it in a browser',
      ],
    }
  }
  const ready = onPath('gh') && gh(root, ['auth', 'status', '--hostname', 'github.com']).ok
  if (!ready) {
    return {
      status: 'url' as const,
      repository,
      draft: preview,
      url: draft.url,
      reason: 'gh is not installed or not authenticated',
      next: ['Open the URL to file the issue', 'gh auth login, then submit again'],
    }
  }
  if (options.comment !== undefined) {
    const commented = gh(root, ['issue', 'comment', String(options.comment), '--repo', repository, '--body', draft.body])
    if (!commented.ok) throw new UsageError(`gh issue comment failed: ${commented.stderr.trim().split('\n').pop()}`)
    return {status: 'commented' as const, repository, issue: options.comment, url: commented.stdout.trim(), next: [`${TOOLS} context`]}
  }
  const listed = gh(root, [
    'issue',
    'list',
    '--repo',
    repository,
    '--state',
    'open',
    '--label',
    FEEDBACK_LABEL,
    '--search',
    options.summary,
    '--json',
    'number,title,url',
    '--limit',
    '10',
  ])
  const open = listed.ok ? parseJson(listed.stdout || '[]', isIssueList, '`gh issue list --json number,title,url`') : []
  const similar = open
    .map(issue => ({...issue, similarity: Math.round(similarity(issue.title, draft.title) * twoDecimalPlaces) / twoDecimalPlaces}))
    .filter(issue => issue.similarity >= duplicateSimilarity)
    .toSorted((a, b) => b.similarity - a.similarity)
  if (similar.length) {
    return {
      status: 'duplicate?' as const,
      repository,
      similar: similar.slice(0, similarIssuesShown),
      draft: preview,
      next: [
        `${TOOLS} feedback ${JSON.stringify(options.summary)} --submit --comment ${similar[0]?.number}  — add this as a comment instead`,
        'Reword the summary if it is a different problem',
      ],
    }
  }
  const hasLabel = !lacksLabel(gh(root, ['label', 'list', '--repo', repository, '--search', FEEDBACK_LABEL, '--json', 'name']))
  const create = (labels: boolean) =>
    gh(root, [
      'issue',
      'create',
      '--repo',
      repository,
      '--title',
      draft.title,
      '--body',
      draft.body,
      ...(labels ? ['--label', FEEDBACK_LABEL] : []),
    ])
  const created = create(hasLabel)
  const note = hasLabel ? undefined : `The ${FEEDBACK_LABEL} label doesn't exist in ${repository}; filed without it.`
  if (!created.ok) {
    return {
      status: 'url' as const,
      repository,
      draft: preview,
      url: draft.url,
      reason: `gh issue create failed: ${created.stderr.trim().split('\n').pop()}`,
      next: ['Open the URL to file the issue'],
    }
  }
  return {status: 'filed' as const, repository, url: created.stdout.trim(), ...(note ? {note} : {}), next: [`${TOOLS} context`]}
}

/**
 * Whether the repository lacks the feedback label, from what `gh label list --json name` gave (`labelled`), asked
 * before filing rather than told from the words gh refuses a label in. Only a list gh gave without it says so: when
 * asking failed, the issue is filed with the label, as the repository has it.
 */
export function lacksLabel(labelled: {ok: boolean; stdout: string}): boolean {
  if (!labelled.ok) return false
  else return !parseJson(labelled.stdout || '[]', isLabelList, '`gh label list --json name`').some(label => label.name === FEEDBACK_LABEL)
}

/** A spawned process's output: null, whatever Node's types say, when it couldn't start. */
function text(output: string | null): string {
  return output ?? ''
}
