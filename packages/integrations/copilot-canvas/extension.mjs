// The Projections viewer as a GitHub Copilot app canvas: a thin adapter over `projections view`, the page on loopback
// that an agent drives and a person watches (docs/design/agent-viewer.md). `open()` starts or reuses the repository's
// viewer and returns its URL; the actions are the agent tools of the same names and schemas (`open_projection`,
// `current_view`, `screenshot`, `refresh`), answered by the same viewer through `projections view …`. The viewer is
// keyed by project (the repository, or a directory in it with projections of its own), not by canvas instance, so
// opening again (or rehydrating after a reload) shows the same view. The project is the nearest one from the session's
// working directory, as for the CLI, or the one a `project` input names. A `viewer` input names one of several
// independent viewers, each its own page, so canvases side by side can show different projections; an instance
// opened on a named viewer keeps it, and its actions address it unless they name another.
//
// Install it in a repository with `projections canvas install` (it copies this file to
// .github/extensions/projections/extension.mjs). It needs the `projections` CLI on PATH, or PROJECTIONS_CLI naming it.
// A viewer runs repository code (custom extractors and renderers) only when started with --trust: after reviewing the
// repository's projections, run `projections view --trust`, which replaces a viewer running without trust at the same
// URL, so the canvas reconnects. The canvas never grants trust itself, nor remembers it across restarts: trust is a
// review of the code as it is now, and a later checkout may run different code.
//
// Standard output is the extension's JSON-RPC channel: nothing here writes to it.
//
// Projections' own code starts programs only through one place per language, so a run lists what our code started.
// This canvas is one file, and its place is `launch`: it starts the CLI, the only program the canvas runs, and writes a
// line to standard error when it ends (why, the program, the directory, how it ended). The list is an audit trail of
// our own code, not a guarantee: programs those programs start, and third-party extensions and libraries that start
// processes internally, are invisible to it.
import {execFile, spawn} from 'node:child_process'
import {mkdtemp, readFile, rename, rm, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {createInterface} from 'node:readline'
import {CanvasError, createCanvas, joinSession} from '@github/copilot-sdk/extension'

const noop = () => undefined

const cli = process.env.PROJECTIONS_CLI || 'projections'
/** The tools this canvas answers, by the names VS Code's agent and `projections mcp` use. */
const actions = ['open_projection', 'current_view', 'screenshot', 'refresh']

/** What a start's line says of how it ended. */
function ending(code, signal, error) {
  if (code !== null && code !== undefined) return `exited ${code}`
  else if (signal) return `ended by ${signal}`
  else return `not started: ${error?.message ?? 'no process'}`
}

/**
 * Starts the CLI with `args` in `cwd` for `purpose`, as `execFile` does with `done` and as `spawn` does without it, and
 * writes its line to standard error when it ends. The canvas starts no process anywhere else.
 */
function launch(purpose, args, spawnOptions, done) {
  const child = done ? execFile(cli, args, spawnOptions, done) : spawn(cli, args, spawnOptions)
  let said = false
  const say = (code, signal, error) => {
    if (said) return
    said = true
    process.stderr.write(`projections canvas: ${purpose}: ${cli} in ${spawnOptions.cwd}, ${ending(code, signal, error)}\n`)
  }
  child.once('exit', (code, signal) => say(code, signal))
  // A program that couldn't start has no process; an error after it started is the caller's to handle.
  child.once('error', error => {
    if (child.pid === undefined) say(null, null, error)
  })
  return child
}

/** Runs the CLI for `purpose`; resolves `{code, stdout, stderr, error}` and never rejects for a failing command. */
function run(purpose, args, cwd, timeout = 300_000) {
  return new Promise(resolve => {
    launch(purpose, args, {cwd, timeout, maxBuffer: 64 * 1024 * 1024, windowsHide: true}, (error, stdout, stderr) =>
      resolve({code: error ? (typeof error.code === 'number' ? error.code : 1) : 0, stdout, stderr, error}),
    )
  })
}

/**
 * What the CLI says of a directory, from `projections mcp` started there (with `root`, `--root PROJECT`, for an action
 * that names its project): the tools' schemas and descriptions (its
 * `tools/list`), so the actions take exactly what the tools take, the repository it answers for (its
 * `initialize`'s `_meta.repository`) and the built-in themes' names (`_meta.builtInThemes`). The canvas asks the CLI,
 * never Git. Without the CLI the actions still exist, and
 * say how to install it.
 */
function describe(cwd, root = []) {
  return new Promise(resolve => {
    let child
    try {
      child = launch('Asking projections mcp for its tools', [...root, 'mcp'], {cwd, stdio: ['pipe', 'pipe', 'ignore'], windowsHide: true})
    } catch {
      resolve({tools: [], themes: []})
      return
    }
    let finished = false
    let answered
    let themes = []
    const timer = setTimeout(() => done([]), 15_000)
    function done(tools) {
      if (finished) return
      finished = true
      clearTimeout(timer)
      child.stdin.end()
      resolve({tools, themes, ...(answered ? {repository: answered} : {})})
    }
    child.on('error', () => done([]))
    child.stdin.on('error', noop)
    createInterface({input: child.stdout}).on('line', line => {
      try {
        const message = JSON.parse(line)
        if (message.id === 1 && typeof message.result?._meta?.repository === 'string') answered = message.result._meta.repository
        if (message.id === 1 && Array.isArray(message.result?._meta?.builtInThemes)) themes = message.result._meta.builtInThemes
        if (message.id === 2) done(message.result?.tools ?? [])
      } catch {
        // Not a protocol line.
      }
    })
    const send = message => child.stdin.write(`${JSON.stringify({jsonrpc: '2.0', ...message})}\n`)
    send({
      id: 1,
      method: 'initialize',
      params: {protocolVersion: '2025-06-18', capabilities: {}, clientInfo: {name: 'projections-canvas', version: '1'}},
    })
    send({id: 2, method: 'tools/list'})
  })
}

/** The repository a directory is in, as the CLI finds it; the directory itself outside one. */
const repositories = new Map()
function repository(directory) {
  const cwd = directory || process.cwd()
  if (!repositories.has(cwd)) {
    repositories.set(
      cwd,
      describe(cwd).then(({repository: found}) => found ?? cwd),
    )
  }
  return repositories.get(cwd)
}

/**
 * The `project` input: a project directory relative to the repository's root, or an absolute path (a repository
 * outside the session's working directory, too), which the CLI takes as `--root`.
 */
const projectInput = {
  type: 'string',
  description:
    "The project whose projections to show: a directory with its own .github/projections, relative to the repository's root (to the session's working directory outside a repository), or an absolute path, which may be another repository. Default: the nearest one from the session's working directory, else the repository's root.",
}

/**
 * Where the CLI runs for a session, and the options that pick the project: from the session's working directory, so
 * the CLI finds the nearest project as it does in a terminal, or from the repository's root with `--root` for a
 * `project` input.
 */
async function place(directory, input) {
  if (typeof input?.project === 'string' && input.project) return {cwd: await repository(directory), root: ['--root', input.project]}
  return {cwd: directory || process.cwd(), root: []}
}

/** Why a CLI call failed, in its own words. */
function failure(result) {
  if (result.error?.code === 'ENOENT') {
    return "The projections CLI isn't installed (or PROJECTIONS_CLI doesn't name it): install it, then open the canvas again."
  }
  // The tool's own answer (its text, or with --json its error) says why; the last lines of standard error otherwise.
  const answer = result.stdout.trim()
  if (answer) {
    try {
      const value = JSON.parse(answer.split('\n').at(-1))
      if (typeof value?.error === 'string') return value.error
    } catch {
      // Text, not JSON.
    }
    return answer
  }
  return (result.stderr || String(result.error ?? 'projections failed')).trim().split('\n').slice(-6).join('\n')
}

/** A tool's arguments as `projections view` options. */
function options(input, keys) {
  const flags = []
  for (const key of keys) {
    const value = input[key]
    if (typeof value === 'string' || typeof value === 'number') flags.push(key === 'projection' ? '-p' : `--${key}`, String(value))
  }
  return flags
}
const showKeys = ['projection', 'choice', 'before', 'after', 'mode', 'entity', 'scenario', 'viewer', 'document', 'projections']

/**
 * The screenshot action's theme (decision 0122): a built-in theme's name (one of `names`, the CLI's) or a seed's JSON.
 * The tool never takes a file, and `projections view screenshot --theme` reads anything else as one, so anything else
 * is refused before the CLI runs; its color mode is `colorMode`.
 */
function screenshotTheme(input, names) {
  if (typeof input.theme !== 'string') return undefined
  const theme = input.theme.trim()
  if (theme.startsWith('{') || names.includes(theme)) return theme
  throw new CanvasError(
    'projections_failed',
    `theme names a built-in theme (${names.join(', ')}) or holds a theme seed's JSON, not ${theme}`,
  )
}

/**
 * Calls one of the tools on the project's viewer, as the tool returns it: its text, and a screenshot's image. `themes`
 * are the built-in themes' names, as the CLI gives them.
 */
async function call({cwd, root}, name, input, themes) {
  if (name === 'screenshot') {
    const directory = await mkdtemp(join(tmpdir(), 'projections-canvas-'))
    try {
      const out = join(directory, 'view.png')
      const keys = ['projection', 'before', 'after', 'mode', 'progress', 'width', 'height', 'viewer']
      // Started outside any repository, `projections mcp` named no themes; the project the action names has them.
      let names = themes
      if (!names.length && typeof input.theme === 'string') names = (await describe(cwd, root)).themes
      const theme = screenshotTheme(input, names)
      const colorMode = typeof input.colorMode === 'string' ? input.colorMode : undefined
      // The color mode is `--color-mode`, which a CLI from before it refuses before doing anything, having named it
      // `--theme`; such a CLI draws in no theme but its own, so a screenshot asking for one fails rather than drawing
      // without it.
      const screenshot = flag =>
        run(
          'Taking a screenshot of the viewer',
          [
            ...root,
            'view',
            'screenshot',
            '--out',
            out,
            ...options(input, keys),
            ...(colorMode ? [flag, colorMode] : []),
            ...(theme ? ['--theme', theme] : []),
          ],
          cwd,
        )
      let shot = await screenshot('--color-mode')
      if (shot.code === 2 && /unexpected argument '--color-mode'/u.test(shot.stderr ?? '')) {
        if (theme) {
          throw new CanvasError('projections_failed', 'This Projections CLI draws no theme in screenshots: update it to draw in one')
        }
        shot = await screenshot('--theme')
      }
      if (shot.code !== 0) throw new CanvasError('projections_failed', failure(shot))
      const data = (await readFile(out)).toString('base64')
      return {
        textResultForLlm: shot.stdout,
        binaryResultsForLlm: [{type: 'image', mimeType: 'image/png', data, description: 'What the viewer shows'}],
        resultType: 'success',
      }
    } finally {
      await rm(directory, {recursive: true, force: true})
    }
  }
  const args =
    name === 'open_projection'
      ? ['view', 'show', ...options(input, showKeys)]
      : name === 'current_view'
        ? ['view', 'current', ...options(input, ['viewer'])]
        : name === 'refresh'
          ? ['view', 'refresh', ...options(input, ['viewer'])]
          : undefined
  if (!args) throw new CanvasError('unknown_action', `Projections has no ${name} action`)
  const answered = await run(`Answering ${name}`, [...root, ...args], cwd)
  if (answered.code !== 0) throw new CanvasError('projections_failed', failure(answered))
  return {textResultForLlm: answered.stdout, resultType: 'success'}
}

/**
 * The inputs each canvas instance was opened with, kept in the session's workspace: `open()` runs again for the same
 * instance after a reload (to rehydrate it), and must not undo what the agent showed since by applying its first input
 * again. Keyed by instance, it says only whether that input was already shown.
 */
// Assigned once the session is joined, which needs the canvas whose handlers read it.
// eslint-disable-next-line prefer-const -- `const` at the assignment would put these readers before its declaration.
let session
const shownFile = () => (session?.workspacePath ? join(session.workspacePath, 'projections-canvas.json') : undefined)
/** The recorded inputs: `{}` when there are none yet, or when the file can't be read or parsed (it is only a record). */
async function readShown(file) {
  try {
    const shown = JSON.parse(await readFile(file, 'utf8'))
    return shown && typeof shown === 'object' && !Array.isArray(shown) ? shown : {}
  } catch {
    return {}
  }
}
/**
 * Canvases opened together run their `open()` at once: each read-modify-write of the record waits for the one before,
 * and is written to a temporary file then renamed over the record, so a reader never sees half a file.
 */
let recording = Promise.resolve()
function alreadyShown(instanceId, input) {
  const recorded = recording.then(async () => {
    const file = shownFile()
    if (!file) return false
    const shown = await readShown(file)
    const key = JSON.stringify(input)
    if (shown[instanceId] === key) return true
    shown[instanceId] = key
    const temporary = `${file}.${process.pid}.tmp`
    await writeFile(temporary, JSON.stringify(shown))
      .then(() => rename(temporary, file))
      .catch(() => rm(temporary, {force: true}).catch(noop))
    return false
  })
  recording = recorded.catch(noop)
  return recorded
}

/** The named viewer an instance was opened on, which its actions address unless they name another. */
async function instanceViewer(instanceId) {
  const file = shownFile()
  if (!file || !instanceId) return undefined
  await recording
  const shown = await readShown(file)
  try {
    const viewer = JSON.parse(shown[instanceId] ?? '{}').viewer
    return typeof viewer === 'string' ? viewer : undefined
  } catch {
    return undefined
  }
}

/** An action's input, addressing the instance's named viewer when it names none. */
async function withViewer(ctx) {
  const input = ctx.input ?? {}
  if (typeof input.viewer === 'string') return input
  const viewer = await instanceViewer(ctx.instanceId)
  return viewer ? {...input, viewer} : input
}

const started = await describe(process.cwd())
const root = started.repository ?? process.cwd()
const {tools, themes: builtInThemes} = started
const tool = name => tools.find(item => item.name === name)
/**
 * A tool's input schema with the canvas's own `project` input. Without the catalog (no CLI, or a session outside any
 * repository, where `projections mcp` doesn't start), an open schema that still offers `project`, so the agent can
 * name a repository there.
 */
const withProject = schema =>
  schema?.type === 'object'
    ? {...schema, properties: {...schema.properties, project: projectInput}}
    : {type: 'object', properties: {project: projectInput}, additionalProperties: true}

const canvas = createCanvas({
  id: 'projections',
  displayName: 'Projections',
  description:
    'Show the person a projection of this repository (its services, schemas, dependencies or APIs, and how a change reshapes them) in a viewer they watch while you drive it.',
  inputSchema: withProject(tool('open_projection')?.inputSchema),
  actions: actions.map(name => ({
    name,
    description: tool(name)?.description ?? `The Projections ${name} tool; it needs the projections CLI.`,
    inputSchema: withProject(tool(name)?.inputSchema),
    handler: async ctx => {
      const input = await withViewer(ctx)
      return call(await place(ctx.session?.workingDirectory ?? root, input), name, input, builtInThemes)
    },
  })),
  // One viewer per repository and name: opening again, or rehydrating after a reload, returns the same page; the input
  // shows that projection there first.
  open: async ctx => {
    const input = ctx.input ?? {}
    const {cwd, root: project} = await place(ctx.session?.workingDirectory ?? root, input)
    const again = await alreadyShown(ctx.instanceId, input)
    const shown = await run(
      'Opening the canvas on the viewer',
      [...project, 'view', 'show', '--json', ...(again ? options(input, ['viewer']) : options(input, showKeys))],
      cwd,
    )
    if (shown.code !== 0) throw new CanvasError('projections_failed', failure(shown))
    const view = JSON.parse(shown.stdout.trim().split('\n').at(-1) || '{}')
    if (typeof view.url !== 'string') throw new CanvasError('projections_failed', 'The viewer gave no URL')
    return {
      url: view.url,
      title: view.title ? `${view.title} · Projections` : 'Projections',
      ...(view.compared ? {status: view.compared} : {}),
    }
  },
})

session = await joinSession({
  canvases: [canvas],
  hooks: {
    onSessionStart: async () => ({
      additionalContext:
        'Projections can show the person a projection of this repository (its systems, and how a change reshapes them) in the "projections" canvas: open it with open_canvas, whose input is open_projection\'s (projection, and before and after or a choice such as branch, uncommitted or last-commit). ' +
        'Its actions are the Projections tools of the same names: open_projection, current_view (what they see and selected, and why an extraction failed), screenshot (an image of it) and refresh. ' +
        "To review a saved comparison or extraction (a JSON file from projections compare or show with --json) without running anything, give document (its path) instead of a projection and revisions, and projections (a folder laid out as .github/projections with the renderer's built bundle) when it has a custom renderer and no projections folder sits beside its documents/ folder. " +
        "To show several projections side by side, open more canvases, each with its own viewer name (viewer). They watch, play and select there, and can switch a canvas to another projection from its title; they don't edit.",
    }),
  },
})
