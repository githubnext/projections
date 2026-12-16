// The invariant that a CI job projects only the commit it checked out (AGENTS.md#invariants,
// docs/design/local-execution.md#ci-and-the-base-side), guarded statically over the Action's commands: each
// action.yml's steps, every script they run, with what those import, and the actions they use. End to end, test/e2e/
// runs the Action on a depth-1 checkout of one commit with no remote or refs, and checks that it projected that commit
// alone.
//
// The project command (the root action.yml, `githubnext/projections@v0`) is the producer, and pure: it checks out,
// fetches and reads no commit but the one the job checked out, compares nothing, looks up no other run and writes
// nothing but its own artifact, attestation and SARIF. The other commands (publish/, and the consumers that download
// the artifacts of separate runs and compare them) may compare and write, but never check out, fetch or extract a
// commit either.
import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import ts from 'typescript'

const root = fileURLToPath(new URL('../../../../', import.meta.url))

const invariant = `A CI job projects only the commit it checked out, in the job that built, linted and tested it, since a projection can \
depend on that job's build output and environment, and then publishes its extractions as an artifact. Comparing commits \
and integrating with pull requests belong to a separate, event-triggered consumer that only combines artifacts and never \
checks out or extracts another commit. Another commit (the merge base, say) wasn't built or set up by this job, so \
extracting it here could be wrong, or fail for reasons unrelated to the pull request. See \
docs/design/local-execution.md#ci-and-the-base-side and AGENTS.md#invariants. If a match has nothing to do with another \
commit, add it to \`allowed\` in packages/integrations/github-action/test/own-commit.test.mjs with the reason.`

/** What the Action's steps and scripts must not do, each a pattern over one line of code. */
const rules = [
  {
    id: 'git',
    what: 'runs Git, which could fetch, check out or read another commit',
    pattern: /['"\x60]git['"\x60]|(?:^|[\s;&|(\x60'"])git\s+[a-z]/u,
  },
  {
    id: 'checkout',
    what: 'checks out a commit or asks for history (the workflow checks out; the Action reads what is on disk)',
    pattern: /actions\/checkout|fetch-depth|\b(?:checkout|switch|worktree)\b/u,
  },
  {id: 'compare', what: 'compares commits, which is for consumers of the artifact', pattern: /\bcompare\b/iu},
  {
    id: 'other-runs',
    what: "looks up another run or downloads its artifact, so the outcome would depend on more than this job's commit",
    pattern: /download-artifact|\brun\W+download\b|\/actions\/(?:runs|artifacts)\b|--ci\b|--artifact\b/u,
  },
  {
    id: 'revision',
    what: 'names a revision other than the checked-out commit: a range, a relative or symbolic ref, or a flag for another side',
    pattern:
      /[\w^~}]\.\.\.?[\w$^~{]|\}[\^~]|['"\x60][\w./-]+[\^~]\d*['"\x60]|\b(?:FETCH_|ORIG_|MERGE_)?HEAD\b|--(?:from|to|base|head|parity)\b/u,
  },
  {id: 'merge-base', what: 'reads the merge base', pattern: /merge[-_ ]?base/iu},
  {
    id: 'writes',
    what: 'writes to the repository, a pull request or a release, which is for the publish and comment commands',
    pattern:
      /method:\s*['"](?:POST|PATCH|PUT|DELETE)['"]|\bgh\s+(?:api|pr|issue|release\s+(?:create|upload|edit|delete))\b|\bgit\s+push\b/u,
  },
  {
    id: 'extract',
    what: "extracts a commit, which only the project command does, and only the job's own",
    pattern: /(?<!function )\bcliArguments\(|\bcollect\.mjs\b|['"](?:extract|--in-place)['"]/u,
  },
  {
    id: 'other-commit',
    what: "reads the event's base, head or before commit, or another commit through the API",
    pattern:
      /\.(?:base|head)\??\.sha\b|subject\.(?:base|head)\b|\b(?:base|head)_ref\b|\bevent\??\.before\b|[?&]ref=|\/git\/commits\/|\/commits\//u,
  },
]

/**
 * Lines that match a rule without touching another commit, by file, a piece of the line and the rules it may match.
 * Keep each reason: an entry that no longer matches fails, so this list only shrinks.
 */
const allowed = [
  {
    file: 'packages/integrations/github-action/src/lib.mjs',
    line: 'const base = pull?.base?.sha',
    rules: ['other-commit'],
    reason: "The event's base commit is recorded in the manifest's subject as metadata, never extracted.",
  },
  {
    file: 'packages/integrations/github-action/src/lib.mjs',
    line: 'const head = pull?.head?.sha',
    rules: ['other-commit'],
    reason: "The event's head commit is recorded in the manifest's subject as metadata, never extracted.",
  },
  {
    file: 'packages/integrations/github-action/src/lib.mjs',
    line: 'base: subject.base, head: subject.head, revision: subject.revision',
    rules: ['other-commit'],
    reason: 'The manifest records the pull request the merge commit came from, so consumers can find the other side.',
  },
  {
    file: 'packages/integrations/github-action/src/lib.mjs',
    line: 'const compare =',
    rules: ['compare'],
    reason: "The summary's advice on comparing, printed for a person, never run.",
  },
  {
    file: 'packages/integrations/github-action/src/lib.mjs',
    line: 'To compare it with the base branch commit it merged into',
    rules: ['git', 'compare', 'other-runs', 'revision'],
    reason: 'Advice the summary prints for a person to run in their own clone, where comparing is a consumer’s job; never run.',
  },
  {
    file: 'packages/integrations/github-action/src/lib.mjs',
    line: 'To compare it with its parent',
    rules: ['compare', 'other-runs', 'revision'],
    reason: 'Advice the summary prints for a person to run in their own clone, where comparing is a consumer’s job; never run.',
  },
  {
    file: 'packages/integrations/github-action/src/lib.mjs',
    line: 'It reuses this run',
    rules: ['compare'],
    reason: 'Prints the advice above.',
  },
  {
    file: 'packages/integrations/github-action/src/snapshot.mjs',
    line: "'show', '--from', document",
    rules: ['revision'],
    reason: "`show --from` draws this run's own saved extraction document; it names a file, not a revision.",
  },
  {
    file: 'packages/integrations/github-action/src/publish.mjs',
    line: '?ref=',
    rules: ['other-commit'],
    reason: 'Reads the branch publish commits the snapshots to, to skip unchanged images; nothing is extracted from it.',
  },
  {
    file: 'packages/integrations/github-action/src/publish.mjs',
    line: '/git/commits/',
    rules: ['other-commit'],
    reason: 'Appends a commit to the branch publish commits the snapshots to; nothing is extracted from it.',
  },
  {
    file: 'packages/integrations/github-action/src/publish.mjs',
    line: "method: 'POST'",
    rules: ['writes'],
    commands: ['project'],
    reason: 'The deprecated snapshots-commit and snapshots-branch inputs, until they are removed; the publish command replaces them.',
  },
  {
    file: 'packages/integrations/github-action/src/publish.mjs',
    line: "method: 'PATCH'",
    rules: ['writes'],
    commands: ['project'],
    reason: 'The deprecated snapshots-commit input, until it is removed; the publish command replaces it.',
  },
  {
    file: 'packages/integrations/github-action/src/comment.mjs',
    line: "method: '",
    rules: ['writes'],
    commands: ['project'],
    reason: 'The deprecated comment input, until it is removed; the comment command replaces it.',
  },
  {
    file: 'packages/integrations/github-action/src/publish-target.mjs',
    line: '/compare`',
    rules: ['compare'],
    commands: ['project'],
    reason: "Where publish commits the compare command's images; the project command compares nothing.",
  },
  {
    file: 'packages/integrations/github-action/src/publish.mjs',
    line: 'workflow_run: await request(',
    rules: ['other-runs'],
    commands: ['project'],
    reason: "The publish command's run-id: the compared pull request run, which the project command never passes.",
  },
  {
    file: 'packages/integrations/github-action/src/publish.mjs',
    line: 'pull.head?.sha !== run.head_sha',
    rules: ['other-commit'],
    commands: ['project'],
    reason: "Checks the pull request publish commits a workflow run's snapshots for is that run's; nothing is read or extracted.",
  },
  {
    file: 'packages/integrations/github-action/src/publish-target.mjs',
    line: 'subject.head !==',
    rules: ['other-commit'],
    commands: ['project'],
    reason: "Checks the snapshots publish commits are of the event's own pull request head; nothing is read or extracted.",
  },
  {
    file: 'packages/integrations/github-action/src/publish-target.mjs',
    line: 'pull?.head?.sha',
    rules: ['other-commit'],
    commands: ['project'],
    reason: "Checks the snapshots publish commits are of the event's own pull request; nothing is read or extracted.",
  },
]

/**
 * The Action's commands, each an action.yml, and the rules each keeps. Every command keeps away from Git, checkouts
 * and the merge base; the project command, which projects, keeps every rule but extract, and uses only the actions
 * named here. The others never extract.
 */
const commands = {
  project: {
    file: 'action.yml',
    rules: ['git', 'checkout', 'compare', 'other-runs', 'revision', 'merge-base', 'other-commit', 'writes'],
    uses: {
      'actions/upload-artifact': "Uploads this run's own extractions and snapshots as artifacts.",
      'actions/attest': "Attests this run's own artifact manifest, with attest: true.",
      'github/codeql-action/upload-sarif': "Uploads this commit's structural verification to code scanning, with sarif: true.",
    },
  },
  publish: {file: 'publish/action.yml', rules: ['git', 'checkout', 'merge-base', 'extract']},
  compare: {file: 'compare/action.yml', rules: ['git', 'checkout', 'merge-base', 'extract']},
  comment: {file: 'comment/action.yml', rules: ['git', 'checkout', 'merge-base', 'extract']},
  artifact: {file: 'artifact/action.yml', rules: ['git', 'checkout', 'merge-base', 'extract']},
  plan: {file: '.github/actions/pull-request-plan/action.yml', rules: ['git', 'checkout', 'merge-base', 'extract', 'writes']},
}

/**
 * A script's text with its comments blanked out, line breaks kept, so prose about the invariant can name what it
 * forbids while code beside a comment is still read. The parser finds the comments, so none hides in a string.
 */
function withoutComments(text) {
  const source = ts.createSourceFile('action.mjs', text, ts.ScriptTarget.Latest)
  const ranges = new Map()
  function visit(node) {
    for (const range of [
      ...(ts.getLeadingCommentRanges(text, node.getFullStart()) ?? []),
      ...(ts.getTrailingCommentRanges(text, node.getEnd()) ?? []),
    ]) {
      ranges.set(range.pos, range.end)
    }
    ts.forEachChild(node, visit)
  }
  visit(source)
  for (const range of ts.getLeadingCommentRanges(text, source.endOfFileToken.getFullStart()) ?? []) ranges.set(range.pos, range.end)
  let blanked = text
  for (const [pos, end] of ranges) {
    blanked = blanked.slice(0, pos) + blanked.slice(pos, end).replaceAll(/[^\r\n]/gu, ' ') + blanked.slice(end)
  }
  return blanked
}

/** Lines of code, without comments, so prose about the invariant can name what it forbids. */
function codeLines(file, text) {
  if (file.endsWith('.yml') || file.endsWith('.yaml')) {
    const lines = text.split(/\r?\n/u).map((content, index) => ({file, number: index + 1, content}))
    // Only the steps: the inputs' and outputs' descriptions above them are prose for people.
    const start = lines.findIndex(line => /^runs:/u.test(line.content))
    return lines.slice(start).filter(line => !/^\s*#/u.test(line.content))
  }
  return withoutComments(text)
    .split(/\r?\n/u)
    .map((content, index) => ({file, number: index + 1, content}))
    .filter(line => line.content.trim())
}

/**
 * The CLI's commands that extract, in a script's argument arrays: `show` but for `show --from` (which draws a saved
 * document), and `compare` but for `compare --before-extraction … --after-extraction …` (which compares saved
 * extractions). Each is reported at the line of its command, as rule `extract`.
 */
function extractingCommands(file, text) {
  if (file.endsWith('.yml') || file.endsWith('.yaml')) return []
  const source = ts.createSourceFile('action.mjs', text, ts.ScriptTarget.Latest, true)
  const found = []
  function visit(node) {
    if (ts.isArrayLiteralExpression(node)) {
      const strings = new Set(node.elements.filter(element => ts.isStringLiteralLike(element)).map(element => element.text))
      const command = node.elements.find(element => ts.isStringLiteralLike(element) && ['show', 'compare'].includes(element.text))
      const saved = {show: ['--from'], compare: ['--before-extraction', '--after-extraction']}[command?.text]
      if (command && !saved.every(flag => strings.has(flag))) {
        const number = source.getLineAndCharacterOfPosition(command.getStart()).line + 1
        found.push({
          file,
          number,
          content: text.split(/\r?\n/u)[number - 1],
          rule: 'extract',
          what: `runs \`${command.text}\` on a revision, which extracts it, rather than on saved documents`,
        })
      }
    }
    ts.forEachChild(node, visit)
  }
  visit(source)
  return found
}

/** Every rule a file's code lines match. */
function findings(file, text) {
  return [
    ...codeLines(file, text).flatMap(line =>
      rules.filter(rule => rule.pattern.test(line.content)).map(rule => ({...line, rule: rule.id, what: rule.what})),
    ),
    ...extractingCommands(file, text),
  ]
}

/** The relative modules a script loads: static, re-exported, side-effect and dynamic imports alike. */
function relativeImports(text) {
  const source = ts.createSourceFile('action.mjs', text, ts.ScriptTarget.Latest)
  const imports = []
  function visit(node) {
    let specifier
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) specifier = node.moduleSpecifier
    else if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword) specifier = node.arguments[0]
    if (specifier && ts.isStringLiteralLike(specifier) && /^\.{1,2}\//u.test(specifier.text)) imports.push(specifier.text)
    ts.forEachChild(node, visit)
  }
  visit(source)
  return imports
}

/**
 * A command's action.yml, the scripts its steps run (`$GITHUB_ACTION_PATH/…`), with every module they import, and the
 * action.yml of each action of this repository its steps use (`$/…`), relative to the repository root; and the other
 * actions they use (`owner/name[/path]`).
 */
function actionFiles(action) {
  const files = []
  const uses = new Set()
  const queue = [action]
  while (queue.length) {
    const file = path.posix.normalize(queue.shift())
    if (files.includes(file)) continue
    files.push(file)
    const text = readFileSync(path.join(root, file), 'utf8')
    if (file.endsWith('action.yml')) {
      const directory = path.posix.dirname(file)
      for (const [, script] of text.matchAll(/\$GITHUB_ACTION_PATH\/([\w./-]+\.m?js)/gu)) queue.push(path.posix.join(directory, script))
      for (const [, local] of text.matchAll(/^\s*(?:-\s+)?uses:\s*\$\/([\w./-]+)/gmu)) queue.push(path.posix.join(local, 'action.yml'))
      for (const [, name] of text.matchAll(/^\s*(?:-\s+)?uses:\s*([\w.-]+\/[\w./-]+)@/gmu)) uses.add(name)
    } else {
      for (const specifier of relativeImports(text)) queue.push(path.posix.join(path.posix.dirname(file), specifier))
    }
  }
  return {files, uses: [...uses]}
}

const allows = (finding, command) => entry =>
  entry.file === finding.file &&
  finding.content.includes(entry.line) &&
  entry.rules.includes(finding.rule) &&
  (entry.commands ?? [command]).includes(command)

/** Everything a command's files do that its rules forbid, but for what `allowed` excuses. */
function violations(command) {
  const {file, rules: kept} = commands[command]
  const found = actionFiles(file).files.flatMap(source =>
    findings(source, readFileSync(path.join(root, source), 'utf8')).filter(finding => kept.includes(finding.rule)),
  )
  return {found, violations: found.filter(finding => !allowed.some(allows(finding, command)))}
}

test('the guard finds each command and the scripts and actions it runs', () => {
  const {files, uses} = actionFiles('action.yml')
  for (const file of [
    'action.yml',
    'packages/integrations/github-action/src/collect.mjs',
    'packages/integrations/github-action/src/lib.mjs',
  ]) {
    assert.ok(files.includes(file), `${file} is not among ${files.join(', ')}`)
  }
  assert.ok(uses.includes('actions/upload-artifact'), uses.join(', '))
  assert.ok(actionFiles('publish/action.yml').files.includes('packages/integrations/github-action/src/publish.mjs'))
  assert.ok(
    actionFiles('.github/actions/pull-request-plan/action.yml').files.includes(
      'packages/integrations/github-action/src/pull-request/plan.mjs',
    ),
  )
  // A module runs however it is loaded, so every form of import leads the guard to it.
  assert.deepEqual(
    relativeImports(
      [
        "import {a} from './a.mjs'",
        "export {b} from '../b.mjs'",
        "import './c.mjs'",
        "await import('./d.mjs')",
        "await import ( './e.mjs' )",
        "import {spawnSync} from 'node:child_process'",
      ].join('\n'),
    ),
    ['./a.mjs', '../b.mjs', './c.mjs', './d.mjs', './e.mjs'],
  )
})

test('import discovery ignores examples in comments and strings without losing real imports', () => {
  assert.deepEqual(
    relativeImports(
      [
        "// Example: import './example-only.mjs'",
        "/* Example: export {a} from './comment-only.mjs' */",
        'const example = "import \'./string-only.mjs\'"',
        "import /* loader note */ './real.mjs'",
        'await import (`./literal.mjs`)',
      ].join('\n'),
    ),
    ['./real.mjs', './literal.mjs'],
  )
})

test('the guard catches what would extract, fetch or compare another commit, and lets the checked-out commit through', () => {
  const caught = (file, text, command = 'project') =>
    findings(file, text)
      .filter(finding => commands[command].rules.includes(finding.rule))
      .map(finding => finding.rule)
  assert.deepEqual(caught('a.mjs', "spawnSync('git', ['fetch', 'origin', base])"), ['git'])
  assert.deepEqual(caught('a.mjs', "run('git fetch --depth=1 origin main')"), ['git'])
  assert.deepEqual(caught('action.yml', 'runs:\n  steps:\n    - uses: actions/checkout@v6\n      with:\n        fetch-depth: 0'), [
    'checkout',
    'checkout',
  ])
  assert.deepEqual(caught('a.mjs', `const args = ['compare', \`\${base}..\${revision}\`]`), ['compare', 'revision'])
  assert.deepEqual(caught('a.mjs', `['show', '--all', \`\${revision}^1\`]`), ['revision'])
  assert.deepEqual(caught('a.mjs', "['show', '--all', 'HEAD~1']"), ['revision'])
  assert.deepEqual(caught('a.mjs', "spawnSync(cli, ['show', '--all', 'main~1'])"), ['revision'])
  assert.deepEqual(caught('a.mjs', "spawnSync(cli, ['show', '--all', 'abc1234^1'])"), ['revision'])
  assert.deepEqual(caught('a.mjs', 'spawnSync(cli, [\x60show\x60, \x60v1.2.0^\x60])'), ['revision'])
  assert.deepEqual(caught('a.mjs', "['show', '--all', subject.base]"), ['other-commit'])
  assert.deepEqual(caught('a.mjs', 'const before = event?.before'), ['other-commit'])
  assert.deepEqual(caught('action.yml', 'runs:\n    - run: gh run download "$RUN" -n projections'), ['other-runs'])
  assert.deepEqual(caught('action.yml', 'runs:\n    - uses: actions/download-artifact@v5'), ['other-runs'])
  assert.deepEqual(caught('a.mjs', "['show', '--all', subject.revision, '--json', '--in-place', ...extra]"), [])
  assert.deepEqual(caught('a.mjs', '// Comparing is for consumers: projections compare --ci HEAD^..HEAD'), [])
  // A comment never hides the code beside it, and code is still found in a line that ends in a comment.
  assert.deepEqual(caught('a.mjs', "/* fetch revision */ spawnSync('git', ['fetch', 'origin', base])"), ['git'])
  assert.deepEqual(caught('a.mjs', "spawnSync('git', ['fetch']) // the base"), ['git'])
  assert.deepEqual(caught('a.mjs', "/*\n * spawnSync('git', ['fetch'])\n */\nconst run = 1"), [])
  // What looks like a comment inside a string is code.
  assert.deepEqual(caught('a.mjs', "execSync('echo /* x */ git fetch origin')"), ['git'])
  // The project command writes nothing but its own output; the commands that write never extract.
  assert.deepEqual(caught('a.mjs', "await request('/issues/7/comments', {method: 'POST', body})"), ['writes'])
  assert.deepEqual(caught('action.yml', 'runs:\n    - run: gh api -X PATCH repos/o/r/git/refs/heads/main'), ['writes'])
  assert.deepEqual(caught('a.mjs', 'spawnSync(cli, cliArguments(subject, options))', 'publish'), ['extract'])
  assert.deepEqual(caught('a.mjs', "await request('/git/blobs', {method: 'POST', body})", 'publish'), [])
  assert.deepEqual(caught('a.mjs', 'export function cliArguments(subject, {trust, output, sarif}) {', 'publish'), [])
  // A consumer may draw and compare saved documents, never a revision, which extracts it.
  assert.deepEqual(caught('a.mjs', "spawnSync(cli, ['show', revision, '--json'])", 'publish'), ['extract'])
  assert.deepEqual(caught('a.mjs', "spawnSync(cli, ['compare', '--all', range])", 'publish'), ['extract'])
  assert.deepEqual(caught('a.mjs', "spawnSync(cli, ['compare', '--before-extraction', before])", 'publish'), ['extract'])
  assert.deepEqual(caught('a.mjs', "const args = ['show', '--from', document, '--png', out]", 'publish'), [])
  assert.deepEqual(
    caught('a.mjs', "const args = [\n  'compare',\n  '--before-extraction',\n  base,\n  '--after-extraction',\n  head,\n]", 'publish'),
    [],
  )
})

test('the Action projects only the commit its job checked out: it never checks out, fetches, extracts or compares another', () => {
  const {violations: found} = violations('project')
  assert.equal(
    found.length,
    0,
    `${found.map(({file, number, content, what}) => `${file}:${number}: ${what}\n    ${content.trim()}`).join('\n')}\n\n${invariant}`,
  )
  // Every action it uses is one that writes only this run's own output: a new one is reviewed here first.
  const {uses} = actionFiles(commands.project.file)
  const unreviewed = uses.filter(name => !commands.project.uses[name])
  assert.deepEqual(unreviewed, [], `The project command uses actions no one has checked keep to its own commit.\n\n${invariant}`)
  assert.deepEqual(
    Object.keys(commands.project.uses).filter(name => !uses.includes(name)),
    [],
    'These actions in `commands.project.uses` are no longer used: remove them',
  )
})

test('no command checks out, fetches or extracts a commit; only the project command extracts, its own', () => {
  for (const command of Object.keys(commands).filter(name => name !== 'project')) {
    const {violations: found} = violations(command)
    assert.equal(
      found.length,
      0,
      `${command}: ${found.map(({file, number, content, what}) => `${file}:${number}: ${what}\n    ${content.trim()}`).join('\n')}\n\n${invariant}`,
    )
  }
  const stale = allowed.filter(entry =>
    (entry.commands ?? ['project']).every(command => !violations(command).found.some(finding => allows(finding, command)(entry))),
  )
  assert.deepEqual(
    stale.map(entry => `${entry.file}: ${entry.line}`),
    [],
    'These exceptions in `allowed` no longer match anything: remove them',
  )
})
