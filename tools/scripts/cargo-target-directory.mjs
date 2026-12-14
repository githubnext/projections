// Where Cargo writes a build that passes no `--target-dir`: `target/` in the workspace, unless `CARGO_TARGET_DIR` or
// `build.target-dir` in a `.cargo/config.toml` moves it. Build scripts copy artifacts from here rather than from
// `target/`, which only holds them by default.
import {spawnSync} from 'node:child_process'

/** The directory Cargo builds the workspace at `root` into, as Cargo itself resolves it, with `env`. */
export function cargoTargetDirectory(root, env = process.env) {
  const metadata = spawnSync('cargo', ['metadata', '--locked', '--format-version', '1', '--no-deps'], {
    cwd: root,
    env,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  if (metadata.error) throw metadata.error
  if (metadata.status !== 0) throw new Error(`cargo metadata failed with ${metadata.status}, so Cargo's target directory is unknown`)
  return JSON.parse(metadata.stdout).target_directory
}
