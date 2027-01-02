import * as vscode from 'vscode'
import type {BackendPool} from './backends.js'
import {networkArguments, workspaceArguments} from './environment-model.js'
import {count} from './probe.js'
import {startRunner, type Runner} from './runner.js'
import {ensureExecutable, incompatibility, resolveCli} from './runner/cli.js'
import {rendererPackage, restrictedRefusal, sourceArguments} from './sources.js'

/**
 * What a panel presents: a repository folder (the Inspector and Explore), a saved extraction, comparison or pull
 * request review (`serve --stdio --document`), or a renderer package's scenarios (`serve --stdio --fixtures`).
 */
export type PanelSource =
  | {kind: 'repository'; folder: vscode.WorkspaceFolder}
  | {kind: 'document'; file: vscode.Uri}
  | {kind: 'fixtures'; directory: vscode.Uri}

/** A panel's key: one panel per repository, document or scenarios directory. */
export function sourceKey(source: PanelSource): string {
  return source.kind === 'repository'
    ? source.folder.uri.toString()
    : `${source.kind}:${(source.kind === 'document' ? source.file : source.directory).toString()}`
}

/** What a saved document's or scenarios' panel opens: the document, or the scenarios directory; a repository's opens neither. */
function sourceTarget(source: PanelSource): vscode.Uri | undefined {
  if (source.kind === 'document') return source.file
  return source.kind === 'fixtures' ? source.directory : undefined
}

/** Where a panel's backend runs, and repository-relative paths open from. */
export function sourceRoot(source: PanelSource): vscode.Uri {
  if (source.kind === 'repository') return source.folder.uri
  const own = source.kind === 'document' ? vscode.Uri.joinPath(source.file, '..') : source.directory
  return vscode.workspace.getWorkspaceFolder(own)?.uri ?? own
}

/**
 * Starts `projections serve --stdio` for a source: the configured CLI, else the bundled one (see `resolveCli`). A
 * repository's or scenarios directory's backend runs repository code, so in Restricted Mode it isn't started
 * (`restrictedRefusal`): this rejects with a `RestrictedModeError`, and trusting the workspace starts it
 * (`BackendPool.resume`). A saved document's starts either way. A CLI this extension can't use is refused with why.
 */
export async function launch(context: vscode.ExtensionContext, output: vscode.LogOutputChannel, source: PanelSource): Promise<Runner> {
  const refused = restrictedRefusal(source.kind, vscode.workspace.isTrusted)
  // Counted for tests (`probe.ts`): the Restricted Mode smoke test checks which backends started and which were refused.
  count(`backend.${refused ? 'refused' : 'start'}.${source.kind}`)
  if (refused) throw refused
  const cli = resolveCli({
    setting: vscode.workspace.getConfiguration('projections').get<string>('cliPath'),
    extensionPath: context.extensionPath,
  })
  if (cli.source === 'bundled') ensureExecutable(cli.path)
  const {version: declared} = context.extension.packageJSON as {version?: unknown}
  const version = typeof declared === 'string' ? declared : '0.0.0'
  const path = sourceTarget(source)?.fsPath
  // A renderer package's scenarios are drawn by its own renderer.
  const renderer = source.kind === 'fixtures' && path ? rendererPackage(path) : false
  return startRunner({
    executable: cli.path,
    repository: sourceRoot(source).fsPath,
    args: [
      ...sourceArguments({kind: source.kind, ...(path ? {path} : {}), renderer}),
      // The folder's own settings, which a multi-root workspace may set apart.
      ...(source.kind === 'repository' ? repositoryArguments(vscode.workspace.getConfiguration('projections', source.folder.uri)) : []),
    ],
    log: line => output.info(line),
    check: info => incompatibility(info, version, cli),
  })
}

/** A repository backend's arguments for its settings: `projections.workspace`, `projections.remote` and `projections.network`. */
function repositoryArguments(settings: vscode.WorkspaceConfiguration): string[] {
  return [...workspaceArguments(settings.get('workspace')), ...networkArguments(settings.get('remote'), settings.get('network'))]
}

/**
 * Runs `action` with the folder's backend: the shared one when a panel or the test view holds it, else one started for
 * it and stopped afterwards.
 */
export async function withBackend<T>(
  backends: BackendPool<PanelSource>,
  folder: vscode.WorkspaceFolder,
  action: (runner: Runner) => Promise<T>,
): Promise<T> {
  const lease = backends.lease({kind: 'repository', folder})
  try {
    return await action(await lease.current())
  } finally {
    lease.dispose()
  }
}
