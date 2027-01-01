import * as vscode from 'vscode'
import {restrictedModeMessage} from './sources.ts'

/** VS Code's Manage Workspace Trust command, and its button's label. */
export const manageTrust = {command: 'workbench.trust.manage', title: 'Manage Workspace Trust'} as const

/** Says why nothing runs in Restricted Mode, with Manage Workspace Trust. */
export async function offerWorkspaceTrust(): Promise<void> {
  const answer = await vscode.window.showInformationMessage(`Projections: ${restrictedModeMessage}`, manageTrust.title)
  if (answer === manageTrust.title) await vscode.commands.executeCommand(manageTrust.command)
}
