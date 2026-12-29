// The `useProjection` options a VS Code view makes of its props (`view/options.ts`).
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {projectionOptions} from '../dist/view/options.js'

const subject = {mode: 'extraction', extraction: {protocolVersion: 0, schema: 'graph/v0', entities: [], relationships: []}}
const props = {subject, projection: {id: 'p', title: 'P'}}
const vscode = {colorMode: 'light', tokens: undefined}
const selections = []
const onSelectionChange = selection => selections.push(selection)

test("a VS Code view passes the definition's catalogs on, so its words reach the summary bar and the renderer", () => {
  const definitionCatalogs = {pl: {'/title': 'Przepływy'}}
  assert.equal(projectionOptions({...props, definitionCatalogs}, vscode, onSelectionChange).definitionCatalogs, definitionCatalogs)
  assert.equal('definitionCatalogs' in projectionOptions(props, vscode, onSelectionChange), false)
})
