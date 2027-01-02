// How the install runs gh and curl: from PATH, never from the checkout, each with an environment of its own. No
// dependencies; Node 20 or later.
import {accessSync, constants, mkdtempSync, realpathSync, rmSync, statSync} from 'node:fs'
import path from 'node:path'

/** The extensions a Windows executable the install runs may have: Node runs a `.bat` or `.cmd` only through a shell. */
export const windowsExecutableExtensions = ['.exe', '.com']

/**
 * Where a command named `name` (such as `gh` or `curl`) is, as an absolute path to the file found on `pathVariable`
 * (`PATH`), or `undefined`. Never anywhere under the directories `excluded` names (the checkout, the workspace and the
 * working directory): the install verifies the CLI with the runner's own gh and curl, not a program of the same name
 * that the repository or its dependencies provide, which a workflow can put on `PATH` (`node_modules/.bin`, say). So
 * only absolute entries are searched (on Windows, a drive or UNC path, compared without case): run by its bare name,
 * Windows looks in the current directory before `PATH`, and an empty or relative entry means the current directory on
 * Linux and macOS. An entry, or a candidate file, that resolves into an excluded
 * directory, through symbolic links too, is skipped. `isExecutable(file)` says whether a candidate can be run, and
 * `realPath(file)` resolves its symbolic links; the path returned is the resolved one.
 */
export function executableOnPath(name, {pathVariable, platform, excluded, isExecutable, realPath = file => file}) {
  const windows = platform === 'win32'
  const paths = windows ? path.win32 : path.posix
  const absolute = windows ? entry => /^(?:[A-Za-z]:[\\/]|\\\\)/u.test(entry) : paths.isAbsolute
  const comparable = file => (windows ? file.toLowerCase() : file)
  const resolve = file => realPath(paths.resolve(file))
  const roots = excluded.filter(Boolean).map(directory => comparable(resolve(directory)))
  const inside = file => {
    const key = comparable(file)
    return roots.some(root => key === root || key.startsWith(root.endsWith(paths.sep) ? root : `${root}${paths.sep}`))
  }
  const names = windows ? windowsExecutableExtensions.map(extension => `${name}${extension}`) : [name]
  for (const entry of (pathVariable ?? '').split(paths.delimiter)) {
    // Windows allows an entry in quotes.
    const directory = windows ? entry.replace(/^"(.*)"$/u, '$1') : entry
    if (!absolute(directory) || inside(resolve(directory))) continue
    for (const candidate of names.map(file => paths.join(directory, file))) {
      if (!isExecutable(candidate)) continue
      const file = resolve(candidate)
      if (!inside(file)) return file
    }
  }
  return undefined
}

function isExecutableFile(file) {
  try {
    if (!statSync(file).isFile()) return false
    if (process.platform !== 'win32') accessSync(file, constants.X_OK)
    return true
  } catch {
    return false
  }
}
/** `file` with its symbolic links resolved, or as it is when it doesn't exist. */
function resolvedFile(file) {
  try {
    return realpathSync.native(file)
  } catch {
    return file
  }
}
/**
 * The directories the examined repository's files are in: the working directory, the workspace (`GITHUB_WORKSPACE`,
 * where the checkout is) and the Action's `working-directory` within it. No tool the install runs comes from them.
 */
export function checkoutDirectories(environment = process.env, cwd = process.cwd()) {
  const workspace = environment.GITHUB_WORKSPACE
  const working = environment.INPUT_WORKING_DIRECTORY
  return [cwd, workspace, working && path.resolve(workspace ?? cwd, working)].filter(Boolean)
}
const found = new Map()
/**
 * The absolute path of `gh` or `curl` on this process's PATH, never one in the checkout (`executableOnPath`). Run it
 * from `RUNNER_TEMP` too, so nothing it looks up relative to its working directory comes from the checkout.
 */
export function tool(name) {
  if (!found.has(name)) {
    const file = executableOnPath(name, {
      pathVariable: process.env.PATH,
      platform: process.platform,
      excluded: checkoutDirectories(),
      isExecutable: isExecutableFile,
      realPath: resolvedFile,
    })
    if (!file) throw new Error(`${name} isn't on PATH outside the repository's directories; the install needs it`)
    found.set(name, file)
  }
  return found.get(name)
}

// What gh and curl may read from the job's environment: how to run (PATH and the home, temporary and Windows system
// directories) and how to reach the network (proxies and extra CA certificates). No token, GH_*, XDG_*, CURL_HOME or
// other setting reaches them, so neither does any configuration the runner or an earlier step left, such as an
// api_host gateway for github.com.
const toolVariables = [
  'PATH',
  'HOME',
  'USERPROFILE',
  'APPDATA',
  'LOCALAPPDATA',
  'SystemRoot',
  'windir',
  'TEMP',
  'TMP',
  'TMPDIR',
  'HTTPS_PROXY',
  'https_proxy',
  'HTTP_PROXY',
  'http_proxy',
  'NO_PROXY',
  'no_proxy',
  'SSL_CERT_FILE',
  'SSL_CERT_DIR',
  'CURL_CA_BUNDLE',
]
/** Every variable gh, or anything else the install runs, reads a GitHub token from. The install removes them all. */
export const tokenVariables = ['GH_TOKEN', 'GITHUB_TOKEN', 'GH_ENTERPRISE_TOKEN', 'GITHUB_ENTERPRISE_TOKEN']

/** The environment gh and curl run with: only `toolVariables`, from this process's. */
export function toolEnvironment() {
  const environment = {}
  for (const name of toolVariables) {
    // Windows reads variable names without case, so HTTPS_PROXY and https_proxy are one variable there.
    const duplicate = process.platform === 'win32' && Object.keys(environment).some(key => key.toLowerCase() === name.toLowerCase())
    if (process.env[name] !== undefined && !duplicate) environment[name] = process.env[name]
  }
  return environment
}

let ghConfigDirectory
/**
 * gh's whole environment, which carries no token: `toolEnvironment()`, `GH_HOST=host`, and a fresh, private, empty
 * `GH_CONFIG_DIR` in `temporary`, removed when the process exits, so no gh configuration on the runner can add a stored
 * credential to its requests or send them elsewhere (an `api_host` in `hosts.yml` sends a host's API requests, with its
 * token, to a gateway).
 */
export function ghEnvironment({host, temporary}) {
  if (!ghConfigDirectory) {
    ghConfigDirectory = mkdtempSync(path.join(temporary, 'projections-gh-'))
    process.on('exit', () => rmSync(ghConfigDirectory, {recursive: true, force: true}))
  }
  return {
    ...toolEnvironment(),
    GH_CONFIG_DIR: ghConfigDirectory,
    GH_HOST: host,
    GH_PROMPT_DISABLED: '1',
    GH_NO_UPDATE_NOTIFIER: '1',
  }
}
