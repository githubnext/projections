import {test} from 'node:test'
import assert from 'node:assert/strict'
import {existsSync} from 'node:fs'
import {mkdtemp, readFile, readdir, rm, writeFile, mkdir} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {build, loadConfigFromFile} from 'vite'
import {
  bundleNotices,
  bundledFontFiles,
  bundledPackages,
  groupNotices,
  licenseTerms,
  mergeNotices,
  noticeSections,
  packageNotice,
} from '../build/notices.mjs'
import {rendererConfig} from '../dist/vite.js'

const workspace = fileURLToPath(new URL('../../../../', import.meta.url))

/** Package name and version of each npm package a module graph includes, derived independently of `bundledPackages`. */
async function packagesOf(moduleIds) {
  const found = new Set()
  for (const id of moduleIds) {
    const path = id.replace(/^\0/u, '').replace(/\?.*$/u, '')
    const at = path.lastIndexOf('/node_modules/')
    if (at < 0) continue
    const parts = path.slice(at + '/node_modules/'.length).split('/')
    const root = path.slice(0, at + '/node_modules/'.length) + parts.slice(0, parts[0].startsWith('@') ? 2 : 1).join('/')
    if (!existsSync(join(root, 'package.json'))) continue
    const manifest = JSON.parse(await readFile(join(root, 'package.json'), 'utf8'))
    if (!manifest.name.startsWith('@githubnext/')) found.add(`${manifest.name} ${manifest.version}`)
  }
  return [...found].toSorted()
}

/** Builds a renderer package in memory without the bundle plugin, so the script chunk keeps its module graph. */
async function rendererModules(directory) {
  const {config} = await loadConfigFromFile({command: 'build', mode: 'production'}, join(directory, 'vite.config.ts'), directory, 'silent')
  const output = await build({
    ...config,
    root: directory,
    configFile: false,
    logLevel: 'silent',
    plugins: config.plugins.flat().filter(plugin => plugin?.name !== 'projections-renderer-bundle'),
    build: {...config.build, write: false},
  })
  const chunk = [output]
    .flat()
    .flatMap(result => result.output)
    .find(item => item.type === 'chunk')
  return Object.entries(chunk.modules)
    .filter(([, module]) => module.renderedLength > 0)
    .map(([id]) => id)
}

const headings = text => [...noticeSections(text).keys()].map(heading => heading.slice(6).split(' ').slice(0, 2).join(' '))

test('every built-in renderer bundle lists every npm package its script includes', {timeout: 300_000}, async () => {
  const directories = (await readdir(join(workspace, 'packages/renderers'), {withFileTypes: true}))
    .filter(entry => entry.isDirectory() && existsSync(join(workspace, 'packages/renderers', entry.name, 'vite.config.ts')))
    .map(entry => join(workspace, 'packages/renderers', entry.name))
  assert.ok(directories.length > 5)
  for (const directory of directories) {
    const notices = join(directory, 'dist', 'THIRD_PARTY_NOTICES.txt')
    assert.ok(existsSync(notices), `${directory} ships THIRD_PARTY_NOTICES.txt beside index.html (build it first)`)
    const listed = headings(await readFile(notices, 'utf8'))
    const bundled = await packagesOf(await rendererModules(directory))
    assert.ok(
      bundled.some(name => name.startsWith('react ')),
      `${directory}: the probe build found its packages`,
    )
    if (/[\\/](?:graph|dag|architecture)$/u.test(directory)) {
      assert.ok(
        bundled.some(name => name.startsWith('elkjs ')),
        `${directory} bundles ELK`,
      )
    }
    assert.deepEqual(
      bundled.filter(name => !listed.includes(name)),
      [],
      `${directory}: packages without notices`,
    )
  }
})

test("the graph renderer bundle carries ELK's full EPL-2.0 license, copyrights and source", async () => {
  const text = await readFile(join(workspace, 'packages/renderers/graph/dist/THIRD_PARTY_NOTICES.txt'), 'utf8')
  const section = [...noticeSections(text)].find(([heading]) => heading.startsWith('===== elkjs '))?.[1]
  assert.ok(section, 'elkjs is listed')
  assert.match(section, /Distributed under EPL-2\.0\. Source: https:\/\/github\.com\/kieler\/elkjs\/tree\/\d+\.\d+\.\d+, unmodified\./u)
  assert.match(section, /Copyright \(c\) \d{4} Kiel University and others/u)
  assert.match(section, /# Eclipse Public License - v 2\.0/u)
  assert.match(section, /Exhibit A/u)
})

test("the graph renderer bundle inlines the SDK's fonts and carries their OFL licenses", async () => {
  const html = await readFile(join(workspace, 'packages/renderers/graph/dist/index.html'), 'utf8')
  assert.match(html, /@font-face\{font-family:"?Projector Sans"?;src:url\(data:font\/woff2;base64,/u)
  assert.match(html, /@font-face\{font-family:"?Projector Mono"?;src:url\(data:font\/woff2;base64,/u)
  const text = await readFile(join(workspace, 'packages/renderers/graph/dist/THIRD_PARTY_NOTICES.txt'), 'utf8')
  const section = [...noticeSections(text)].find(([heading]) => heading.startsWith('===== Projector Sans and Projector Mono '))?.[1]
  assert.ok(section, 'the fonts are listed')
  assert.match(section, /--- LICENSE-Projector-Sans\.txt ---\nCopyright \d{4} The Mona Sans Project Authors/u)
  assert.match(section, /--- LICENSE-Projector-Mono\.txt ---\n[\s\S]*Monaspace/u)
  assert.match(section, /SIL OPEN FONT LICENSE Version 1\.1/u)
})

test('only a face of one of their families attributes the fonts', () => {
  const faces = bundledFontFiles(
    '@font-face{font-family:Projector Mono;src:url(data:x)}.a{font-family:"Projector Sans"}@font-face{font-family:Other;src:url(x)}',
  )
  assert.deepEqual(
    faces.map(file => file.split(/[\\/]/u).slice(-3).join('/')),
    ['vendor/fonts/projector-mono.woff2'],
  )
})

test('a renderer build fails when it bundles a package that declares no license', {timeout: 60_000}, async () => {
  const directory = await mkdtemp(join(tmpdir(), 'projections-notices-'))
  try {
    await mkdir(join(directory, 'node_modules', 'unlicensed'), {recursive: true})
    await writeFile(
      join(directory, 'node_modules', 'unlicensed', 'package.json'),
      JSON.stringify({name: 'unlicensed', version: '1.0.0', main: 'index.js'}),
    )
    await writeFile(join(directory, 'node_modules', 'unlicensed', 'index.js'), 'export const value = 42\n')
    await writeFile(join(directory, 'main.js'), "import {value} from 'unlicensed'\ndocument.body.textContent = String(value)\n")
    await assert.rejects(
      build({
        root: directory,
        configFile: false,
        logLevel: 'silent',
        ...rendererConfig({entry: join(directory, 'main.js'), name: 'probe', title: 'Probe', outDir: join(directory, 'dist')}),
      }),
      /unlicensed@1\.0\.0 has no license file or license field/u,
    )
  } finally {
    await rm(directory, {recursive: true, force: true})
  }
})

test('merged notices list each package version once', () => {
  const react = `===== react 19.0.0 (MIT) =====\nMIT text\n`
  const a = `${bundleNotices('A', [])}\n${react}`,
    b = `B\n\n${react}\n===== elkjs 0.12.1 (EPL-2.0) =====\nEPL text\n`
  const merged = mergeNotices('Renderers', [a, b])
  assert.equal(merged.match(/===== react /gu).length, 1)
  assert.deepEqual(headings(merged), ['elkjs 0.12.1', 'react 19.0.0'])
  assert.deepEqual(headings(mergeNotices('Renderers', [a, b], new Set(['react']))), ['elkjs 0.12.1'])
})

const mit = owner => `MIT License\n\nCopyright (c) ${owner}\n\nPermission is hereby granted, free of charge.\n`
const apache = '                Apache License\n          Version 2.0, January 2004\n\n   TERMS AND CONDITIONS\n'

test('grouped notices print each license text once, after every package under it with its own copyright', () => {
  const crates = [
    'Third-party crates.\n',
    `===== serde 1.0.0 (MIT OR Apache-2.0) =====\n\n--- LICENSE-APACHE ---\n${apache}\n--- LICENSE-MIT ---\n${mit('Serde authors')}`,
    `===== ryu 1.0.0 (Apache-2.0) =====\n\n--- LICENSE ---\n${apache.replaceAll('  ', ' ')}`,
  ].join('')
  const bundle = [
    'A bundle.\n\n',
    `===== elkjs 0.12.1 (EPL-2.0) =====\nDistributed under EPL-2.0. Source: https://example.com/elk/tree/0.12.1, unmodified.\nCopyright (c) Kiel University\n--- LICENSE.md ---\nEPL text\n`,
    `===== react 19.0.0 (MIT) =====\nCopyright (c) Meta Platforms, Inc. and affiliates.\n--- LICENSE ---\n${mit('Meta Platforms, Inc. and affiliates.')}`,
  ].join('\n')
  const grouped = groupNotices('This page.', [crates, bundle, bundle], new Set(['ryu']))
  assert.equal(grouped.match(/Permission is hereby granted/gu).length, 1)
  assert.equal(grouped.match(/TERMS AND CONDITIONS/gu).length, 1)
  assert.doesNotMatch(grouped, /ryu/u)
  // Every package is named with its license, its license file and its own copyright notices, and the text follows.
  assert.match(
    grouped,
    /for 2 packages =====\n- react 19\.0\.0 \(MIT\): LICENSE\n {2}Copyright \(c\) Meta Platforms, Inc\. and affiliates\.\n- serde 1\.0\.0 \(MIT OR Apache-2\.0\): LICENSE-MIT\n {2}Copyright \(c\) Serde authors\n\nMIT License\n\nPermission is hereby granted/u,
  )
  assert.match(grouped, /- serde 1\.0\.0 \(MIT OR Apache-2\.0\): LICENSE-APACHE\n\n {16}Apache License/u)
  assert.match(
    grouped,
    /- elkjs 0\.12\.1 \(EPL-2\.0\): LICENSE\.md\n {2}Distributed under EPL-2\.0\. Source: \S+, unmodified\.\n {2}Copyright \(c\) Kiel University\n\nEPL text/u,
  )
})

test('license texts that differ only in whitespace, indentation included, are printed once', () => {
  const crates = ['ryu 1.0.0', 'itoa 1.0.0']
    .map((crate, index) => `===== ${crate} (Apache-2.0) =====\n\n--- LICENSE ---\n${index ? apache.trimStart() : apache}`)
    .join('')
  const grouped = groupNotices('Crates.', [crates])
  assert.equal(grouped.match(/Apache License/gu).length, 1)
  assert.match(grouped, /for 2 packages =====\n- itoa 1\.0\.0 \(Apache-2\.0\): LICENSE\n- ryu 1\.0\.0 \(Apache-2\.0\): LICENSE\n/u)
})

test('a package version two bundles list keeps the copyright notices and license files of both', () => {
  const bundle = (copyright, file) => `A bundle.\n\n===== lib 1.0.0 (MIT) =====\n${copyright}\n--- ${file} ---\n${mit('Lib authors')}`
  const grouped = groupNotices('Page.', [bundle('Copyright (c) 2020 A', 'LICENSE'), bundle('Copyright (c) 2021 B', 'LICENSE.md')])
  assert.equal(grouped.match(/^- lib /gmu).length, 1)
  assert.match(
    grouped,
    /^- lib 1\.0\.0 \(MIT\): LICENSE, LICENSE\.md\n {2}Copyright \(c\) 2020 A\n {2}Copyright \(c\) 2021 B\n {2}Copyright \(c\) Lib authors$/mu,
  )
})

test('a license text keeps copyright lines that are not its opening notices', () => {
  assert.deepEqual(licenseTerms(mit('Someone')), {
    copyrights: ['Copyright (c) Someone'],
    terms: 'MIT License\n\nPermission is hereby granted, free of charge.',
  })
  assert.deepEqual(licenseTerms('Copyright 2020 A\nAll rights reserved.\n\nRedistribution and use.').copyrights, [
    'Copyright 2020 A All rights reserved.',
  ])
  // A copyright notice that runs on to a second line, or one in the middle of the text, stays where it is.
  for (const text of ['Copyright (c) 2015 A,\n  B and C\nPermission is granted.', 'Terms.\n\nCopyright (c) A\n\nMore terms.']) {
    assert.deepEqual(licenseTerms(text), {copyrights: [], terms: text})
  }
})

test('vendored data is attributed inside an installed package too, and @githubnext packages are not', async () => {
  const root = await mkdtemp(join(tmpdir(), 'projections-notices-'))
  try {
    const installed = join(root, 'node_modules/@githubnext/projections-sdk')
    await mkdir(join(installed, 'vendor/linguist'), {recursive: true})
    await mkdir(join(installed, 'dist'), {recursive: true})
    await writeFile(
      join(installed, 'package.json'),
      JSON.stringify({name: '@githubnext/projections-sdk', version: '1.0.0', license: 'MIT'}),
    )
    await writeFile(join(installed, 'vendor/linguist/vendor.json'), JSON.stringify({name: 'linguist', version: 'v9', license: 'MIT'}))
    await writeFile(join(installed, 'vendor/linguist/languages.js'), 'export {}')
    const found = bundledPackages([join(installed, 'vendor/linguist/languages.js'), join(installed, 'dist/kit.js')])
    assert.deepEqual(
      found.map(entry => [entry.name, entry.version, entry.license]),
      [['linguist', 'v9', 'MIT']],
    )
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})

test('module ID queries and SPDX alternatives are read in linear time', async () => {
  const root = await mkdtemp(join(tmpdir(), 'projections-notices-'))
  try {
    const directory = join(root, 'node_modules/elected')
    await mkdir(directory, {recursive: true})
    await writeFile(
      join(directory, 'package.json'),
      JSON.stringify({name: 'elected', version: '1.0.0', license: 'MPL-2.0', repository: 'git+https://example.com/elected.git'}),
    )
    await writeFile(join(directory, 'LICENSE'), 'MPL text')
    assert.deepEqual(
      bundledPackages([`\0${join(directory, 'index.js')}?commonjs-proxy?x`]).map(entry => entry.name),
      ['elected'],
    )
    const entry = license => ({name: 'elected', version: '1.0.0', license, directory, files: []})
    assert.match(packageNotice(entry('(MPL-2.0 OR Apache-2.0)')), /Distributed under MPL-2\.0\. Source/u)
    const started = performance.now()
    assert.deepEqual(bundledPackages([`${'?'.repeat(100_000)}\n`]), [])
    assert.match(packageNotice(entry(`MPL-2.0${' '.repeat(100_000)}x`)), /Distributed under MPL-2\.0 x\. Source/u)
    assert.ok(performance.now() - started < 1000, `took ${Math.round(performance.now() - started)} ms`)
  } finally {
    await rm(root, {recursive: true, force: true})
  }
})
