// The checks viewer.spec.ts reads the control API's replies through: malformed records fail where they arrive, and a
// failure never quotes the reply, whose viewer URLs carry the viewer's token.
import {expect, test} from '@playwright/test'
import {checked} from './support.js'
import {isCurrentView, isViewerState} from './viewer-state.js'

const url = 'http://127.0.0.1:4100/secret-token/'
const idle = {pages: 0, views: [], state: {}}
const active = {
  pages: 1,
  views: [{selection: 'entity:a', mode: 'diff', url}],
  page: {view: {status: 'ready'}, mode: 'diff', theme: {seeded: false}, summary: {projection: {id: 'packages'}, failures: []}},
  state: {mode: 'diff', projection: 'packages', chosenBy: 'agent'},
}

test('an idle viewer and an active one are read; malformed records are not', () => {
  expect(isViewerState(idle)).toBe(true)
  expect(isViewerState(active)).toBe(true)
  for (const malformed of [
    {...idle, views: [null]},
    {...idle, views: [{mode: 3}]},
    {...idle, pages: -1},
    {...active, page: {...active.page, summary: {failures: 'none'}}},
    {...idle, state: null},
  ]) {
    expect(isViewerState(malformed), JSON.stringify(malformed)).toBe(false)
  }
  expect(isCurrentView({content: [{text: 'Showing packages'}], structuredContent: {mode: 'diff', pages: 1}})).toBe(true)
  expect(isCurrentView({content: [{text: 'Showing packages'}], structuredContent: {pages: 'one'}})).toBe(false)
})

test("a reply that isn't what a spec reads fails without quoting it", () => {
  expect(() => checked({...active, views: [null], url}, isViewerState, 'The viewer state')).toThrow(
    new Error("The viewer state isn't what this spec reads"),
  )
})
