import * as vscode from 'vscode'
import type {Node, ViewingItem} from './types.js'

/** How a row's children show: it has none, or they are collapsed or expanded. */
function collapsibleState(collapsed: boolean | undefined): vscode.TreeItemCollapsibleState {
  if (collapsed === undefined) return vscode.TreeItemCollapsibleState.None
  return collapsed ? vscode.TreeItemCollapsibleState.Collapsed : vscode.TreeItemCollapsibleState.Expanded
}

/** A presented row as the native tree shows it, its id scoped to its folder. */
export function treeItem(node: Node, shown: ViewingItem): vscode.TreeItem {
  const item = new vscode.TreeItem(shown.label, collapsibleState(shown.collapsed))
  item.id = `${node.model.folder.uri.toString()}#viewing:${shown.key}`
  if (shown.description !== undefined) item.description = shown.description
  if (shown.icon) item.iconPath = new vscode.ThemeIcon(shown.icon)
  if (shown.tooltip !== undefined && shown.tooltip !== '') item.tooltip = shown.tooltip
  if (shown.command) item.command = shown.command
  if (shown.context) item.contextValue = shown.context.join(' ')
  if (node.kind !== 'group') item.accessibilityInformation = {label: shown.accessibility}
  return item
}
