/**
 * Something VS Code disposes: anything with a `dispose` method, as `ExtensionContext.subscriptions` takes. Views, event
 * emitters, file watchers, status bar items and output channels have one without being `vscode.Disposable` instances.
 */
export interface Disposable {
  dispose: () => unknown
}
