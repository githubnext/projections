// Decision records: reading and validating them, and choosing the relevant ones.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import test from 'node:test'
import {decisionsReport} from '../src/commands/decisions.ts'
import {loadDecisions, loadSource, trackedFiles} from '../src/lib/decision-records.ts'
import {decisionProblems, governing, searchDecisions} from '../src/lib/decisions.ts'

const fixture = fileURLToPath(new URL('fixtures/repo/', import.meta.url))
const ids = (reasons: readonly {decision: {id: string}}[]) => reasons.map(reason => reason.decision.id)

/** A repository holding these records, removed afterwards. */
function withRecords(records: Record<string, string>, work: (root: string) => void) {
  const root = mkdtempSync(join(tmpdir(), 'decisions-'))
  try {
    mkdirSync(join(root, '.decisions'))
    for (const [name, text] of Object.entries(records)) writeFileSync(join(root, '.decisions', name), text)
    work(root)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
}

const record = (front: string, body = '## Decision\n\nDone.\n\n## Why\n\nBecause.\n') => `---\n${front}\n---\n\n# Title\n\n${body}`
const valid = (id: string, extra = '') =>
  record(`id: '${id}'\ntitle: T${id}\nstatus: accepted\ndate: 2026-12-18\nkeywords: [k]${extra ? `\n${extra}` : ''}`)

test('the fixture records load, with the glob that matches nothing as a warning', () => {
  const loaded = loadDecisions(fixture)
  assert.deepEqual(loaded.problems, [])
  assert.deepEqual(
    loaded.decisions.map(decision => [decision.id, decision.status]),
    [
      ['0001', 'accepted'],
      ['0002', 'accepted'],
      ['0003', 'superseded'],
      ['0004', 'accepted'],
      ['0005', 'accepted'],
    ],
  )
  assert.equal(loaded.decisions[0]?.summary, 'The core crate has no side effects.')
  assert.deepEqual(
    loaded.warnings.map(warning => warning.message),
    ['`paths` glob nowhere/** matches no tracked file'],
  )
})

test('invalid records: front matter, IDs, supersession on one side only and missing sections', () => {
  withRecords(
    {
      '0001-a.md': valid('0001', "supersedes: ['0002']"),
      '0002-b.md': valid('0002'),
      '0003-c.md': valid('0004'),
      '0005-d.md': record("id: '0005'\ntitle: D\nstatus: done\ndate: 18 December\nkind: rule\nkeywords: []"),
      '0007-f.md': valid('0007').replace('2026-12-18', '2026-02-30'),
      '0008-g.md': valid('0008').replace('2026-12-18', '2026-13-01'),
      '0006-e.md': record(`id: '0006'\ntitle: E\nstatus: superseded\ndate: 2026-12-18\nkeywords: [e]`, '## Decision\n\nOnly this.\n'),
      'notes.md': 'stray',
    },
    root => {
      const messages = loadSource({root, directory: '.decisions'}).problems.map(problem => `${problem.file}: ${problem.message}`)
      assert.deepEqual(messages, [
        ".decisions/0003-c.md: `id` 0004 differs from the file name's 0003",
        '.decisions/0005-d.md: `status` must be one of proposed, accepted, superseded',
        '.decisions/0005-d.md: has a `kind`, which records no longer have: every record is a decision (.decisions/0200); remove it',
        '.decisions/0005-d.md: `date` must be a YYYY-MM-DD date that exists',
        '.decisions/0005-d.md: `keywords` is empty: list the words someone would search for, synonyms and related terms included',
        '.decisions/0006-e.md: is superseded but names no `superseded_by`',
        '.decisions/0006-e.md: has no "## Why" section',
        '.decisions/0007-f.md: `date` must be a YYYY-MM-DD date that exists',
        '.decisions/0008-g.md: `date` must be a YYYY-MM-DD date that exists',
        '.decisions/notes.md: is not named NNNN-short-slug.md (a 4-digit ID, then lowercase words)',
        '.decisions/0002-b.md: 0001 supersedes it, so its `superseded_by` must name 0001',
      ])
    },
  )
})

test('a supersession cycle, a record superseding itself included, is a problem', () => {
  const superseded = (id: string, by: string, supersedes: string) =>
    valid(id).replace('status: accepted', `status: superseded\nsuperseded_by: ['${by}']\nsupersedes: ['${supersedes}']`)
  withRecords(
    {
      '0001-a.md': superseded('0001', '0002', '0002'),
      '0002-b.md': superseded('0002', '0001', '0001'),
      '0003-c.md': superseded('0003', '0003', '0003'),
    },
    root => {
      assert.deepEqual(
        loadSource({root, directory: '.decisions'}).problems.map(problem => `${problem.file}: ${problem.message}`),
        [
          ".decisions/0001-a.md: supersession cycle (0001 supersedes 0002 supersedes 0001): a decision can't supersede itself",
          ".decisions/0002-b.md: supersession cycle (0002 supersedes 0001 supersedes 0002): a decision can't supersede itself",
          ".decisions/0003-c.md: supersession cycle (0003 supersedes 0003): a decision can't supersede itself",
        ],
      )
    },
  )
})

test('rejected alternatives each give a reason, under their current heading', () => {
  const body = (section: string) => `## Decision\n\nDone.\n\n## Why\n\nBecause.\n\n${section}`
  const front = (id: string) => `id: '${id}'\ntitle: T\nstatus: accepted\ndate: 2026-12-18\nkeywords: [k]`
  withRecords(
    {
      '0001-a.md': record(
        front('0001'),
        body('## Rejected alternatives\n\n- Option A: it costs too much.\n- Option B, which\n  wraps: it breaks the cache.\n'),
      ),
      '0002-b.md': record(front('0002'), body('## Rejected alternatives\n\n- Option A.\n- Option B: fine.\n')),
      '0003-c.md': record(front('0003'), body('## Not this\n\n- Option A: old heading.\n')),
      '0004-d.md': record(front('0004'), body('## Rejected alternatives\n\nNone.\n')),
    },
    root => {
      assert.deepEqual(
        loadSource({root, directory: '.decisions'}).problems.map(problem => `${problem.file}: ${problem.message}`),
        [
          '.decisions/0002-b.md: rejected alternative "Option A." gives no reason: write "<alternative>: <reason>"',
          '.decisions/0003-c.md: its "## Not this" section is now "## Rejected alternatives"',
          '.decisions/0004-d.md: its "## Rejected alternatives" section lists no alternatives',
        ],
      )
    },
  )
})

test('tracked files reach glob matching unquoted, even with characters git would quote', () => {
  withRecords({}, root => {
    mkdirSync(join(root, 'app'))
    writeFileSync(join(root, 'app', 'café.ts'), '')
    execFileSync('git', ['init', '-q'], {cwd: root})
    execFileSync('git', ['add', '.'], {cwd: root})
    assert.deepEqual(trackedFiles(root), ['app/café.ts'])
  })
})

test('a link or literal path to a file that does not exist is a problem; URLs, anchors and waiting globs are not', () => {
  const extra = 'links: [https://example.com, README.md#top, docs/gone.md]\npaths: [README.md, docs/moved.md, "later/**"]'
  withRecords({'0001-a.md': valid('0001', extra)}, root => {
    writeFileSync(join(root, 'README.md'), '')
    const loaded = loadSource({root, directory: '.decisions'})
    assert.deepEqual(
      loaded.problems.map(problem => `${problem.file}: ${problem.message}`),
      [
        ".decisions/0001-a.md: `links` names docs/gone.md, which doesn't exist",
        ".decisions/0001-a.md: `paths` names docs/moved.md, which doesn't exist",
      ],
    )
    assert.deepEqual(
      loaded.warnings.map(warning => warning.message),
      ['`paths` glob later/** matches no tracked file'],
    )
  })
})

test('--changed finds changed and untracked files whose names git would quote', () => {
  withRecords({'0001-a.md': valid('0001', 'paths: ["app/**"]')}, root => {
    mkdirSync(join(root, 'app'))
    writeFileSync(join(root, 'app', 'café.ts'), 'before')
    const run = (...args: string[]) => execFileSync('git', args, {cwd: root})
    run('init', '-q')
    run('add', '.')
    run('-c', 'user.name=t', '-c', 'user.email=t@example.com', 'commit', '-q', '-m', 'base')
    writeFileSync(join(root, 'app', 'café.ts'), 'after')
    writeFileSync(join(root, 'app', 'naïve.ts'), 'new')
    const options = {changed: true, paths: [], all: false, includeSuperseded: false, since: 'HEAD', limit: 10}
    assert.deepEqual(
      decisionsReport(root, [], options, {}).decisions.map(decision => [decision.id, decision.why]),
      [['0001', 'governs app/café.ts and 1 more']],
    )
  })
})

test('an ID used twice is a problem on both records', () => {
  withRecords({'0001-a.md': valid('0001'), '0001-b.md': valid('0001')}, root => {
    assert.deepEqual(
      loadSource({root, directory: '.decisions'}).problems.map(problem => problem.file),
      ['.decisions/0001-a.md', '.decisions/0001-b.md'],
    )
  })
})

test('search ranks records matching more words first, and a plural finds its singular', () => {
  const {decisions} = loadDecisions(fixture)
  assert.deepEqual(ids(searchDecisions(decisions, ['caching', 'restart'])), ['0004', '0003'])
  assert.deepEqual(ids(searchDecisions(decisions, ['side', 'effects'])), ['0001'])
  assert.deepEqual(ids(searchDecisions(decisions, ['memoizes'])), ['0004'])
  assert.deepEqual(ids(searchDecisions(decisions, ['unrelated'])), [])
})

test('governing: records whose paths match the files', () => {
  const {decisions} = loadDecisions(fixture)
  assert.deepEqual(ids(governing(decisions, () => ['app/src/main.ts', 'gen/out.ts'])), ['0002', '0003', '0004'])
})

test('the report: superseded records only when asked, every record with --paths, and a usage error for nothing', () => {
  const options = {changed: false, paths: [], all: false, includeSuperseded: false, limit: 10}
  const env = {}
  assert.deepEqual(
    decisionsReport(fixture, ['cache'], options, env).decisions.map(decision => decision.id),
    ['0004'],
  )
  assert.deepEqual(
    decisionsReport(fixture, ['cache'], {...options, includeSuperseded: true}, env).decisions.map(decision => [
      decision.id,
      decision.status,
    ]),
    [
      ['0003', 'superseded'],
      ['0004', undefined],
    ],
  )
  const byPaths = decisionsReport(fixture, [], {...options, paths: ['core/**']}, env)
  assert.deepEqual(
    byPaths.decisions.map(decision => [decision.id, decision.why]),
    [
      ['0001', 'governs core/Cargo.toml and 1 more'],
      ['0002', undefined],
      ['0004', undefined],
      ['0005', undefined],
    ],
  )
  assert.throws(() => decisionsReport(fixture, [], options, env), /Name a topic/u)
  assert.throws(() => decisionsReport(fixture, [], {...options, changed: true, since: 'no-such-ref'}, env), /Unknown ref no-such-ref/u)
})

test('an embedding repository adds its records, shown from where npm ran', () => {
  const outer = mkdtempSync(join(tmpdir(), 'embedding-'))
  try {
    mkdirSync(join(outer, '.decisions'))
    writeFileSync(join(outer, '.decisions', '0001-private.md'), valid('0001').replace('keywords: [k]', 'keywords: [cache, secret]'))
    const env = {PROJECTIONS_EXTRA_DECISIONS: '.decisions', INIT_CWD: outer}
    const report = decisionsReport(fixture, ['cache'], {changed: false, paths: [], all: false, includeSuperseded: false, limit: 10}, env)
    const files = report.decisions.map(decision => decision.file)
    assert.equal(files.includes('.decisions/0001-private.md'), true)
    assert.equal(
      files.some(file => file.endsWith('fixtures/repo/.decisions/0004-cache-on-disk.md')),
      true,
    )
  } finally {
    rmSync(outer, {recursive: true, force: true})
  }
})

test('a Decision of more than two sentences or 60 words, or a record of more than 200 words, is a problem', () => {
  const words = (count: number) => Array.from({length: count}, () => 'word').join(' ')
  const decision = (text: string, why = 'Because.') => `## Decision\n\n${text}\n\n## Why\n\n${why}\n`
  const front = (id: string) => `id: '${id}'\ntitle: T\nstatus: accepted\ndate: 2026-12-18\nkeywords: [k]`
  withRecords(
    {
      '0001-a.md': record(front('0001'), decision('One, with `a.b`, e.g. this, and 1.0 inside. Two! Three?')),
      '0002-b.md': record(front('0002'), decision(`${words(61)}.`)),
      '0003-c.md': record(front('0003'), decision(`${words(60)}.`, `${words(150)}.`)),
      '0004-d.md': record(front('0004'), decision('One. "Two."', `- ${words(60)}.\n- ${words(60)}.\n\n| a | b |\n| - | - |\n| c | d |\n`)),
    },
    root => {
      assert.deepEqual(
        decisionProblems(root, {}).problems.map(problem => `${problem.file}: ${problem.message}`),
        [
          '.decisions/0001-a.md: its "## Decision" has 3 sentences: state the decision in at most 2',
          '.decisions/0002-b.md: its "## Decision" has 61 words: state the decision in at most 60',
          '.decisions/0003-c.md: it has 213 words: keep a record to 200, and move design or procedure to the docs',
        ],
      )
    },
  )
})

test('a citation of a record that does not exist is a problem; a date and the exempt synthetic records are not', () => {
  withRecords({'0201-a.md': valid('0201')}, root => {
    mkdirSync(join(root, 'src'))
    mkdirSync(join(root, 'tools/cli/test'), {recursive: true})
    writeFileSync(
      join(root, 'src/a.ts'),
      "// decision 0201 holds.\n// See .decisions/0100-gone.md (decision 0100).\n// A deck decision 2026-12-08-legibility.\nconst x = {decision: '0099'}\n",
    )
    writeFileSync(join(root, 'tools/cli/test/b.ts'), '// .decisions/0001-synthetic.md\n')
    writeFileSync(join(root, 'src/c.json'), '{"decision": "0098"}\n')
    execFileSync('git', ['init', '-q'], {cwd: root})
    execFileSync('git', ['add', '.'], {cwd: root})
    assert.deepEqual(
      decisionProblems(root, {}).problems.map(problem => `${problem.file}:${problem.line}: ${problem.message.slice(0, 20)}`),
      ['src/a.ts:2: cites decision 0100,', 'src/a.ts:4: cites decision 0099,', 'src/c.json:1: cites decision 0098,'],
    )
  })
})

test('a bare ID of a record that does not exist is a citation; dates, versions, hex, quoted, coded and higher numbers are not', () => {
  withRecords({'0201-a.md': valid('0201')}, root => {
    mkdirSync(join(root, 'src'))
    const cited = [
      "// Follows (0048), as 0027 allows; 0100s aside, 0099's rule",
      '// decisions 0201 and 0098.',
      '// (decision',
      '// 0072).',
    ]
    const not = [
      '// 2026-12-08, v0.0048, 1.0049, 0x0050, #0051ff, item-0052, 0053_initial.py, 0054:00',
      'const a = [\'0055\', "0056", `0057`], mode = 0644, zero = 0000, {0058}',
      '// Load 0059/file.ts and 0061.py, 0062\\x, 0063-rc, const message = "error 0064 occurred"',
      "// `value = 0065 + 1`, { 0066 }, 'item 0067 here', but it's (0068) and it's done",
      'const weights = """{"classes":[["0069","009F"]]}"""',
      'const message = "unexpected \\" token 0070 occurred"; const other = \'it\\\'s 0071 here\'',
      '// { nested: {}, code: 0072 }, { a: { b: 0073 } }',
    ]
    writeFileSync(join(root, 'src/a.ts'), `${[...cited, ...not].join('\n')}\n`)
    execFileSync('git', ['init', '-q'], {cwd: root})
    execFileSync('git', ['add', '.'], {cwd: root})
    assert.deepEqual(
      decisionProblems(root, {}).problems.map(problem => `${problem.line}: ${/decision (\d{4})/u.exec(problem.message)?.[1] ?? ''}`),
      ['1: 0048', '1: 0027', '1: 0099', '2: 0098', '4: 0072', '8: 0068'],
    )
  })
})
