import {expect, test} from '@playwright/test'
import {calibrationOf, factorRange} from './calibration.js'

// The arithmetic alone, at a typical reference of 1,000 ms: no page, so no browser opens for it.
const typical = 1_000

test('a calibration takes the median of its reference times, whatever their order and an outlier among them', () => {
  expect(calibrationOf([1_200, 5_000, 900, 1_100, 1_000], typical)).toEqual({referenceMs: 1_100, raw: 1.1, factor: 1.1, capped: false})
})

test('a fast runner tightens the budgets only as far as the floor', () => {
  expect(calibrationOf([500, 520, 480], typical)).toEqual({referenceMs: 500, raw: 0.5, factor: factorRange.least, capped: false})
})

test('a runner slower than the cap gets only the cap, and says it was capped', () => {
  expect(calibrationOf([2_000, 2_100, 1_900], typical)).toEqual({referenceMs: 2_000, raw: 2, factor: factorRange.most, capped: true})
})

test('a runner exactly at the cap is not capped', () => {
  expect(calibrationOf([1_250], typical)).toEqual({referenceMs: 1_250, raw: 1.25, factor: factorRange.most, capped: false})
})
