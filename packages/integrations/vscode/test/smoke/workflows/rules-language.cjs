// Runs inside VS Code's extension host, in order with the other workflows (see ../suite.cjs).
/* eslint-disable @typescript-eslint/no-require-imports -- VS Code loads extension tests with require() */
const assert = require('node:assert/strict')
const vscode = require('vscode')
const {until} = require('../helpers.cjs')

module.exports = async function rulesLanguage({folder}) {
  // Comparator files, from the shipped rules interpreter: the CEL highlighted by what each name is, a deliberate
  // error reported at its line and column as you type, hovers with signatures and completions in context.
  const rulesFile = vscode.Uri.joinPath(folder, 'tools', 'first.comparator.yaml')
  const rulesDocument = await vscode.workspace.openTextDocument(rulesFile)
  const rulesEditor = await vscode.window.showTextDocument(rulesDocument)
  const legend = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokensLegend', rulesFile)
  const semantic = await until('semantic tokens in the rules file', async () => {
    const found = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', rulesFile)
    return found?.data?.length ? found : undefined
  })
  const decoded = []
  for (let index = 0, line = 0, character = 0; index < semantic.data.length; index += 5) {
    character = semantic.data[index] === 0 ? character + semantic.data[index + 1] : semantic.data[index + 1]
    line += semantic.data[index]
    decoded.push({line, character, length: semantic.data[index + 2], type: legend.tokenTypes[semantic.data[index + 3]]})
  }
  const rulesLines = rulesDocument.getText().split('\n')
  const rankLine = rulesLines.findIndex(text => text.includes('lists.range('))
  const columnOf = text => rulesLines[rankLine].indexOf(text)
  const tokenAt = text => decoded.find(token => token.line === rankLine && token.character === columnOf(text))?.type
  assert.deepEqual(['lists', 'range', 'size', 'variables', 'priority', 'filter', 'change'].map(tokenAt), [
    'namespace',
    'function',
    'function',
    'namespace',
    'variable',
    'macro',
    'parameter',
  ])
  // Keys, comments and prose aren't CEL.
  const formatLine = rulesLines.findIndex(text => text.startsWith('format:'))
  assert.ok(
    decoded.every(token => token.line > formatLine + 2),
    JSON.stringify(decoded.slice(0, 3)),
  )
  const hovers = await vscode.commands.executeCommand(
    'vscode.executeHoverProvider',
    rulesFile,
    new vscode.Position(rankLine, columnOf('range(') + 1),
  )
  const hoverText = hovers.flatMap(hover => hover.contents.map(content => content.value ?? String(content))).join('\n')
  assert.match(hoverText, /lists\.range\(n: int\) -> list<int>/u)
  const completions = await vscode.commands.executeCommand(
    'vscode.executeCompletionItemProvider',
    rulesFile,
    new vscode.Position(rankLine, columnOf('variables.') + 'variables.'.length),
  )
  assert.ok(
    completions.items.some(item => (item.label.label ?? item.label) === 'priority'),
    completions.items.map(item => item.label.label ?? item.label).join(','),
  )
  await rulesEditor.edit(edit =>
    edit.replace(new vscode.Range(rankLine, columnOf('lists.range'), rankLine, columnOf('lists.range') + 11), 'lists.rnge'),
  )
  const rulesProblem = await until('the deliberate error', async () =>
    vscode.languages.getDiagnostics(rulesFile).find(item => item.source === 'projections rules'),
  )
  assert.match(rulesProblem.message, /^Undeclared function \x60lists\.rnge\x60/u)
  assert.equal(rulesProblem.severity, vscode.DiagnosticSeverity.Error)
  assert.deepEqual(
    [rulesProblem.range.start.line, rulesProblem.range.start.character, rulesProblem.range.end.character],
    [rankLine, columnOf('lists.range') + 6, columnOf('lists.range') + 10],
  )
  await vscode.commands.executeCommand('workbench.action.files.revert')
  await until('the error cleared', async () =>
    vscode.languages.getDiagnostics(rulesFile).some(item => item.source === 'projections rules') ? undefined : true,
  )
  await vscode.commands.executeCommand('workbench.action.closeActiveEditor')
  await structuralRules(folder)
}

const structural = `format: projections.rules
version: 0
rules:
  - id: packages-are-named
    description: Every package says its name.
    enforcement: advisory
    must:
      select: {kind: package}
      expression: has(item.data.name)
      message: prose.code(item.label) + ' has no name'
`
const scoped = `  - id: packages-are-scoped
    description: Every package is scoped.
    enforcement: advisory
    must:
      select: {kind: package}
      expression: item.label.startsWith('@')
      message: prose.code(item.label) + ' is unscoped'
`
const structuralTests = `format: projections.rule-tests
version: 0
cases:
  - name: a named package passes
    extraction: {protocolVersion: 0, schema: graph/v0, entities: [{id: a, kind: package, label: '@a', data: {name: a}}], relationships: []}
    expect:
      packages-are-named: {outcome: pass}
      packages-are-scoped: {outcome: pass}
`

/**
 * A projection's structural rules, from the same language service: their CEL highlighted with the variables each
 * expression sees, hovers and completions, and their tests checked against the rules file as it is in the editor.
 */
async function structuralRules(folder) {
  const rulesFile = vscode.Uri.joinPath(folder, '.github', 'projections', 'packages', 'rules.yaml')
  const testsFile = vscode.Uri.joinPath(folder, '.github', 'projections', 'packages', 'rules.test.yaml')
  await vscode.workspace.fs.writeFile(rulesFile, Buffer.from(structural))
  await vscode.workspace.fs.writeFile(testsFile, Buffer.from(structuralTests))
  try {
    const rulesDocument = await vscode.workspace.openTextDocument(rulesFile)
    const rulesEditor = await vscode.window.showTextDocument(rulesDocument)
    const lines = structural.split('\n')
    const expression = lines.findIndex(text => text.includes('has(item'))
    const legend = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokensLegend', rulesFile)
    const semantic = await until('semantic tokens in rules.yaml', async () => {
      const found = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', rulesFile)
      return found?.data?.length ? found : undefined
    })
    const types = new Map()
    for (let index = 0, line = 0, character = 0; index < semantic.data.length; index += 5) {
      character = semantic.data[index] === 0 ? character + semantic.data[index + 1] : semantic.data[index + 1]
      line += semantic.data[index]
      types.set(`${line}:${character}`, legend.tokenTypes[semantic.data[index + 3]])
    }
    const typeAt = (line, text) => types.get(`${line}:${lines[line].indexOf(text)}`)
    assert.deepEqual(
      [typeAt(expression, 'has('), typeAt(expression, 'item'), typeAt(expression + 1, 'prose')],
      ['macro', 'parameter', 'namespace'],
    )
    const hovers = await vscode.commands.executeCommand(
      'vscode.executeHoverProvider',
      rulesFile,
      new vscode.Position(expression + 1, lines[expression + 1].indexOf('code(') + 1),
    )
    const hoverText = hovers.flatMap(hover => hover.contents.map(content => content.value ?? String(content))).join('\n')
    assert.match(hoverText, /prose\.code\(/u)
    const completions = await vscode.commands.executeCommand(
      'vscode.executeCompletionItemProvider',
      rulesFile,
      new vscode.Position(expression, lines[expression].indexOf('item.') + 'item.'.length),
    )
    const labels = completions.items.map(item => item.label.label ?? item.label)
    assert.ok(
      ['id', 'kind', 'label', 'data'].every(field => labels.includes(field)),
      labels.join(','),
    )

    // The tests name a rule the rules file doesn't have yet; adding it, unsaved, clears the mark.
    const testsDocument = await vscode.workspace.openTextDocument(testsFile)
    await vscode.window.showTextDocument(testsDocument, {preview: false, preserveFocus: true, viewColumn: vscode.ViewColumn.Beside})
    const missing = await until('the missing rule marked', async () =>
      vscode.languages.getDiagnostics(testsFile).find(item => item.source === 'projections rules'),
    )
    assert.match(missing.message, /packages-are-scoped/u)
    assert.equal(
      missing.range.start.line,
      structuralTests.split('\n').findIndex(text => text.includes('packages-are-scoped')),
    )
    await rulesEditor.edit(edit => edit.insert(new vscode.Position(lines.length - 1, 0), scoped))
    await until('the missing rule cleared', async () =>
      vscode.languages.getDiagnostics(testsFile).some(item => item.source === 'projections rules') ? undefined : true,
    )
    assert.deepEqual(
      vscode.languages.getDiagnostics(rulesFile).filter(item => item.source === 'projections rules'),
      [],
    )
  } finally {
    // Revert the unsaved edit first, so closing never asks to save it.
    const open = vscode.workspace.textDocuments.find(document => document.uri.toString() === rulesFile.toString())
    if (open?.isDirty) {
      await vscode.window.showTextDocument(open)
      await vscode.commands.executeCommand('workbench.action.files.revert')
    }
    await vscode.commands.executeCommand('workbench.action.closeAllEditors')
    await vscode.workspace.fs.delete(rulesFile)
    await vscode.workspace.fs.delete(testsFile)
  }
}
