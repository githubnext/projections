import assert from 'node:assert/strict'
import test from 'node:test'
import {check, credentials} from './check-workflow-caches.mjs'
import {violations} from './check-workflow-caches/setups.mjs'
import {offOnPullRequests, pullRequestSaves} from './check-workflow-caches/pull-requests.mjs'

/** An Actions expression around `text`, built so that ESLint reads no template string in it. */
const expression = text => ['$', '{{ ', text, ' }}'].join('')

test('a setup action in a credentialed job sets its caching off explicitly, and no cache action runs', () => {
  const messages = (name, inputs) => violations(name, inputs).map(({message}) => message)
  assert.deepEqual(messages('actions/setup-node', {'node-version': 26}), ['actions/setup-node needs package-manager-cache: false'])
  assert.deepEqual(messages('actions/setup-node', {'package-manager-cache': 'False'}), [])
  assert.deepEqual(messages('actions/setup-node', {'package-manager-cache': false, cache: 'npm'}), [
    'actions/setup-node sets cache, which turns its cache on',
  ])
  assert.deepEqual(messages('actions/setup-go', {cache: expression('inputs.cache')}), ['actions/setup-go needs cache: false'])
  assert.deepEqual(messages('actions/setup-node', {'Package-Manager-Cache': false}), [])
  assert.deepEqual(messages('actions/setup-node', {'package-manager-cache': false, Cache: 'npm'}), [
    'actions/setup-node sets Cache, which turns its cache on',
  ])
  assert.deepEqual(messages('gradle/actions/setup-gradle', {'cache-disabled': true}), [])
  assert.deepEqual(messages('actions/setup-python', {}), [])
  assert.deepEqual(messages('actions/setup-python', {cache: 'pip'}), ['actions/setup-python sets cache, which turns its cache on'])
  assert.deepEqual(messages('hashicorp/setup-terraform', {}), [])
  assert.deepEqual(messages('actions/checkout', {}), [])
  assert.deepEqual(messages('actions/cache/restore', {}), ['actions/cache/restore restores or saves a cache'])
  assert.deepEqual(messages('swatinem/rust-cache', {}), ['swatinem/rust-cache restores or saves a cache'])
  assert.match(messages('example/setup-thing', {})[0], /isn't in the setups table .*: read its cache inputs/u)
})

test('a job holds credentials through an environment, a token that can or may write, or a secret', () => {
  assert.match(credentials({environment: {name: 'npm'}}, {permissions: {}}), /npm environment/u)
  assert.match(credentials({permissions: {'id-token': 'write'}}), /can write id-token/u)
  assert.match(credentials({}, {permissions: 'write-all'}), /can write \*/u)
  assert.match(credentials({}, {}), /nothing sets its permissions/u)
  assert.match(credentials({}, {}, {permissions: {contents: 'write'}, caller: 'a.yml’s call job'}), /write contents, from a/u)
  assert.equal(credentials({permissions: {contents: 'read'}}, {}, {permissions: {contents: 'write'}}), undefined)
  assert.equal(credentials({permissions: {}, steps: [{env: {TOKEN: expression('secrets.GITHUB_TOKEN')}}]}), undefined)
  assert.match(credentials({permissions: {}, steps: [{env: {KEY: expression('secrets.DEPLOY_KEY')}}]}), /reads secrets\.DEPLOY_KEY/u)
  assert.match(credentials({permissions: {}, env: {ALL: expression('toJSON(secrets)')}}), /reads secrets$/u)
  assert.match(credentials({permissions: {}, env: {ANY: expression('secrets.*')}}), /reads secrets\.\*/u)
  assert.match(credentials({permissions: {}, env: {ONE: expression('secrets[inputs.name]')}}), /reads secrets\[…\]/u)
  const quoted = {permissions: {}, env: {TEXT: expression("format('secrets.{0}', inputs.secrets, inputs . secrets)")}}
  const payload = {permissions: {}, env: {DATA: expression("github.event.client_payload.secrets['secrets.DEPLOY_KEY']")}}
  assert.equal(credentials(payload), undefined)
  const braces = {permissions: {}, env: {KEY: expression("format('}}{0}', secrets.DEPLOY_KEY)")}}
  assert.match(credentials(braces), /reads secrets\.DEPLOY_KEY/u)
  for (const token of ["secrets['GITHUB_TOKEN']", 'secrets.github_token', "Secrets['github_token']"]) {
    assert.equal(credentials({permissions: {}, env: {TOKEN: expression(token)}}), undefined)
  }
  assert.match(credentials({permissions: {}, env: {KEY: expression("secrets['DEPLOY_KEY']")}}), /reads secrets\.DEPLOY_KEY/u)
  assert.match(credentials({permissions: {}, env: {KEY: expression('SECRETS.DEPLOY_KEY')}}), /reads secrets\.DEPLOY_KEY/u)
  assert.match(credentials({permissions: {}, env: {ALL: expression('toJSON(SECRETS)')}}), /reads secrets$/u)
  assert.equal(credentials(quoted), undefined)
  const workflow = {permissions: {contents: 'read'}, env: {KEY: expression('secrets.DEPLOY_KEY')}}
  assert.match(credentials({}, workflow), /reads secrets\.DEPLOY_KEY/u)
  assert.equal(credentials({env: {KEY: 'plain'}}, workflow), undefined)
  const inherited = {permissions: {contents: 'read'}, env: {constructor: expression('secrets.DEPLOY_KEY')}}
  assert.match(credentials({env: {}}, inherited), /reads secrets\.DEPLOY_KEY/u)
})

test('composite actions and reusable workflows a credentialed job runs are checked, at their own lines', () => {
  const files = {
    '.github/workflows/a.yml': [
      'on: push',
      'permissions: {contents: read}',
      'jobs:',
      '  read:',
      '    steps:',
      '      - uses: actions/cache@v6',
      '  publish:',
      '    environment: npm',
      '    steps:',
      '      - uses: $/.github/actions/setup',
      '  call:',
      '    permissions: {contents: write}',
      '    uses: ./.github/workflows/b.yml',
      '',
    ].join('\n'),
    '.github/workflows/b.yml': [
      'on: workflow_call',
      'jobs:',
      '  inherits:',
      '    steps:',
      '      - uses: actions/setup-dotnet@v6',
      '        with: {cache: true}',
      '  narrows:',
      '    permissions: {contents: read}',
      '    steps:',
      '      - uses: Swatinem/rust-cache@v2',
      '',
    ].join('\n'),
    '.github/actions/setup/action.yml': [
      'runs:',
      '  using: composite',
      '  steps:',
      '    - uses: actions/setup-node@v6',
      '      with: {package-manager-cache: false}',
      '    - uses: actions/cache/save@v6',
      '',
    ].join('\n'),
  }
  const problems = check(['.github/workflows/a.yml', '.github/workflows/b.yml'], file => files[file])
  assert.deepEqual(
    problems.map(({file, line, message}) => `${file}:${line}: ${message.split(':')[0]}`),
    [
      '.github/actions/setup/action.yml:6: actions/cache/save restores or saves a cache',
      '.github/workflows/b.yml:6: actions/setup-dotnet needs cache',
    ],
  )
  assert.match(
    problems[1].message,
    /b\.yml's inherits job holds credentials \(its token can write contents, from \.github\/workflows\/a\.yml's call job\)/u,
  )
})

test('a job a pull request runs restores caches and saves none: a cache action or setup caches only away from one', () => {
  const messages = (name, inputs, gated) => pullRequestSaves(name, inputs, gated).map(({message}) => message.split(':')[0])
  assert.deepEqual(messages('actions/cache/restore', {}), [])
  assert.deepEqual(messages('actions/cache', {}), ['actions/cache saves on a pull request'])
  assert.deepEqual(messages('actions/cache', {}, true), [])
  assert.deepEqual(messages('swatinem/rust-cache', {}), ['swatinem/rust-cache saves on a pull request'])
  assert.deepEqual(messages('swatinem/rust-cache', {'save-if': expression("github.ref == 'refs/heads/main'")}), [])
  assert.deepEqual(messages('actions/setup-node', {}), ['actions/setup-node saves its cache on a pull request'])
  const node = {cache: expression("github.event_name != 'pull_request' && 'npm' || ''"), 'package-manager-cache': false}
  assert.deepEqual(messages('actions/setup-node', node), [])
  assert.deepEqual(messages('actions/setup-node', {...node, cache: 'npm'}), ['actions/setup-node saves its cache on a pull request'])
  // Off by default: only set on, it saves.
  assert.deepEqual(messages('actions/setup-dotnet', {}), [])
  assert.deepEqual(messages('actions/setup-dotnet', {cache: true}), ['actions/setup-dotnet saves its cache on a pull request'])
  assert.deepEqual(messages('actions/setup-dotnet', {cache: expression("github.event_name != 'pull_request'")}), [])
  assert.deepEqual(messages('actions/setup-go', {}), ['actions/setup-go saves its cache on a pull request'])
  assert.deepEqual(messages('gradle/actions/setup-gradle', {}), [])
  assert.deepEqual(messages('gradle/actions/setup-gradle', {'cache-read-only': false}), [
    'gradle/actions/setup-gradle saves its cache on a pull request',
  ])
  assert.deepEqual(messages('gradle/actions/setup-gradle', {'cache-read-only': expression('false')}), [
    'gradle/actions/setup-gradle saves its cache on a pull request',
  ])
  assert.deepEqual(messages('gradle/actions/setup-gradle', {'cache-write-only': true}), [
    'gradle/actions/setup-gradle saves its cache on a pull request',
  ])
  assert.deepEqual(messages('gradle/actions/setup-gradle', {'cache-write-only': true, 'cache-disabled': true}), [])
  assert.deepEqual(messages('actions/checkout', {}), [])
  // setup-java saves nothing read-only.
  assert.deepEqual(messages('actions/setup-java', {cache: 'maven', 'cache-jdk': false, 'cache-read-only': true}), [])
  assert.deepEqual(messages('actions/setup-java', {cache: 'maven', 'cache-jdk': false}), [
    'actions/setup-java saves its cache on a pull request',
  ])
})

test("pull request workflows' jobs are checked into their composite actions, and a step or job kept off pull requests passes", () => {
  const files = {
    '.github/workflows/pr.yml': [
      'on: {pull_request: {}, push: {branches: [main]}}',
      'permissions: {contents: read}',
      'jobs:',
      '  build:',
      '    steps:',
      '      - uses: $/.github/actions/cached',
      "      - if: github.event_name != 'pull_request'",
      '        uses: actions/cache@v6',
      '  main-only:',
      "    if: github.ref == 'refs/heads/main'",
      '    steps:',
      '      - uses: actions/cache@v6',
      '',
    ].join('\n'),
    '.github/workflows/push.yml': [
      'on: push',
      'permissions: {contents: read}',
      'jobs:',
      '  save:',
      '    steps:',
      '      - uses: actions/cache@v6',
      '',
    ].join('\n'),
    '.github/actions/cached/action.yml': [
      'runs:',
      '  using: composite',
      '  steps:',
      '    - uses: actions/cache/restore@v6',
      '    - uses: actions/cache@v6',
      '',
    ].join('\n'),
  }
  const problems = check(['.github/workflows/pr.yml', '.github/workflows/push.yml'], file => files[file])
  assert.deepEqual(
    problems.map(({file, line, message}) => `${file}:${line}: ${message.split(':')[0]}`),
    ['.github/actions/cached/action.yml:5: actions/cache saves on a pull request'],
  )
  assert.match(problems[0].message, /pr\.yml's build job runs on pull requests/u)
})

test('an expression is off on pull requests only where every branch is', () => {
  const guard = "github.event_name != 'pull_request'"
  assert.equal(offOnPullRequests(expression(guard)), true)
  assert.equal(offOnPullRequests(expression("github.ref == 'refs/heads/main'")), true)
  assert.equal(offOnPullRequests(expression(`${guard} && 'npm' || ''`)), true)
  assert.equal(offOnPullRequests(`contains(inputs.part, 'upgrade') && ${guard}`), true)
  assert.equal(offOnPullRequests(expression(`!cancelled() && ${guard}`)), true)
  assert.equal(offOnPullRequests(false), true)
  assert.equal(offOnPullRequests(expression(`${guard} || true`)), false)
  assert.equal(offOnPullRequests(expression(`!(${guard})`)), false)
  assert.equal(offOnPullRequests(expression("github.event_name == 'pull_request'")), false)
  assert.equal(offOnPullRequests(expression(`(${guard} || inputs.save) && true`)), false)
  assert.equal(offOnPullRequests(expression(`'x && github.event_name != "pull_request" && y'`)), false)
  assert.equal(offOnPullRequests(expression("'x && github.event_name != ''pull_request'' && y'")), false)
  assert.equal(offOnPullRequests(expression('github.event_name != "pull_request"')), false)
  assert.equal(offOnPullRequests('npm'), false)
  assert.equal(offOnPullRequests(true), false)
})
