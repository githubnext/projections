import assert from 'node:assert/strict'
import {mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import test from 'node:test'
import {cargoTargetDirectory} from '../../../../tools/scripts/cargo-target-directory.mjs'

/** A one-crate workspace with a lockfile, so `cargo metadata --locked` needs no network. */
function workspace(t) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'cargo-target-')))
  t.after(() => rmSync(root, {recursive: true, force: true}))
  writeFileSync(join(root, 'Cargo.toml'), '[package]\nname = "probe"\nversion = "0.0.0"\nedition = "2021"\n')
  writeFileSync(join(root, 'Cargo.lock'), 'version = 4\n\n[[package]]\nname = "probe"\nversion = "0.0.0"\n')
  mkdirSync(join(root, 'src'))
  writeFileSync(join(root, 'src', 'lib.rs'), '')
  return root
}

/** The environment without the variables that move Cargo's target directory. */
function unmoved(extra = {}) {
  const {CARGO_TARGET_DIR, CARGO_BUILD_TARGET_DIR, ...env} = process.env
  return {...env, ...extra}
}

test("builds go to the workspace's target directory by default", t => {
  const root = workspace(t)
  assert.equal(cargoTargetDirectory(root, unmoved()), join(root, 'target'))
})

test('CARGO_TARGET_DIR moves the target directory', t => {
  const root = workspace(t)
  const moved = join(root, 'elsewhere')
  assert.equal(cargoTargetDirectory(root, unmoved({CARGO_TARGET_DIR: moved})), moved)
})

test("the workspace's Cargo configuration moves the target directory", t => {
  const root = workspace(t)
  mkdirSync(join(root, '.cargo'))
  writeFileSync(join(root, '.cargo', 'config.toml'), '[build]\ntarget-dir = "configured"\n')
  assert.equal(cargoTargetDirectory(root, unmoved()), join(root, 'configured'))
})
